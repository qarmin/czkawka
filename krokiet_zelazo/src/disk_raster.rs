//! The boxes of the treemap as one picture, painted as Krokiet paints its chart: a disk has tens of thousands of boxes,
//! and an element for each made every pointer step of the hover card rebuild and lay out all of them. Only the names
//! of the folders stay elements; the pointer finds its box with [`tile_at`].

use zelazo::{assets::Rgba8Image, theme::Color};

use crate::disk_tree::{Area, Category, Tile, TileKind};

const DIRECTORY_FILL_BASE: f32 = 0.10;
const DIRECTORY_FILL_STEP: f32 = 0.03;
const DIRECTORY_FILL_MAX: f32 = 0.5;
const NESTED_BRIGHTNESS: f32 = 0.4;
const BAND_SHADE: f32 = 0.78;
const BAND_SHADE_STEP: f32 = 0.04;
const HATCH_SPACING: usize = 9;
const HATCH_THICKNESS: usize = 2;
const HATCH_BRIGHTNESS: f32 = 0.7;
const FOLDER_COLOR: Color = Color::rgb(105, 115, 135);

/// Where a box answers the pointer: files and blocks over their area, an opened folder over its header bar.
fn hit_area(tile: &Tile) -> Option<Area> {
    match (&tile.kind, &tile.header) {
        (TileKind::Opened, None) => None,
        _ => Some(overlap_neighbour_borders(
            tile.area,
            !matches!(tile.kind, TileKind::Opened),
        )),
    }
}

/// A box that is drawn with a line along its right and bottom edge reaches one pixel into the neighbour above and to
/// the left, so the lines of two neighbours are one.
pub fn overlap_neighbour_borders(mut area: Area, leaf: bool) -> Area {
    if leaf {
        if area.x > 0.5 {
            area.x -= 1.0;
            area.width += 1.0;
        }
        if area.y > 0.5 {
            area.y -= 1.0;
            area.height += 1.0;
        }
    }
    area
}

fn contains(area: Area, point: (f32, f32)) -> bool {
    point.0 >= area.x && point.0 < area.x + area.width && point.1 >= area.y && point.1 < area.y + area.height
}

/// The deepest box under `point`: what lies over it, or else the folder around the gap (parents come first).
pub fn tile_at(tiles: &[Tile], point: (f32, f32)) -> Option<&Tile> {
    tiles
        .iter()
        .rev()
        .find(|tile| hit_area(tile).is_some_and(|area| contains(area, point)))
        .or_else(|| {
            tiles
                .iter()
                .rev()
                .find(|tile| tile.kind == TileKind::Opened && contains(tile.span, point))
        })
}

/// The area a selection frame goes round.
pub fn frame_area(tile: &Tile) -> Area {
    hit_area(tile).unwrap_or(tile.span)
}

/// The colours the picture is painted with.
#[derive(Clone, Copy, Debug)]
pub struct Palette {
    pub background: Color,
    /// The line along the right and bottom edge of every box.
    pub line: Color,
    /// Folder frames darker than the line, as the "nested borders" option.
    pub nested_borders: bool,
}

type Rect = (usize, usize, usize, usize);

struct Canvas {
    width: usize,
    height: usize,
    data: Vec<u8>,
}

fn rgb(color: Color) -> [u8; 3] {
    [color.r, color.g, color.b]
}

fn scale(color: [u8; 3], factor: f32) -> [u8; 3] {
    color.map(|channel| (f32::from(channel) * factor) as u8)
}

fn blend(base: [u8; 3], over: [u8; 3], amount: f32) -> [u8; 3] {
    let mix = |from: u8, to: u8| (f32::from(from) * (1.0 - amount) + f32::from(to) * amount) as u8;
    [mix(base[0], over[0]), mix(base[1], over[1]), mix(base[2], over[2])]
}

impl Canvas {
    fn fill(&mut self, (left, top, right, bottom): Rect, color: [u8; 3]) {
        let right = right.min(self.width);
        if right <= left || bottom <= top {
            return;
        }
        for y in top..bottom.min(self.height) {
            let start = (y * self.width + left) * 4;
            let end = (y * self.width + right) * 4;
            if let Some(row) = self.data.get_mut(start..end) {
                for pixel in row.as_chunks_mut::<4>().0 {
                    pixel.copy_from_slice(&[color[0], color[1], color[2], 255]);
                }
            }
        }
    }

    /// The fill with a line along the right and bottom edge; every pixel is written once.
    fn framed(&mut self, (left, top, right, bottom): Rect, color: [u8; 3], line: [u8; 3]) {
        self.fill((left, top, right.saturating_sub(1), bottom.saturating_sub(1)), color);
        self.fill((right.saturating_sub(1).max(left), top, right, bottom), line);
        self.fill(
            (
                left,
                bottom.saturating_sub(1).max(top),
                right.saturating_sub(1).max(left),
                bottom,
            ),
            line,
        );
    }

    fn hatch(&mut self, (left, top, right, bottom): Rect) {
        for y in top..bottom.min(self.height) {
            for x in left..right.min(self.width) {
                if (x - left + y - top) % HATCH_SPACING < HATCH_THICKNESS
                    && let Some(pixel) = self
                        .data
                        .get_mut((y * self.width + x) * 4..(y * self.width + x) * 4 + 3)
                {
                    for channel in pixel {
                        *channel = (f32::from(*channel) * HATCH_BRIGHTNESS) as u8;
                    }
                }
            }
        }
    }
}

fn pixels(area: Area) -> Rect {
    let edge = |value: f32| value.round().max(0.0) as usize;
    (
        edge(area.x),
        edge(area.y),
        edge(area.x + area.width),
        edge(area.y + area.height),
    )
}

fn header_grey(depth: usize) -> [u8; 3] {
    let level = (52 + 9 * depth).min(140) as u8;
    [level; 3]
}

fn paint_tile(canvas: &mut Canvas, tile: &Tile, palette: &Palette) {
    let line = rgb(palette.line);
    let directory_line = if palette.nested_borders {
        scale(line, NESTED_BRIGHTNESS)
    } else {
        line
    };
    match &tile.kind {
        TileKind::File(category) => canvas.framed(pixels(tile.area), rgb(category.color()), line),
        TileKind::Small(_) => canvas.framed(pixels(tile.area), rgb(Category::Other.color()), line),
        TileKind::Opened => {
            let rect = pixels(tile.span);
            let amount = (DIRECTORY_FILL_BASE + tile.depth as f32 * DIRECTORY_FILL_STEP).min(DIRECTORY_FILL_MAX);
            canvas.framed(
                rect,
                blend(rgb(palette.background), rgb(FOLDER_COLOR), amount),
                directory_line,
            );
            if tile.header.is_some() {
                let (left, top, right, bottom) = rect;
                let bar = pixels(tile.area).3.min(bottom.saturating_sub(1));
                canvas.fill((left, top, right.saturating_sub(1), bar), header_grey(tile.depth));
            }
        }
        TileKind::Block(sizes) => {
            let rect = pixels(tile.area);
            let (left, top, right, bottom) = rect;
            let mut bands: Vec<(Category, u64)> = sizes.iter().copied().filter(|(_, size)| *size > 0).collect();
            bands.sort_by_key(|(_, size)| std::cmp::Reverse(*size));
            let total: f64 = bands.iter().map(|(_, size)| *size as f64).sum();
            let shade = (BAND_SHADE + tile.depth as f32 * BAND_SHADE_STEP).min(1.0);
            let mut start = left as f64;
            for (category, size) in &bands {
                let end = (start + (right - left) as f64 * *size as f64 / total).min(right as f64);
                canvas.fill(
                    (start.round() as usize, top, end.round() as usize, bottom),
                    scale(rgb(category.color()), shade),
                );
                start = end;
            }
            canvas.hatch(rect);
            canvas.fill((right.saturating_sub(1), top, right, bottom), line);
            canvas.fill((left, bottom.saturating_sub(1), right, bottom), line);
        }
    }
}

/// The sides of every opened folder, over what is inside, in the grey of its level.
fn paint_frames(canvas: &mut Canvas, tiles: &[Tile], palette: &Palette) {
    for tile in tiles.iter().filter(|tile| tile.kind == TileKind::Opened) {
        let (left, top, right, bottom) = pixels(tile.span);
        let grey = header_grey(tile.depth);
        let color = if palette.nested_borders {
            scale(grey, NESTED_BRIGHTNESS)
        } else {
            grey
        };
        canvas.fill((left, top, left + 1, bottom), color);
        canvas.fill((right.saturating_sub(1).max(left), top, right, bottom), color);
        canvas.fill((left, bottom.saturating_sub(1).max(top), right, bottom), color);
        if tile.header.is_none() {
            canvas.fill((left, top, right, top + 1), color);
        }
    }
}

/// The picture of `tiles` over a `size` area.
pub fn paint(tiles: &[Tile], size: (f32, f32), palette: &Palette) -> Rgba8Image {
    let (width, height) = (size.0.round().max(1.0) as usize, size.1.round().max(1.0) as usize);
    let mut canvas = Canvas {
        width,
        height,
        data: vec![0; width * height * 4],
    };
    canvas.fill((0, 0, width, height), rgb(palette.background));
    for tile in tiles {
        paint_tile(&mut canvas, tile, palette);
    }
    paint_frames(&mut canvas, tiles, palette);
    Rgba8Image {
        width: width as u32,
        height: height as u32,
        data: canvas.data,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PALETTE: Palette = Palette {
        background: Color::rgb(30, 30, 30),
        line: Color::rgb(1, 2, 3),
        nested_borders: false,
    };

    fn tile(x: f32, y: f32, size: f32, kind: TileKind, header: bool) -> Tile {
        let area = Area {
            x,
            y,
            width: size,
            height: size,
        };
        Tile {
            area: if header { Area { height: 18.0, ..area } } else { area },
            span: area,
            depth: 0,
            header: header.then(|| "folder".to_owned()),
            color: Color::rgb(0, 0, 0),
            size: 1,
            kind,
            path: crate::tile_path::TilePath::default(),
        }
    }

    fn file(x: f32, y: f32, size: f32) -> Tile {
        tile(x, y, size, TileKind::File(Category::Audio), false)
    }

    #[test]
    fn the_pointer_finds_the_box_over_it_or_the_folder_around_a_gap() {
        let tiles = vec![tile(0.0, 0.0, 100.0, TileKind::Opened, true), file(10.0, 30.0, 20.0)];
        assert_eq!(
            tile_at(&tiles, (15.0, 40.0)).map(|found| &found.kind),
            Some(&TileKind::File(Category::Audio))
        );
        assert_eq!(
            tile_at(&tiles, (50.0, 5.0)).map(|found| &found.kind),
            Some(&TileKind::Opened)
        );
        assert_eq!(
            tile_at(&tiles, (50.0, 60.0)).map(|found| &found.kind),
            Some(&TileKind::Opened),
            "the gap is the folder's"
        );
        assert!(tile_at(&tiles, (150.0, 5.0)).is_none());
    }

    #[test]
    fn a_small_file_keeps_its_fill_with_a_line_on_two_sides_only() {
        let image = paint(&[file(0.0, 0.0, 6.0)], (10.0, 10.0), &PALETTE);
        let at = |x: usize, y: usize| image.data[(y * 10 + x) * 4..(y * 10 + x) * 4 + 3].to_vec();
        assert_eq!(
            at(0, 0),
            rgb(Category::Audio.color()),
            "no line on the top and left sides"
        );
        assert_eq!(at(5, 3), [1, 2, 3]);
        assert_eq!(at(3, 5), [1, 2, 3]);
        assert_eq!(at(8, 8), [30, 30, 30]);
    }

    #[test]
    fn a_folder_block_shows_the_bands_of_its_categories() {
        let block = TileKind::Block(std::sync::Arc::from(vec![(Category::Audio, 3), (Category::Image, 1)]));
        let image = paint(&[tile(0.0, 0.0, 40.0, block, false)], (40.0, 40.0), &PALETTE);
        let at = |x: usize, y: usize| image.data[(y * 40 + x) * 4..(y * 40 + x) * 4 + 3].to_vec();
        assert_ne!(at(5, 20), at(35, 20), "two bands side by side");
    }
}
