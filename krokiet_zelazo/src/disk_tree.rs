//! The made-up directory tree of Disk Usage and its two layouts: a squarified treemap where a large enough directory
//! gets a header bar, and a sunburst of rings around the root. Colours and sizes follow `czkawka_core`'s disk usage
//! (`category.rs`, `layout/treemap.rs`) and Krokiet's renderer (`disk_usage/render.rs`).

use std::{borrow::Cow, sync::Arc};

use krokiet_zelazo_widgets::icons::Icon;
use rayon::prelude::*;
use zelazo::theme::Color;

use crate::tile_path::TilePath;

/// Header bars of directories, and the shorter side a directory needs for one.
pub const HEADER: f32 = 18.0;
const MIN_HEADER_SIDE: f32 = 70.0;
const DIRECTORY_BRIGHTNESS: f32 = 0.62;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Category {
    Folder,
    Audio,
    Video,
    Image,
    Archive,
    Document,
    Code,
    DiskImage,
    Binary,
    Other,
    /// A file outside the highlighted extension; never in a scan.
    Faded,
}

impl Category {
    pub const fn from_file_category(category: czkawka_core::tools::disk_usage::category::FileCategory) -> Self {
        use czkawka_core::tools::disk_usage::category::FileCategory;
        match category {
            FileCategory::Folder => Self::Folder,
            FileCategory::Audio => Self::Audio,
            FileCategory::Video => Self::Video,
            FileCategory::Image => Self::Image,
            FileCategory::Archive => Self::Archive,
            FileCategory::Document => Self::Document,
            FileCategory::Code => Self::Code,
            FileCategory::DiskImage => Self::DiskImage,
            FileCategory::Binary => Self::Binary,
            FileCategory::Other => Self::Other,
        }
    }

    /// The name of the type as `czkawka_core` spells it.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Folder => "Folder",
            Self::Audio => "Audio",
            Self::Video => "Video",
            Self::Image => "Image",
            Self::Archive => "Archive",
            Self::Document => "Document",
            Self::Code => "Code",
            Self::DiskImage => "Disk image",
            Self::Binary => "Binary",
            Self::Other => "Other",
            Self::Faded => "",
        }
    }

    /// In the order of the type buttons of the toolbar.
    pub const TYPES: [Self; 9] = [
        Self::Audio,
        Self::Video,
        Self::Image,
        Self::Archive,
        Self::Document,
        Self::Code,
        Self::DiskImage,
        Self::Binary,
        Self::Other,
    ];

    pub fn color(self) -> Color {
        let [r, g, b] = match self {
            Self::Folder => [105, 115, 135],
            Self::Audio => [240, 202, 87],
            Self::Video => [228, 87, 88],
            Self::Image => [174, 110, 247],
            Self::Archive => [224, 151, 78],
            Self::Document => [84, 160, 255],
            Self::Code => [72, 201, 176],
            Self::DiskImage => [76, 201, 240],
            Self::Binary => [120, 126, 255],
            Self::Other => [141, 153, 174],
            Self::Faded => [88, 92, 102],
        };
        Color::rgb(r, g, b)
    }

    pub fn icon(self) -> Icon {
        match self {
            Self::Audio => Icon::TypeAudio,
            Self::Video => Icon::TypeVideo,
            Self::Image => Icon::TypeImage,
            Self::Archive => Icon::TypeArchive,
            Self::Document => Icon::TypeDocument,
            Self::Code => Icon::TypeCode,
            Self::DiskImage => Icon::TypeDiskImage,
            Self::Binary => Icon::TypeBinary,
            Self::Folder => Icon::Dir,
            Self::Other | Self::Faded => Icon::TypeOther,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Node {
    pub name: String,
    pub size: u64,
    pub category: Category,
    pub children: Vec<Self>,
    pub totals: Totals,
}

/// The bytes of a folder by file category, counted once when first asked for (the colour of every folder, on every
/// hover, would walk its whole subtree again).
#[derive(Clone, Debug, Default)]
pub struct Totals {
    sums: std::sync::OnceLock<Arc<[(Category, u64)]>>,
    depth: std::sync::OnceLock<usize>,
}

impl PartialEq for Totals {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl Node {
    /// The descendant reached by following the child names in `path`; stops at the last one found.
    pub fn descend(&self, path: &[String]) -> &Self {
        path.iter().fold(self, |node, name| {
            node.children.iter().find(|child| &child.name == name).unwrap_or(node)
        })
    }

    pub(crate) fn file(name: &str, size: u64, category: Category) -> Self {
        Self {
            name: name.to_owned(),
            size,
            category,
            children: Vec::new(),
            totals: Totals::default(),
        }
    }

    pub(crate) fn folder(name: &str, mut children: Vec<Self>) -> Self {
        children.sort_by_key(|child| std::cmp::Reverse(child.size));
        Self {
            name: name.to_owned(),
            size: children.iter().map(|child| child.size).sum(),
            category: Category::Folder,
            children,
            totals: Totals::default(),
        }
    }

    pub fn is_folder(&self) -> bool {
        self.category == Category::Folder
    }

    /// The node without files of the `hidden` types; folders are measured again and dropped when nothing is left in them.
    pub fn without(&self, hidden: &[Category]) -> Self {
        if !self.is_folder() {
            return self.clone();
        }
        let children: Vec<Self> = self
            .children
            .iter()
            .filter(|child| child.is_folder() || !hidden.contains(&child.category))
            .map(|child| child.without(hidden))
            .filter(|child| !child.is_folder() || !child.children.is_empty())
            .collect();
        Self {
            name: self.name.clone(),
            size: children.iter().map(|child| child.size).sum(),
            category: Category::Folder,
            children,
            totals: Totals::default(),
        }
    }

    /// The category holding most of the bytes under a directory: what colours it where it has no header.
    pub fn dominant(&self) -> Category {
        if !self.is_folder() {
            return self.category;
        }
        let totals = self.totals();
        let colored = totals.iter().filter(|(category, _)| *category != Category::Faded);
        colored.max_by_key(|(_, size)| *size).map_or_else(
            || totals.first().map_or(Category::Other, |(category, _)| *category),
            |(category, _)| *category,
        )
    }

    pub fn file_count(&self) -> usize {
        if self.children.is_empty() && self.category != Category::Folder {
            1
        } else {
            self.children.iter().map(Self::file_count).sum()
        }
    }

    pub fn totals(&self) -> &[(Category, u64)] {
        self.shared_totals_ref()
    }

    /// The same bytes by category, shared by every box that shows this folder.
    pub fn shared_totals(&self) -> Arc<[(Category, u64)]> {
        Arc::clone(self.totals.sums.get_or_init(|| self.count_totals()))
    }

    fn shared_totals_ref(&self) -> &[(Category, u64)] {
        self.totals.sums.get_or_init(|| self.count_totals())
    }

    fn count_totals(&self) -> Arc<[(Category, u64)]> {
        {
            let mut totals: Vec<(Category, u64)> = Vec::new();
            for child in &self.children {
                if child.is_folder() {
                    for (category, size) in child.totals() {
                        add(&mut totals, *category, *size);
                    }
                } else {
                    add(&mut totals, child.category, child.size);
                }
            }
            Arc::from(totals)
        }
    }

    /// The levels of the tree below and including this node.
    pub fn depth(&self) -> usize {
        *self
            .totals
            .depth
            .get_or_init(|| 1 + self.children.iter().map(Self::depth).max().unwrap_or(0))
    }

    /// Forgets what was counted below this folder: its content changed.
    pub fn forget_totals(&mut self) {
        self.totals = Totals::default();
    }

    /// The colour of the node's area: files in their category's, directories darker in their dominant one's.
    pub fn color(&self) -> Color {
        let color = self.dominant().color();
        if !self.is_folder() {
            return color;
        }
        let dim = |channel: u8| (f32::from(channel) * DIRECTORY_BRIGHTNESS).round() as u8;
        Color::rgb(dim(color.r), dim(color.g), dim(color.b))
    }
}

fn add(totals: &mut Vec<(Category, u64)>, category: Category, size: u64) {
    if let Some(entry) = totals.iter_mut().find(|(known, _)| *known == category) {
        entry.1 += size;
    } else {
        totals.push((category, size));
    }
}

const KIB: u64 = 1024;

/// A made-up kind of file: its extension, name stem, category and the size of its biggest example.
struct Kind {
    extension: &'static str,
    stem: &'static str,
    category: Category,
    largest: u64,
}

const MIB: u64 = KIB * KIB;
const KINDS: [Kind; 12] = [
    Kind {
        extension: "jpg",
        stem: "IMG",
        category: Category::Image,
        largest: 200 * MIB,
    },
    Kind {
        extension: "jpg",
        stem: "holiday",
        category: Category::Image,
        largest: 200 * MIB,
    },
    Kind {
        extension: "png",
        stem: "screenshot",
        category: Category::Image,
        largest: 150 * MIB,
    },
    Kind {
        extension: "mp3",
        stem: "track",
        category: Category::Audio,
        largest: 200 * MIB,
    },
    Kind {
        extension: "flac",
        stem: "album",
        category: Category::Audio,
        largest: 450 * MIB,
    },
    Kind {
        extension: "mp4",
        stem: "clip",
        category: Category::Video,
        largest: 300 * MIB,
    },
    Kind {
        extension: "mkv",
        stem: "movie",
        category: Category::Video,
        largest: 400 * MIB,
    },
    Kind {
        extension: "zip",
        stem: "backup",
        category: Category::Archive,
        largest: 650 * MIB,
    },
    Kind {
        extension: "pdf",
        stem: "document",
        category: Category::Document,
        largest: 650 * MIB,
    },
    Kind {
        extension: "rs",
        stem: "module",
        category: Category::Code,
        largest: 500 * MIB,
    },
    Kind {
        extension: "iso",
        stem: "installer",
        category: Category::DiskImage,
        largest: 650 * MIB,
    },
    Kind {
        extension: "bin",
        stem: "data",
        category: Category::Binary,
        largest: 650 * MIB,
    },
];
const TOP_FOLDERS: [&str; 10] = [
    "Photos",
    "Music",
    "Videos",
    "Documents",
    "Downloads",
    "Projects",
    "Backups",
    "Games",
    "Archive",
    "Work",
];

/// The next value of a small deterministic generator.
pub(crate) const fn next_random(seed: &mut u64) -> u64 {
    *seed = seed
        .wrapping_mul(6_364_136_223_846_793_005)
        .wrapping_add(1_442_695_040_888_963_407);
    *seed >> 33
}

/// About `count` made-up files of many kinds and very different sizes (a few huge, most small) in folders of fifty,
/// under folders that nest five deep: a big disk for the mock, the same on every run.
pub fn many(count: usize) -> Node {
    const FILES_PER_FOLDER: usize = 50;
    const FOLDERS_PER_FOLDER: usize = 10;
    const RANDOM_RANGE: f64 = (1_u64 << 31) as f64;
    fn build(name: &str, files: usize, made: &mut usize, seed: &mut u64) -> Node {
        let mut children = Vec::new();
        if files <= FILES_PER_FOLDER {
            for _ in 0..files {
                *made += 1;
                let kind = KINDS.get(next_random(seed) as usize % KINDS.len()).unwrap_or(&KINDS[0]);
                let share = next_random(seed) as f64 / RANDOM_RANGE;
                let size = 1 + (kind.largest as f64 * share.powi(3)) as u64;
                children.push(Node::file(
                    &format!("{}_{}.{}", kind.stem, *made, kind.extension),
                    size,
                    kind.category,
                ));
            }
        } else {
            let share = files.div_ceil(FOLDERS_PER_FOLDER);
            let mut left = files;
            for index in 0..FOLDERS_PER_FOLDER {
                let take = share.min(left);
                if take == 0 {
                    break;
                }
                left -= take;
                let child = match TOP_FOLDERS.get(index) {
                    Some(top) if name == "data" => (*top).to_owned(),
                    _ => format!("{name}_{index}"),
                };
                children.push(build(&child, take, made, seed));
            }
        }
        Node::folder(name, children)
    }
    build("data", count.max(1), &mut 0, &mut 0x5EED)
}

/// The directory the screenshots of the original measured.
pub fn sample() -> Node {
    let file = 120_000;
    Node::folder(
        "data",
        vec![
            Node::folder(
                "Projects",
                vec![
                    Node::folder(
                        "zelazo",
                        vec![Node::folder(
                            "target",
                            vec![Node::file("big_build.bin", 5_000_000, Category::Binary)],
                        )],
                    ),
                    Node::file("report.pdf", file, Category::Document),
                    Node::file("notes.tmp", 0, Category::Other),
                ],
            ),
            Node::folder(
                "Documents",
                vec![
                    Node::folder(
                        "old",
                        vec![
                            Node::file("holiday.jpg", file, Category::Image),
                            Node::file("report_final.pdf", file, Category::Document),
                        ],
                    ),
                    Node::file("report.pdf", file, Category::Document),
                    Node::file("empty.txt", 0, Category::Document),
                ],
            ),
            Node::folder(
                "Music",
                vec![
                    Node::file("song.mp3", file, Category::Audio),
                    Node::file("song_copy.mp3", file, Category::Audio),
                    Node::file("empty.log", 0, Category::Other),
                ],
            ),
            Node::folder(
                "Photos",
                vec![
                    Node::folder("2023", vec![Node::file("IMG_0001.jpg", file, Category::Image)]),
                    Node::folder("Backup", vec![Node::file("IMG_0001.jpg", file, Category::Image)]),
                ],
            ),
            Node::folder("Empty", vec![Node::folder("Nested", Vec::new())]),
        ],
    )
}

/// "4.88 MiB", as czkawka formats sizes.
pub fn format_size(bytes: u64) -> String {
    let units = ["B", "KiB", "MiB", "GiB", "TiB", "PiB"];
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= KIB as f64 && unit + 1 < units.len() {
        value /= KIB as f64;
        unit += 1;
    }
    if unit == 0 {
        format!("{bytes} B")
    } else {
        format!("{value:.2} {}", units.get(unit).copied().unwrap_or("B"))
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Area {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

/// One box of the treemap: a file, a directory without a header (drawn whole), or a directory's header bar.
#[derive(Clone, Debug, PartialEq)]
pub struct Tile {
    pub area: Area,
    /// The whole box of an opened folder (its `area` is the header bar); the same as `area` for the rest.
    pub span: Area,
    pub depth: usize,
    pub header: Option<String>,
    pub color: Color,
    pub size: u64,
    pub kind: TileKind,
    /// Names of the folders from the shown root down to this box, the box included.
    pub path: TilePath,
}

/// What a box stands for, which says how it is painted.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TileKind {
    File(Category),
    /// A folder whose content is drawn inside it, with a bar of its name when `Tile::header` is set.
    Opened,
    /// A folder too small to open: its bytes by category, as bands.
    Block(Arc<[(Category, u64)]>),
    /// This many entries too small for a box of their own.
    Small(usize),
}

/// Layout of `sizes` (largest first) into `area` as `czkawka_core`'s treemap does it: the list is cut where its two
/// halves are the closest in total, and the area across its longer side in the same proportion, again in each half.
fn arrange(sizes: &[u64], area: Area, min_px: f32) -> Vec<Area> {
    let total: f64 = sizes.iter().map(|size| *size as f64).sum();
    if total <= 0.0 || area.width <= 0.0 || area.height <= 0.0 {
        return vec![
            Area {
                width: 0.0,
                height: 0.0,
                ..area
            };
            sizes.len()
        ];
    }
    let scale = f64::from(area.width) * f64::from(area.height) / total;
    let areas: Vec<f64> = sizes.iter().map(|size| *size as f64 * scale).collect();
    let mut placed = Vec::with_capacity(sizes.len());
    split(&areas, area, min_px, &mut placed);
    placed
}

/// A region narrower than `min_px` in either direction holds only boxes that are not drawn, so they all get the region
/// itself, which `place` drops, instead of being cut one by one (a folder of a million small files costs nothing).
fn split(areas: &[f64], area: Area, min_px: f32, placed: &mut Vec<Area>) {
    if area.width < min_px || area.height < min_px {
        placed.extend(std::iter::repeat_n(area, areas.len()));
        return;
    }
    match areas {
        [] => {}
        [_] => placed.push(area),
        _ => {
            let total: f64 = areas.iter().sum();
            let (count, first_total) = closest_to_half(areas, total);
            let (first, rest) = areas.split_at(count);
            let share = (first_total / total).clamp(MIN_SPLIT_SHARE, 1.0 - MIN_SPLIT_SHARE) as f32;
            let (left, right) = if area.width >= area.height {
                let width = area.width * share;
                (
                    Area { width, ..area },
                    Area {
                        x: area.x + width,
                        width: area.width - width,
                        ..area
                    },
                )
            } else {
                let height = area.height * share;
                (
                    Area { height, ..area },
                    Area {
                        y: area.y + height,
                        height: area.height - height,
                        ..area
                    },
                )
            };
            split(first, left, min_px, placed);
            split(rest, right, min_px, placed);
        }
    }
}

/// How many leading areas add up closest to half of `total` (at least one, not all) and what they add up to.
fn closest_to_half(areas: &[f64], total: f64) -> (usize, f64) {
    let target = total / 2.0;
    let mut cumulative = 0.0;
    let mut best = (1, f64::INFINITY, 0.0);
    for (count, area) in areas.iter().take(areas.len() - 1).enumerate() {
        cumulative += area;
        let difference = (cumulative - target).abs();
        if difference >= best.1 {
            break;
        }
        best = (count + 1, difference, cumulative);
    }
    (best.0, best.2)
}

/// Every tile of `node` in `area`, parents before children, so painting in order puts headers under nothing.
/// The boxes of `node`'s tree in `area`; with `headers`, a folder big enough gets a bar with its name above its
/// contents, without them its contents fill its box.
pub fn treemap(node: &Node, area: Area, options: &TreemapOptions) -> Vec<Tile> {
    let mut tiles = Vec::new();
    place(node, area, (0, options, 0), &TilePath::default(), &mut tiles);
    tiles
}

/// What the "Detail" sliders of the Disk Usage settings change in the treemap.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TreemapOptions {
    pub headers: bool,
    /// Entries smaller than this part of their folder are drawn as one block of small entries.
    pub group_fraction: f64,
    /// Boxes with a side shorter than this many pixels are left out.
    pub min_item_px: f32,
    /// A folder whose box is narrower than this many pixels is one block without its contents (0: never).
    pub folder_block_px: f32,
}

impl Default for TreemapOptions {
    fn default() -> Self {
        Self {
            headers: true,
            group_fraction: 1e-6,
            min_item_px: 1.0,
            folder_block_px: 0.0,
        }
    }
}

/// Keeps a cut away from the very edge of an area.
const MIN_SPLIT_SHARE: f64 = 1e-9;
const SMALL_ENTRIES: &str = "Small entries";

/// The children worth a box of their own and, last, one made of the sizes of all the smaller ones.
fn visible_children(node: &Node, group_fraction: f64) -> Vec<(Cow<'_, Node>, usize)> {
    let threshold = (node.size as f64 * group_fraction) as u64;
    let (large, small): (Vec<&Node>, Vec<&Node>) = node
        .children
        .iter()
        .filter(|child| child.size > 0)
        .partition(|child| child.size >= threshold.max(1));
    let mut shown: Vec<(Cow<'_, Node>, usize)> = large.into_iter().map(|child| (Cow::Borrowed(child), 0)).collect();
    let grouped: u64 = small.iter().map(|child| child.size).sum();
    if small.len() > 1 && grouped > 0 {
        shown.push((
            Cow::Owned(Node::file(SMALL_ENTRIES, grouped, Category::Other)),
            small.len(),
        ));
    } else {
        shown.extend(small.into_iter().map(|child| (Cow::Borrowed(child), 0)));
    }
    shown.sort_by_key(|(child, _)| std::cmp::Reverse(child.size));
    shown
}

/// The last folder of a node's name: a scanned root is named by the whole path, Krokiet shows only its last part.
pub fn display_name(node: &Node) -> &str {
    std::path::Path::new(&node.name)
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or(&node.name)
}

fn place(
    node: &Node,
    area: Area,
    (depth, options, omitted): (usize, &TreemapOptions, usize),
    path: &TilePath,
    tiles: &mut Vec<Tile>,
) {
    if area.width < options.min_item_px.max(1.0) || area.height < options.min_item_px.max(1.0) {
        return;
    }
    if depth > 0 {
        place_inside(node, area, (depth, options, omitted), &path.child(&node.name), tiles);
    } else {
        place_inside(node, area, (depth, options, omitted), path, tiles);
    }
}

fn place_inside(
    node: &Node,
    area: Area,
    (depth, options, omitted): (usize, &TreemapOptions, usize),
    path: &TilePath,
    tiles: &mut Vec<Tile>,
) {
    let side = area.width.min(area.height);
    let open = node.is_folder() && side >= options.folder_block_px && !node.children.is_empty();
    if !open {
        let kind = if omitted > 0 {
            TileKind::Small(omitted)
        } else if node.is_folder() {
            TileKind::Block(node.shared_totals())
        } else {
            TileKind::File(node.category)
        };
        tiles.push(Tile {
            area,
            span: area,
            depth,
            header: None,
            color: node.color(),
            size: node.size,
            kind,
            path: path.clone(),
        });
        return;
    }
    let grey = (52 + 9 * depth as u32).min(140) as u8;
    let has_header = options.headers && side >= MIN_HEADER_SIDE;
    tiles.push(Tile {
        area: if has_header {
            Area { height: HEADER, ..area }
        } else {
            area
        },
        span: area,
        depth,
        header: has_header.then(|| format!("{}  {}", display_name(node), format_size(node.size))),
        color: Color::rgb(grey, grey, grey),
        size: node.size,
        kind: TileKind::Opened,
        path: path.clone(),
    });
    let inner = if has_header {
        Area {
            y: area.y + HEADER,
            height: area.height - HEADER,
            ..area
        }
    } else {
        area
    };
    let shown = visible_children(node, options.group_fraction);
    let sizes: Vec<u64> = shown.iter().map(|(child, _)| child.size).collect();
    let areas = arrange(&sizes, inner, options.min_item_px.max(1.0));
    if depth < PARALLEL_DEPTH && shown.len() > 1 {
        // Each subtree is laid out into a vector of its own, which keeps the order parents-first inside it.
        let parts: Vec<Vec<Tile>> = shown
            .par_iter()
            .zip(areas)
            .map(|((child, count), child_area)| {
                let mut part = Vec::new();
                place(child, child_area, (depth + 1, options, *count), path, &mut part);
                part
            })
            .collect();
        tiles.reserve(parts.iter().map(Vec::len).sum());
        tiles.extend(parts.into_iter().flatten());
    } else {
        for ((child, count), child_area) in shown.iter().zip(areas) {
            place(child, child_area, (depth + 1, options, *count), path, tiles);
        }
    }
}

/// The folders this deep or less are laid out on all cores: a zoom step on a tree of millions of entries took 100 to
/// 150 ms on the window's thread, which showed up as a stalled frame.
const PARALLEL_DEPTH: usize = 3;

/// One sector of the sunburst: a ring from `inner` to `outer` radius, between two angles (radians, clockwise
/// from the top).
#[derive(Clone, Debug, PartialEq)]
pub struct Sector {
    pub inner: f32,
    pub outer: f32,
    pub start: f32,
    pub end: f32,
    pub color: Color,
    /// Names from the drawn node down to this sector's item.
    pub path: Vec<String>,
}

/// The rings of `node`'s descendants, `levels` deep, from `hole` outwards in rings `width` thick.
pub fn sunburst(node: &Node, hole: f32, width: f32, levels: usize) -> Vec<Sector> {
    let mut sectors = Vec::new();
    ring(
        node,
        0.0,
        std::f32::consts::TAU,
        hole,
        width,
        levels,
        &mut Vec::new(),
        &mut sectors,
    );
    sectors
}

/// A sector whose outer edge is shorter than this is not drawn (nor its content): it would not show.
const MIN_ARC_PX: f32 = 1.0;

fn ring(
    node: &Node,
    start: f32,
    span: f32,
    radius: f32,
    width: f32,
    levels: usize,
    path: &mut Vec<String>,
    out: &mut Vec<Sector>,
) {
    if levels == 0 || node.size == 0 {
        return;
    }
    let mut angle = start;
    for child in &node.children {
        let share = span * child.size as f32 / node.size as f32;
        if share * (radius + width) >= MIN_ARC_PX {
            path.push(child.name.clone());
            out.push(Sector {
                inner: radius,
                outer: radius + width,
                start: angle,
                end: angle + share,
                color: child.color(),
                path: path.clone(),
            });
            ring(child, angle, share, radius + width, width, levels - 1, path, out);
            path.pop();
        }
        angle += share;
    }
}

/// The sector under `point` in a chart whose rings are centred on `center`.
pub fn sector_at(sectors: &[Sector], center: (f32, f32), point: (f32, f32)) -> Option<&Sector> {
    let (dx, dy) = (point.0 - center.0, center.1 - point.1);
    let radius = dx.hypot(dy);
    let angle = dx.atan2(dy).rem_euclid(std::f32::consts::TAU);
    sectors
        .iter()
        .find(|sector| radius >= sector.inner && radius < sector.outer && angle >= sector.start && angle < sector.end)
}

/// The widest piece a sector is filled in: a ring that goes all the way round has its two edges meet at one angle, a
/// degenerate polygon that a GPU tessellator can turn into a few straight sides (a hexagon for a 130 GB folder alone in
/// its parent), so a wide sector is filled as several narrow ones.
const MAX_FILL_SPAN: f32 = std::f32::consts::FRAC_PI_2;

/// Each piece reaches this far (radians) into the next so the antialiased joints leave no seam.
const PIECE_OVERLAP: f32 = 0.004;

/// `sector` cut into pieces of at most [`MAX_FILL_SPAN`] that together cover it.
pub fn fill_pieces(sector: &Sector) -> Vec<Sector> {
    let count = (((sector.end - sector.start) / MAX_FILL_SPAN).ceil() as usize).max(1);
    let span = (sector.end - sector.start) / count as f32;
    (0..count)
        .map(|piece| Sector {
            start: sector.start + span * piece as f32,
            end: sector.start + span * (piece + 1) as f32 + if piece + 1 < count { PIECE_OVERLAP } else { 0.0 },
            path: Vec::new(),
            ..sector.clone()
        })
        .collect()
}

/// The outline of a sector as a polygon, one point every few degrees, in a box `center` wide around the centre.
pub fn sector_points(sector: &Sector, center: (f32, f32)) -> Vec<[f32; 2]> {
    let steps = ((sector.end - sector.start).to_degrees() / 3.0).ceil().max(1.0) as usize;
    let at = |radius: f32, angle: f32| [center.0 + radius * angle.sin(), center.1 - radius * angle.cos()];
    let mut points = Vec::with_capacity(2 * steps + 2);
    for step in 0..=steps {
        points.push(at(
            sector.outer,
            sector.start + (sector.end - sector.start) * step as f32 / steps as f32,
        ));
    }
    for step in (0..=steps).rev() {
        points.push(at(
            sector.inner,
            sector.start + (sector.end - sector.start) * step as f32 / steps as f32,
        ));
    }
    points
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_point_in_a_ring_finds_its_sector() {
        let tree = sample();
        let sectors = sunburst(&tree, 40.0, 30.0, 2);
        let first = sectors.first().expect("a sector");
        let middle = f32::midpoint(first.start, first.end);
        let radius = f32::midpoint(first.inner, first.outer);
        let point = (100.0 + radius * middle.sin(), 100.0 - radius * middle.cos());
        let found = sector_at(&sectors, (100.0, 100.0), point).expect("found");
        assert_eq!(found.path, first.path);
        assert!(sector_at(&sectors, (100.0, 100.0), (100.0, 100.0)).is_none());
    }

    #[test]
    fn the_treemap_fills_its_area_and_large_directories_get_headers() {
        let tree = sample();
        let area = Area {
            x: 0.0,
            y: 0.0,
            width: 940.0,
            height: 580.0,
        };
        let tiles = treemap(&tree, area, &TreemapOptions::default());
        assert_eq!(tiles[0].header.as_deref(), Some("data  5.68 MiB"));
        let files: f32 = tiles
            .iter()
            .filter(|tile| tile.header.is_none())
            .map(|t| t.area.width * t.area.height)
            .sum();
        let expected = 940.0 * (580.0 - HEADER);
        let headers: f32 = tiles
            .iter()
            .skip(1)
            .filter(|t| t.header.is_some())
            .map(|t| t.area.width * HEADER)
            .sum();
        assert!(
            (files + headers - expected).abs() < 1.0,
            "{files} + {headers} of {expected}"
        );
        assert_eq!(format_size(5_960_000), "5.68 MiB");
        assert_eq!(tree.children[0].dominant(), Category::Binary);
    }

    #[test]
    fn hiding_a_type_removes_its_files_and_empty_folders() {
        let tree = sample();
        let total = tree.size;
        let without_images = tree.without(&[Category::Image]);
        assert!(without_images.size < total);
        fn count(node: &Node, category: Category) -> usize {
            usize::from(node.category == category)
                + node.children.iter().map(|child| count(child, category)).sum::<usize>()
        }
        assert_eq!(count(&without_images, Category::Image), 0);
        assert_eq!(
            without_images.size,
            without_images.children.iter().map(|child| child.size).sum::<u64>()
        );
        let all: Vec<Category> = Category::TYPES.to_vec();
        let nothing = tree.without(&all);
        assert!(nothing.children.is_empty());
        assert_eq!(nothing.size, 0);
    }

    #[test]
    fn small_entries_are_grouped_and_tiny_boxes_dropped() {
        let boxes = |tree: &Node, area, options: &TreemapOptions| {
            treemap(tree, area, options)
                .iter()
                .filter(|tile| tile.kind != TileKind::Opened)
                .count()
        };
        let tree = Node::folder(
            "root",
            vec![
                Node::file("big", 1_000_000, Category::Video),
                Node::file("a", 20_000, Category::Other),
                Node::file("b", 20_000, Category::Other),
            ],
        );
        let area = Area {
            x: 0.0,
            y: 0.0,
            width: 400.0,
            height: 300.0,
        };
        let plain = TreemapOptions {
            headers: false,
            group_fraction: 1e-6,
            ..TreemapOptions::default()
        };
        assert_eq!(boxes(&tree, area, &plain), 3);
        let grouped = TreemapOptions {
            group_fraction: 0.05,
            ..plain
        };
        assert_eq!(boxes(&tree, area, &grouped), 2);
        let coarse = TreemapOptions {
            min_item_px: 150.0,
            ..plain
        };
        assert_eq!(boxes(&tree, area, &coarse), 1);
    }

    #[test]
    fn sunburst_sectors_go_round_once_per_level() {
        let sectors = sunburst(&sample(), 110.0, 30.0, 6);
        let first: f32 = sectors
            .iter()
            .filter(|s| (s.inner - 110.0).abs() < 1e-3)
            .map(|s| s.end - s.start)
            .sum();
        assert!((first - std::f32::consts::TAU).abs() < 1e-3);
        let points = sector_points(&sectors[0], (0.0, 0.0));
        assert!(points.len() > 4);
    }
}

#[cfg(test)]
mod fill_tests {
    use super::*;

    #[test]
    fn a_ring_all_the_way_round_is_filled_in_four_pieces_that_meet() {
        let sector = Sector {
            inner: 10.0,
            outer: 20.0,
            start: 0.0,
            end: std::f32::consts::TAU,
            color: Color::rgb(1, 2, 3),
            path: vec!["a".to_owned()],
        };
        let pieces = fill_pieces(&sector);
        assert_eq!(pieces.len(), 4);
        assert_eq!(pieces[0].start, 0.0);
        assert!((pieces[3].end - std::f32::consts::TAU).abs() < 1e-5);
        assert!(pieces.windows(2).all(|pair| pair[0].end >= pair[1].start));
    }

    #[test]
    fn a_narrow_sector_stays_whole() {
        let sector = Sector {
            inner: 1.0,
            outer: 2.0,
            start: 1.0,
            end: 1.2,
            color: Color::rgb(0, 0, 0),
            path: Vec::new(),
        };
        assert_eq!(fill_pieces(&sector).len(), 1);
    }
}

#[cfg(test)]
mod measure {
    use super::*;

    fn folder(depth: usize, width: usize, seed: &mut u64) -> Node {
        let children: Vec<Node> = (0..width)
            .map(|index| {
                *seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                let size = (*seed >> 40) % 100_000 + 1;
                if depth == 0 {
                    Node::file(&format!("f{index}"), size, Category::Other)
                } else {
                    folder(depth - 1, width, seed)
                }
            })
            .collect();
        Node::folder("d", children)
    }

    #[test]
    #[expect(clippy::print_stderr, reason = "the measurement is printed")]
    #[ignore = "a measurement: cargo test --profile rdebug --lib measure_big -- --ignored --nocapture"]
    fn measure_big_treemap() {
        let tree = folder(5, 12, &mut 7);
        let area = Area {
            x: 0.0,
            y: 0.0,
            width: 1900.0,
            height: 1000.0,
        };
        let start = std::time::Instant::now();
        let tiles = treemap(&tree, area, &TreemapOptions::default());
        eprintln!(
            "treemap of {} nodes: {} tiles in {:?}",
            12usize.pow(6),
            tiles.len(),
            start.elapsed()
        );
    }
}
