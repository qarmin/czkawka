//! The layouts of the Disk Usage chart, kept between views: the hover card moves the view with every pointer step,
//! and cutting a tree of a whole disk into boxes each time freezes the window.

use std::sync::{
    Arc, Mutex,
    atomic::{AtomicU64, Ordering},
};

use crate::{
    disk_raster::Palette,
    disk_tree::{Area, Sector, Tile, TreemapOptions},
    disk_usage::DiskState,
};

const TREEMAP_ASSET: &str = "disk-treemap";
/// Every layout has its own name: windows (and the tests) share the store.
static NEXT_PICTURE: AtomicU64 = AtomicU64::new(0);

/// What a layout depends on: the shown tree (its root is enough to tell scans and removals apart), the size and the
/// options of the chart.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Key {
    root: (String, u64, usize),
    zoom: Vec<String>,
    hidden: Vec<crate::disk_tree::Category>,
    pub(crate) highlight: Option<String>,
    shape: Vec<u32>,
}

/// The boxes of the treemap and the picture they are painted in, registered as the asset `source`.
#[derive(Debug)]
pub struct Treemap {
    pub tiles: Vec<Tile>,
    pub source: String,
    name: String,
    /// The header texts cut to their boxes, measured on the first view only: the view is built for every pointer move.
    labels: std::sync::OnceLock<Vec<(usize, String)>>,
}

impl Treemap {
    /// The boxes with a header and what it says, as far as it fits.
    pub fn labels(&self, cut: impl Fn(&str, f32) -> String) -> &[(usize, String)] {
        self.labels.get_or_init(|| {
            self.tiles
                .iter()
                .enumerate()
                .filter_map(|(index, tile)| Some((index, cut(tile.header.as_deref()?, tile.area.width))))
                .collect()
        })
    }
}

impl Drop for Treemap {
    fn drop(&mut self) {
        crate::compare_images::store().remove(&self.name);
    }
}

#[derive(Default)]
struct Slots {
    tiles: Option<(Key, Arc<Treemap>)>,
    sectors: Option<(Key, Arc<Vec<Sector>>)>,
    extensions: Option<(Key, Arc<Vec<crate::disk_extensions::ExtensionRow>>)>,
    filtered: Option<(Key, Arc<crate::disk_tree::Node>)>,
}

/// Shared by the clones of a state; two states are never different because of it.
#[derive(Clone, Default)]
pub struct LayoutCache(Arc<Mutex<Slots>>);

impl std::fmt::Debug for LayoutCache {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("LayoutCache")
    }
}

impl PartialEq for LayoutCache {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl LayoutCache {
    pub(crate) fn extensions(
        &self,
        key: Key,
        make: impl FnOnce() -> Vec<crate::disk_extensions::ExtensionRow>,
    ) -> Arc<Vec<crate::disk_extensions::ExtensionRow>> {
        let mut slots = self.0.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some((cached, rows)) = &slots.extensions
            && *cached == key
        {
            return Arc::clone(rows);
        }
        let rows = Arc::new(make());
        slots.extensions = Some((key, Arc::clone(&rows)));
        rows
    }

    pub(crate) fn filtered(
        &self,
        key: Key,
        make: impl FnOnce() -> crate::disk_tree::Node,
    ) -> Arc<crate::disk_tree::Node> {
        let mut slots = self.0.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some((cached, node)) = &slots.filtered
            && *cached == key
        {
            return Arc::clone(node);
        }
        let node = Arc::new(make());
        slots.filtered = Some((key, Arc::clone(&node)));
        node
    }
}

impl DiskState {
    pub(crate) fn key(&self, shape: Vec<u32>) -> Option<Key> {
        let tree = self.tree.as_ref()?;
        Some(Key {
            root: (tree.name.clone(), tree.size, tree.children.len()),
            zoom: self.zoom.clone(),
            hidden: self.hidden_types.clone(),
            highlight: self.highlight.clone(),
            shape,
        })
    }

    /// The boxes of the treemap of the shown folder in `area`.
    pub fn tiles(&self, area: Area, options: &TreemapOptions, palette: &Palette) -> Option<Arc<Treemap>> {
        let key = self.key(vec![
            u32::from(palette.nested_borders),
            u32::from_le_bytes([palette.line.r, palette.line.g, palette.line.b, palette.line.a]),
            u32::from_le_bytes([palette.background.r, palette.background.g, palette.background.b, 0]),
            area.width.to_bits(),
            area.height.to_bits(),
            u32::from(options.headers),
            (options.group_fraction as f32).to_bits(),
            options.min_item_px.to_bits(),
            options.folder_block_px.to_bits(),
        ])?;
        let slots = self.layouts.0.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some((cached, tiles)) = &slots.tiles
            && *cached == key
        {
            return Some(Arc::clone(tiles));
        }
        drop(slots);
        let shown = self.shown()?;
        let tiles = crate::disk_tree::treemap(&shown, area, options);
        let mut slots = self.layouts.0.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let image = crate::disk_raster::paint(&tiles, (area.width, area.height), palette);
        let name = format!("{TREEMAP_ASSET}-{}", NEXT_PICTURE.fetch_add(1, Ordering::Relaxed));
        let source = crate::compare_images::store().replace(&name, image);
        let layout = Arc::new(Treemap {
            tiles,
            source,
            name,
            labels: std::sync::OnceLock::new(),
        });
        slots.tiles = Some((key, Arc::clone(&layout)));
        Some(layout)
    }

    /// The rings of the shown folder.
    pub fn sectors(&self, hole: f32, width: f32, levels: usize) -> Option<Arc<Vec<Sector>>> {
        let key = self.key(vec![hole.to_bits(), width.to_bits(), levels as u32])?;
        let slots = self.layouts.0.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some((cached, sectors)) = &slots.sectors
            && *cached == key
        {
            return Some(Arc::clone(sectors));
        }
        drop(slots);
        let shown = self.shown()?;
        let sectors = Arc::new(crate::disk_tree::sunburst(&shown, hole, width, levels));
        let mut slots = self.layouts.0.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        slots.sectors = Some((key, Arc::clone(&sectors)));
        Some(sectors)
    }
}
