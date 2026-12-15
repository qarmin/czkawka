//! The made-up directory tree of Disk Usage and its two layouts: a squarified treemap where a large enough directory
//! gets a header bar, and a sunburst of rings around the root. Colours and sizes follow `czkawka_core`'s disk usage
//! (`category.rs`, `layout/treemap.rs`) and Krokiet's renderer (`disk_usage/render.rs`).

use std::borrow::Cow;

use krokiet_zelazo_widgets::icons::Icon;
use zelazo::theme::Color;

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
            Self::Other => Icon::TypeOther,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Node {
    pub name: String,
    pub size: u64,
    pub category: Category,
    pub children: Vec<Self>,
}

impl Node {
    /// The descendant reached by following the child names in `path`; stops at the last one found.
    pub fn descend(&self, path: &[String]) -> &Self {
        path.iter().fold(self, |node, name| {
            node.children.iter().find(|child| &child.name == name).unwrap_or(node)
        })
    }

    fn file(name: &str, size: u64, category: Category) -> Self {
        Self {
            name: name.to_owned(),
            size,
            category,
            children: Vec::new(),
        }
    }

    fn folder(name: &str, mut children: Vec<Self>) -> Self {
        children.sort_by_key(|child| std::cmp::Reverse(child.size));
        Self {
            name: name.to_owned(),
            size: children.iter().map(|child| child.size).sum(),
            category: Category::Folder,
            children,
        }
    }

    pub fn is_folder(&self) -> bool {
        self.category == Category::Folder
    }

    /// The category holding most of the bytes under a directory: what colours it where it has no header.
    pub fn dominant(&self) -> Category {
        if !self.is_folder() {
            return self.category;
        }
        let mut totals: Vec<(Category, u64)> = Vec::new();
        self.collect(&mut totals);
        totals
            .into_iter()
            .max_by_key(|(_, size)| *size)
            .map_or(Category::Other, |(category, _)| category)
    }

    fn collect(&self, totals: &mut Vec<(Category, u64)>) {
        if self.is_folder() {
            for child in &self.children {
                child.collect(totals);
            }
        } else if let Some(entry) = totals.iter_mut().find(|(category, _)| *category == self.category) {
            entry.1 += self.size;
        } else {
            totals.push((self.category, self.size));
        }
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

const KIB: u64 = 1024;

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
    let units = ["B", "KiB", "MiB", "GiB"];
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
    pub depth: usize,
    pub header: Option<String>,
    pub color: Color,
    /// Names of the folders from the shown root down to this box, the box included.
    pub path: Vec<String>,
}

/// Layout of `sizes` (largest first) into `area` as `czkawka_core`'s treemap does it: the list is cut where its two
/// halves are the closest in total, and the area across its longer side in the same proportion, again in each half.
fn arrange(sizes: &[u64], area: Area) -> Vec<Area> {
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
    split(&areas, area, &mut placed);
    placed
}

fn split(areas: &[f64], area: Area, placed: &mut Vec<Area>) {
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
            split(first, left, placed);
            split(rest, right, placed);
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
    place(node, area, (0, options), &mut Vec::new(), &mut tiles);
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
fn visible_children(node: &Node, group_fraction: f64) -> Vec<Cow<'_, Node>> {
    let threshold = (node.size as f64 * group_fraction) as u64;
    let (large, small): (Vec<&Node>, Vec<&Node>) = node
        .children
        .iter()
        .filter(|child| child.size > 0)
        .partition(|child| child.size >= threshold.max(1));
    let mut shown: Vec<Cow<'_, Node>> = large.into_iter().map(Cow::Borrowed).collect();
    let grouped: u64 = small.iter().map(|child| child.size).sum();
    if small.len() > 1 && grouped > 0 {
        shown.push(Cow::Owned(Node::file(SMALL_ENTRIES, grouped, Category::Other)));
    } else {
        shown.extend(small.into_iter().map(Cow::Borrowed));
    }
    shown.sort_by_key(|child| std::cmp::Reverse(child.size));
    shown
}

/// The root is named by its path; its header, as Krokiet's, only by the last folder of it.
fn shown_name(node: &Node, depth: usize) -> &str {
    if depth == 0 {
        std::path::Path::new(&node.name)
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or(&node.name)
    } else {
        &node.name
    }
}

fn place(
    node: &Node,
    area: Area,
    (depth, options): (usize, &TreemapOptions),
    path: &mut Vec<String>,
    tiles: &mut Vec<Tile>,
) {
    if area.width < options.min_item_px.max(1.0) || area.height < options.min_item_px.max(1.0) {
        return;
    }
    if depth > 0 {
        path.push(node.name.clone());
    }
    place_inside(node, area, (depth, options), path, tiles);
    if depth > 0 {
        path.pop();
    }
}

fn place_inside(
    node: &Node,
    area: Area,
    (depth, options): (usize, &TreemapOptions),
    path: &mut Vec<String>,
    tiles: &mut Vec<Tile>,
) {
    let side = area.width.min(area.height);
    let open = node.is_folder() && side >= options.folder_block_px && !node.children.is_empty();
    if !open {
        tiles.push(Tile {
            area,
            depth,
            header: None,
            color: node.color(),
            path: path.clone(),
        });
        return;
    }
    let inner = if options.headers && side >= MIN_HEADER_SIDE {
        let grey = (52 + 9 * depth as u32).min(140) as u8;
        tiles.push(Tile {
            area: Area { height: HEADER, ..area },
            depth,
            header: Some(format!("{}  {}", shown_name(node, depth), format_size(node.size))),
            color: Color::rgb(grey, grey, grey),
            path: path.clone(),
        });
        Area {
            y: area.y + HEADER,
            height: area.height - HEADER,
            ..area
        }
    } else {
        area
    };
    let shown = visible_children(node, options.group_fraction);
    let sizes: Vec<u64> = shown.iter().map(|child| child.size).collect();
    for (child, child_area) in shown.iter().zip(arrange(&sizes, inner)) {
        place(child, child_area, (depth + 1, options), path, tiles);
    }
}

/// One sector of the sunburst: a ring from `inner` to `outer` radius, between two angles (radians, clockwise
/// from the top).
#[derive(Clone, Debug, PartialEq)]
pub struct Sector {
    pub inner: f32,
    pub outer: f32,
    pub start: f32,
    pub end: f32,
    pub color: Color,
}

/// The rings of `node`'s descendants, `levels` deep, from `hole` outwards in rings `width` thick.
pub fn sunburst(node: &Node, hole: f32, width: f32, levels: usize) -> Vec<Sector> {
    let mut sectors = Vec::new();
    ring(node, 0.0, std::f32::consts::TAU, hole, width, levels, &mut sectors);
    sectors
}

fn ring(node: &Node, start: f32, span: f32, radius: f32, width: f32, levels: usize, out: &mut Vec<Sector>) {
    if levels == 0 || node.size == 0 {
        return;
    }
    let mut angle = start;
    for child in &node.children {
        let share = span * child.size as f32 / node.size as f32;
        if share > 0.0 {
            out.push(Sector {
                inner: radius,
                outer: radius + width,
                start: angle,
                end: angle + share,
                color: child.color(),
            });
            ring(child, angle, share, radius + width, width, levels - 1, out);
        }
        angle += share;
    }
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
    fn small_entries_are_grouped_and_tiny_boxes_dropped() {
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
        assert_eq!(treemap(&tree, area, &plain).len(), 3);
        let grouped = TreemapOptions {
            group_fraction: 0.05,
            ..plain
        };
        assert_eq!(treemap(&tree, area, &grouped).len(), 2);
        let coarse = TreemapOptions {
            min_item_px: 150.0,
            ..plain
        };
        assert_eq!(treemap(&tree, area, &coarse).len(), 1);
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
