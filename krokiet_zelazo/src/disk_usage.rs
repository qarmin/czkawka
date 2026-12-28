//! The Disk Usage tool: a toolbar (Treemap and Rings, view toggles, the file types in their colours, the zoom),
//! then the measured tree as a treemap with header bars, or as rings around the root with the tree listed beside.

use std::sync::Arc;

use czkawka_core::tools::disk_usage::category::click_category;
use krokiet_zelazo_widgets::{
    controls::{absolute, fixed, text, text_line},
    table::elide,
    tokens,
};
use zelazo::{
    app::{Element, ViewCx},
    ir::{
        Align, Cursor, Dimension, Edges, FlexDirection, LayoutStyle, Overflow, Role, Size, Style, Token,
        tokens::{color, typography},
    },
    theme::Color,
};

use crate::{
    Msg,
    disk_detail::DiskView,
    disk_raster,
    disk_tree::{Area, Category, Node, TreemapOptions},
};

const SELECTION_LINE: f32 = 17.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Treemap,
    Rings,
}

/// The view toggles of the treemap.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DiskToggle {
    /// Folder names in a bar above their boxes.
    Headers,
    /// A frame around each folder as well, not only between the files.
    Borders,
    /// The list of extensions beside the chart.
    Extensions,
}

/// What the zoom buttons and a click on a folder do to `DiskState::zoom`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DiskZoom {
    Into(Vec<String>),
    Up,
    Reset,
}

#[derive(Clone, Debug, PartialEq)]
pub struct DiskState {
    pub mode: Mode,
    pub tree: Option<Node>,
    /// Folder names from the scanned root down to the folder shown.
    pub zoom: Vec<String>,
    /// The item picked in the chart, by its names from the scanned root.
    pub selected: Option<Vec<String>>,
    pub menu: Option<crate::disk_menu::DiskMenu>,
    /// File types switched off with the toolbar buttons: their files leave the chart.
    pub hidden_types: Vec<Category>,
    pub extensions_open: bool,
    /// The extension whose files stay coloured while the others fade.
    pub highlight: Option<String>,
    /// Folders opened in the tree list of the rings view, by their names from the scanned root.
    pub expanded: std::collections::HashSet<Vec<String>>,
    pub layouts: crate::disk_cache::LayoutCache,
}

impl Default for DiskState {
    fn default() -> Self {
        Self {
            mode: Mode::Treemap,
            tree: None,
            zoom: Vec::new(),
            selected: None,
            menu: None,
            hidden_types: Vec::new(),
            extensions_open: false,
            highlight: None,
            expanded: std::collections::HashSet::new(),
            layouts: crate::disk_cache::LayoutCache::default(),
        }
    }
}

impl DiskState {
    pub fn zoom_to(&mut self, zoom: DiskZoom) {
        match zoom {
            DiskZoom::Into(path) => self.zoom = path,
            DiskZoom::Up => {
                self.zoom.pop();
            }
            DiskZoom::Reset => self.zoom.clear(),
        }
    }

    /// The folder shown: the scanned root descended along `zoom`, without the file types switched off. A filtered copy is
    /// made once and kept until the state it depends on changes.
    pub fn shown(&self) -> Option<Shown<'_>> {
        let node = self.tree.as_ref()?.descend(&self.zoom);
        if self.hidden_types.is_empty() && self.highlight.is_none() {
            return Some(Shown::Borrowed(node));
        }
        let kept = self.layouts.filtered(self.key(Vec::new())?, || {
            let visible = if self.hidden_types.is_empty() {
                None
            } else {
                Some(node.without(&self.hidden_types))
            };
            match &self.highlight {
                Some(extension) => visible.as_ref().unwrap_or(node).faded_except(extension),
                None => visible.unwrap_or_else(|| node.clone()),
            }
        });
        Some(Shown::Kept(kept))
    }

    pub fn toggle_highlight(&mut self, extension: String) {
        self.highlight = if self.highlight.as_ref() == Some(&extension) {
            None
        } else {
            Some(extension)
        };
    }

    /// The extensions below the folder shown, without the files of the types switched off.
    pub fn extension_rows(&self) -> Option<Arc<Vec<crate::disk_extensions::ExtensionRow>>> {
        let node = self.tree.as_ref()?.descend(&self.zoom);
        let mut key = self.key(Vec::new())?;
        key.highlight = None;
        Some(self.layouts.extensions(key, || {
            if self.hidden_types.is_empty() {
                node.extension_rows()
            } else {
                node.without(&self.hidden_types).extension_rows()
            }
        }))
    }

    pub fn shown_name(&self) -> Option<&str> {
        self.tree.as_ref().map(|tree| tree.descend(&self.zoom).name.as_str())
    }

    /// A click on a file type: without `additive` (Ctrl) only that type stays shown, with it that type alone flips, and a
    /// result with no type shown shows every one.
    pub fn click_type(&mut self, category: Category, additive: bool) {
        let Some(index) = Category::TYPES.iter().position(|other| *other == category) else {
            return;
        };
        let mut shown = Category::TYPES.map(|other| !self.hidden_types.contains(&other));
        click_category(&mut shown, index, additive);
        self.hidden_types = Category::TYPES
            .into_iter()
            .zip(shown)
            .filter_map(|(other, on)| (!on).then_some(other))
            .collect();
    }
}

/// The folder shown, borrowed from the scanned tree or the filtered copy kept in the layout cache.
pub enum Shown<'a> {
    Borrowed(&'a Node),
    Kept(Arc<Node>),
}

impl std::ops::Deref for Shown<'_> {
    type Target = Node;

    fn deref(&self) -> &Node {
        match self {
            Self::Borrowed(node) => node,
            Self::Kept(node) => node,
        }
    }
}

/// The name of a scan root that has none: several folders were measured together.
pub(crate) const WHOLE_SCAN: &str = "Whole scan";

/// How a node is called on screen: the last part of its name, or "Whole scan" for the nameless folder over several roots.
pub(crate) fn named(node: &Node) -> String {
    if node.name.is_empty() {
        krokiet_zelazo_widgets::i18n::tr(WHOLE_SCAN).into_owned()
    } else {
        crate::disk_tree::display_name(node).to_owned()
    }
}

pub(crate) fn hex(color: zelazo::theme::Color) -> Token {
    Token::new(color.to_hex())
}

const LABEL_PADDING: f32 = 4.0;

fn treemap(cx: &ViewCx, size: (f32, f32), state: &DiskState, view: &DiskView) -> Element<Msg> {
    let area = Area {
        x: 0.0,
        y: 0.0,
        width: size.0,
        height: size.1,
    };
    let line = cx
        .theme()
        .color(&Token::new(tokens::DISK_LINE))
        .unwrap_or(Color::rgb(255, 255, 255));
    let options = TreemapOptions {
        headers: view.headers,
        group_fraction: 10_f64.powi(-i32::try_from(view.detail.group_exponent).unwrap_or(6)),
        min_item_px: view.detail.min_item_px as f32,
        folder_block_px: view.detail.folder_block_px as f32,
    };
    let background = cx
        .theme()
        .color(&Token::new(color::BACKGROUND))
        .unwrap_or(Color::rgb(30, 30, 30));
    let palette = disk_raster::Palette {
        background,
        line,
        nested_borders: view.borders,
    };
    let layout = state.tiles(area, &options, &palette);
    let tiles = layout.as_ref().map_or(&[][..], |layout| layout.tiles.as_slice());
    let mut parts: Vec<Element<Msg>> = Vec::new();
    if let Some(layout) = &layout {
        parts.push(
            Element::image("disk-treemap-image", layout.source.clone()).layout(absolute(0.0, 0.0, size.0, size.1)),
        );
    }
    let labels = layout.as_ref().map_or(&[][..], |layout| {
        layout.labels(|label, width| elide(cx, label, width - 2.0 * LABEL_PADDING, tokens::SMALL))
    });
    for (index, label) in labels {
        let Some(a) = tiles.get(*index).map(|tile| tile.area) else {
            continue;
        };
        let key = format!("disk-tile-{index}");
        parts.push(
            Element::container(key.clone())
                .layout(LayoutStyle {
                    padding: Edges {
                        left: LABEL_PADDING,
                        right: 0.0,
                        top: 0.0,
                        bottom: 0.0,
                    },
                    align_items: Align::Center,
                    overflow_x: Overflow::Clip,
                    overflow_y: Overflow::Clip,
                    ..absolute(a.x, a.y, a.width, a.height)
                })
                .child(
                    // One line, cut where the box ends, as Krokiet's header bars.
                    text(
                        format!("{key}-label"),
                        label.clone(),
                        tokens::SMALL,
                        tokens::DISK_HEADER_TEXT,
                    )
                    .layout(LayoutStyle {
                        shrink: 0.0,
                        ..LayoutStyle::default()
                    }),
                ),
        );
    }
    if let Some(picked) = state.selected.as_ref().and_then(|selected| {
        let inside = selected.strip_prefix(state.zoom.as_slice())?;
        tiles.iter().rfind(|tile| tile.path.is(inside))
    }) {
        let a = disk_raster::frame_area(picked);
        parts.push(
            Element::container("disk-selected-tile")
                .layout(absolute(a.x, a.y, a.width, a.height))
                .style(Style {
                    border: Some(Token::new(color::ON_SURFACE)),
                    ..Style::default()
                }),
        );
    }
    let pointer = cx
        .is_hovered("disk-treemap-area")
        .then(|| cx.pointer_over("disk-treemap-area"))
        .flatten();
    let hovered = pointer.and_then(|point| disk_raster::tile_at(tiles, point));
    let card = pointer.zip(hovered).and_then(|(point, tile)| {
        let info = state.tile_info(tile)?;
        Some(crate::disk_hover::card(cx, &info, point, size))
    });
    let picked = {
        let (layout, zoom) = (layout.clone(), state.zoom.clone());
        move |at: (f32, f32)| {
            let tile = disk_raster::tile_at(&layout.as_ref()?.tiles, at)?;
            Some(zoom.iter().cloned().chain(tile.path.names()).collect::<Vec<_>>())
        }
    };
    let (select, context) = (picked.clone(), picked);
    let area = Element::new("disk-treemap-area", Role::Canvas)
        .named("Treemap")
        .layout(LayoutStyle {
            size: fixed(size.0, size.1),
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .cursor(Cursor::Pointer)
        .on_pointer_down(move |press| match select((press.x, press.y)) {
            Some(path) if press.clicks >= 2 => Msg::DiskOpen(path),
            Some(path) => Msg::DiskSelect(path),
            None => Msg::DiskMenuClose,
        })
        .wheel_zooms()
        .on_pinch(move |pinch| Msg::DiskWheel(pinch.scale > 1.0))
        .on_context_menu(move |press| match context((press.x, press.y)) {
            Some(path) => Msg::DiskMenu(path, press.x, press.y),
            None => Msg::DiskMenuClose,
        })
        .with_children(parts)
        .with_children(card);
    match state.menu.as_ref().filter(|menu| !menu.in_row) {
        Some(menu) => area.child(crate::disk_menu::view(
            menu,
            state.selected_node().is_some_and(Node::is_folder),
        )),
        None => area,
    }
}

pub fn view(cx: &ViewCx, state: &DiskState, view: &DiskView) -> Element<Msg> {
    let area_key = "disk-area";
    let size = cx
        .viewport(area_key)
        .map_or((940.0, 580.0), |size| (size.width, size.height));
    let mut area = Element::container(area_key).layout(LayoutStyle {
        grow: 1.0,
        size: Size {
            width: Dimension::Px(0.0),
            height: Dimension::Auto,
        },
        overflow_x: Overflow::Clip,
        overflow_y: Overflow::Scroll,
        ..LayoutStyle::default()
    });
    if state.tree.is_some() {
        match state.mode {
            Mode::Treemap => area = area.child(treemap(cx, size, state, view)),
            Mode::Rings => {
                if let Some(tree) = state.shown().as_deref() {
                    area = area.child(crate::disk_rings::rings(cx, tree, size, state, view.levels));
                }
            }
        }
    }
    let body = Element::container("disk-body")
        .layout(LayoutStyle {
            gap: 5.0,
            grow: 1.0,
            size: Size {
                width: Dimension::Auto,
                height: Dimension::Px(0.0),
            },
            ..LayoutStyle::default()
        })
        .child(area);
    let body = if state.extensions_open {
        body.child(crate::disk_extensions::panel(state))
    } else {
        body
    };
    Element::container("disk-usage")
        .layout(LayoutStyle {
            direction: FlexDirection::Column,
            grow: 1.0,
            gap: 5.0,
            ..LayoutStyle::default()
        })
        .child(crate::disk_toolbar::toolbar(cx, state, view))
        .child(body)
        .child(selection_line(state))
}

/// The line under the chart: the path of the picked item, its kind, size and share.
fn selection_line(state: &DiskState) -> Element<Msg> {
    let line = state.selection_info().map_or_else(String::new, |info| info.line());
    Element::container("disk-selection")
        .layout(LayoutStyle {
            size: Size {
                width: Dimension::Auto,
                height: Dimension::Px(SELECTION_LINE),
            },
            align_items: Align::Center,
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .child(text_line(
            "disk-selection-text",
            line,
            typography::BODY,
            color::ON_SURFACE,
        ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::disk_tree;

    #[test]
    fn the_sample_is_four_levels_deep() {
        assert_eq!(disk_tree::sample().depth(), 5);
    }

    #[test]
    fn zooming_into_a_folder_shows_it_and_the_buttons_go_back() {
        let mut state = DiskState {
            tree: Some(disk_tree::sample()),
            ..DiskState::default()
        };
        state.zoom_to(DiskZoom::Into(vec!["Documents".to_owned(), "old".to_owned()]));
        assert_eq!(state.shown_name(), Some("old"));
        state.zoom_to(DiskZoom::Up);
        assert_eq!(state.shown_name(), Some("Documents"));
        state.zoom_to(DiskZoom::Reset);
        assert_eq!(state.shown_name(), Some("data"));
    }

    #[test]
    fn ctrl_click_on_a_type_button_hides_and_shows_the_files_of_that_type() {
        let mut state = DiskState {
            tree: Some(disk_tree::sample()),
            ..DiskState::default()
        };
        let whole = state.shown().unwrap().size;
        state.click_type(Category::Image, true);
        assert!(state.shown().unwrap().size < whole);
        assert_eq!(state.tree.as_ref().unwrap().size, whole);
        state.click_type(Category::Image, true);
        assert_eq!(state.shown().unwrap().size, whole);
    }

    #[test]
    fn a_plain_click_on_a_type_keeps_only_that_type() {
        let mut state = DiskState::default();
        state.click_type(Category::Image, false);
        assert_eq!(state.hidden_types.len(), Category::TYPES.len() - 1);
        assert!(!state.hidden_types.contains(&Category::Image));
        state.click_type(Category::Image, false);
        assert!(state.hidden_types.is_empty());
    }

    #[test]
    fn treemap_tiles_of_folders_know_their_path() {
        let tiles = disk_tree::treemap(
            &disk_tree::sample(),
            Area {
                x: 0.0,
                y: 0.0,
                width: 900.0,
                height: 600.0,
            },
            &TreemapOptions::default(),
        );
        assert!(tiles.iter().any(|tile| tile.path.is(&["Documents"])));
    }
}
