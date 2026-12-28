//! The frame Krokiet draws over the thumbnail of a Video Optimizer crop: the part of the picture that is kept, in
//! the colors of its `get_pixel_color`, once for every tile of a thumbnail grid.

const MIN_THICKNESS: u32 = 2;
const THICKNESS_DIVISOR: u32 = 100;
const PALETTE: [[u8; 4]; 9] = [
    [127, 0, 0, 255],
    [0, 127, 0, 255],
    [0, 0, 127, 255],
    [255, 255, 0, 255],
    [0, 255, 255, 255],
    [255, 0, 255, 255],
    [255, 255, 255, 255],
    [128, 0, 128, 255],
    [0, 0, 0, 255],
];

/// The kept part of the video in the pixels of the video, and how many tiles per side the thumbnail has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CropFrame {
    pub rectangle: (u32, u32, u32, u32),
    pub video_width: u32,
    pub tiles: u32,
}

/// Draws the frame into every tile of `rgba` (`width` pixels per row, four bytes each).
pub fn draw(rgba: &mut [u8], width: u32, frame: CropFrame) {
    let tiles = frame.tiles.max(1);
    if frame.video_width == 0 || width < tiles {
        return;
    }
    let tile_width = width / tiles;
    let tile_height = (rgba.len() / 4) as u32 / width / tiles;
    if tile_width == 0 || tile_height == 0 {
        return;
    }
    let scale = frame.video_width as f32 / tile_width as f32;
    let scaled = |value: u32, limit: u32| ((value as f32 / scale).round() as u32).min(limit - 1);
    let (left, top, right, bottom) = frame.rectangle;
    let (left, right) = (scaled(left, tile_width), scaled(right, tile_width));
    let (top, bottom) = (scaled(top, tile_height), scaled(bottom, tile_height));
    if left > right || top > bottom {
        return;
    }
    let thickness = (tile_width.max(tile_height) / THICKNESS_DIVISOR * tiles).max(MIN_THICKNESS);
    let mut paint = |x: u32, y: u32| {
        if x >= tile_width || y >= tile_height {
            return;
        }
        let Some(color) = PALETTE.get(((x + y) % PALETTE.len() as u32) as usize) else {
            return;
        };
        for tile_x in 0..tiles {
            for tile_y in 0..tiles {
                let at =
                    ((y + tile_y * tile_height) as usize * width as usize + (x + tile_x * tile_width) as usize) * 4;
                if let Some(pixel) = rgba.get_mut(at..at + 4) {
                    pixel.copy_from_slice(color);
                }
            }
        }
    };
    for step in 0..thickness / 2 {
        for x in left..=right {
            paint(x, top + step);
            paint(x, bottom.saturating_sub(step));
            paint(x, top.saturating_sub(step));
            paint(x, bottom + step);
        }
        for y in top..=bottom {
            paint(left + step, y);
            paint(right.saturating_sub(step), y);
            paint(left.saturating_sub(step), y);
            paint(right + step, y);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pixel(buffer: &[u8], width: u32, x: u32, y: u32) -> [u8; 4] {
        let at = (y * width + x) as usize * 4;
        buffer[at..at + 4].try_into().unwrap()
    }

    #[test]
    fn the_frame_lies_on_the_edge_of_the_kept_part_and_leaves_the_inside_alone() {
        let (width, height) = (100_u32, 80_u32);
        let mut buffer = vec![10_u8; (width * height * 4) as usize];
        draw(
            &mut buffer,
            width,
            CropFrame {
                rectangle: (10, 10, 90, 70),
                video_width: 100,
                tiles: 1,
            },
        );
        assert_ne!(pixel(&buffer, width, 50, 10), [10; 4], "the top edge");
        assert_ne!(pixel(&buffer, width, 10, 40), [10; 4], "the left edge");
        assert_eq!(pixel(&buffer, width, 50, 40), [10; 4], "the inside");
        assert_eq!(pixel(&buffer, width, 2, 2), [10; 4], "the part that is cut");
    }

    #[test]
    fn every_tile_of_a_grid_gets_the_frame() {
        let (width, height) = (100_u32, 100_u32);
        let mut buffer = vec![10_u8; (width * height * 4) as usize];
        draw(
            &mut buffer,
            width,
            CropFrame {
                rectangle: (10, 10, 90, 90),
                video_width: 100,
                tiles: 2,
            },
        );
        assert_ne!(pixel(&buffer, width, 25, 5), [10; 4], "the top left tile");
        assert_ne!(pixel(&buffer, width, 75, 55), [10; 4], "the bottom right tile");
    }

    #[test]
    fn a_frame_outside_the_picture_does_not_panic() {
        let mut buffer = vec![0_u8; 40 * 40 * 4];
        draw(
            &mut buffer,
            40,
            CropFrame {
                rectangle: (0, 0, 5000, 5000),
                video_width: 10,
                tiles: 3,
            },
        );
    }
}
