//! Thumbnails of the image rows: made on worker threads, kept in the assets the renderer draws from.

use std::sync::OnceLock;

use czkawka_core::common::image::{ImgResizeOptions, check_if_can_display_image, load_image_from_path};
use zelazo::assets::{Rgba8Image, SharedAssets};

use crate::{Source, data::Row, thumb_cache};

/// The side of the square a thumbnail is cropped to, in pixels of the picture.
pub const SIDE: u32 = thumb_cache::SIDE;
/// How many thumbnails a scan that finishes at once (a picture or a test) makes.
pub const INITIAL: usize = 150;
/// How many thumbnails of one tool stay in memory; the ones in view are never dropped.
pub const CACHE_LIMIT: usize = 400;
/// How many thumbnails are made at once.
pub const WORKERS: usize = 4;
/// The size a compared picture is decoded to at most.
pub const PREVIEW_WIDTH: u32 = 1200;
pub const PREVIEW_HEIGHT: u32 = 900;
const CHANNELS: usize = 4;

static STORE: OnceLock<SharedAssets> = OnceLock::new();

/// The pictures every renderer of the application draws from.
pub fn store() -> &'static SharedAssets {
    STORE.get_or_init(SharedAssets::new)
}

/// The paths of the image rows among `indices`, the ones that get a thumbnail.
pub fn wanted(rows: &[Row], indices: impl IntoIterator<Item = usize>) -> Vec<String> {
    indices
        .into_iter()
        .filter_map(|index| rows.get(index))
        .filter(|row| !row.header && check_if_can_display_image(&row.path))
        .map(|row| row.path.clone())
        .collect()
}

fn asset_name(path: &str, cover: bool) -> String {
    let mode = if cover { "cover" } else { "whole" };
    format!("thumb-{mode}:{path}")
}

/// Drops the picture of a thumbnail from the store.
pub fn forget(path: &str, cover: bool) {
    store().remove(&asset_name(path, cover));
}

/// Makes the thumbnail of `path` and returns the source to draw it by.
pub fn make(source: Source, path: &str, cover: bool) -> Option<String> {
    let image = match source {
        Source::Real => load(path, cover)?,
        Source::Mock => synthetic(path),
    };
    Some(store().replace(&asset_name(path, cover), image))
}

/// A picture as it is shown in the sheet of a row, with its size.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Preview {
    pub source: String,
    pub width: u32,
    pub height: u32,
}

/// The decoded picture of `path` within [`PREVIEW_WIDTH`] by [`PREVIEW_HEIGHT`].
pub fn preview_image(source: Source, path: &str) -> Option<Rgba8Image> {
    match source {
        Source::Real => {
            let loaded = load_image_from_path(
                czkawka_core::common::text_to_path(path),
                Some(ImgResizeOptions {
                    max_width: PREVIEW_WIDTH,
                    max_height: PREVIEW_HEIGHT,
                }),
            )
            .ok()?;
            let (width, height) = (loaded.image.width(), loaded.image.height());
            Some(Rgba8Image {
                width,
                height,
                data: loaded.image.into_rgba8(),
            })
        }
        Source::Mock => Some(synthetic_wide(path)),
    }
}

/// Puts `image` into the store under `name` and describes how to draw it.
pub fn register(name: &str, image: Rgba8Image) -> Preview {
    let (width, height) = (image.width, image.height);
    Preview {
        source: store().replace(name, image),
        width,
        height,
    }
}

/// Makes the preview of `path`, as big as [`PREVIEW_WIDTH`] by [`PREVIEW_HEIGHT`] allows and with the shape of the picture.
pub fn make_preview(source: Source, path: &str) -> Option<Preview> {
    preview_image(source, path).map(|image| register(&format!("preview:{path}"), image))
}

/// Whether `path` names a picture that can be shown.
pub fn is_image(path: &str) -> bool {
    check_if_can_display_image(path)
}

fn synthetic_wide(path: &str) -> Rgba8Image {
    let square = synthetic(path);
    let (width, height) = (square.width * 2, square.height);
    let data = (0..height as usize)
        .flat_map(|row| {
            let line = square
                .data
                .get(row * SIDE as usize * CHANNELS..(row + 1) * SIDE as usize * CHANNELS);
            line.into_iter()
                .flatten()
                .chain(line.into_iter().flatten())
                .copied()
                .collect::<Vec<u8>>()
        })
        .collect();
    Rgba8Image { width, height, data }
}

fn load(path: &str, cover: bool) -> Option<Rgba8Image> {
    let (rgba, width, height) = thumb_cache::load(path)?;
    Some(if cover {
        center_square(&rgba, width, height)
    } else {
        padded_square(&rgba, width, height)
    })
}

/// The whole picture in the middle of a transparent square, so that nothing is cut off.
fn padded_square(rgba: &[u8], width: u32, height: u32) -> Rgba8Image {
    let side = width.max(height);
    let (left, top) = ((side - width) / 2, (side - height) / 2);
    let mut data = vec![0; side as usize * side as usize * CHANNELS];
    let line = width as usize * CHANNELS;
    for row in 0..height as usize {
        let to = ((row + top as usize) * side as usize + left as usize) * CHANNELS;
        if let (Some(from), Some(target)) = (rgba.get(row * line..(row + 1) * line), data.get_mut(to..to + line)) {
            target.copy_from_slice(from);
        }
    }
    Rgba8Image {
        width: side,
        height: side,
        data,
    }
}

/// The middle square of a picture, so that a thumbnail fills its box without being stretched.
fn center_square(rgba: &[u8], width: u32, height: u32) -> Rgba8Image {
    let side = width.min(height);
    let (left, top) = ((width - side) / 2, (height - side) / 2);
    let mut data = Vec::with_capacity(side as usize * side as usize * CHANNELS);
    for row in top..top + side {
        let start = (row as usize * width as usize + left as usize) * CHANNELS;
        if let Some(line) = rgba.get(start..start + side as usize * CHANNELS) {
            data.extend_from_slice(line);
        }
    }
    Rgba8Image {
        width: side,
        height: side,
        data,
    }
}

/// A gradient whose colors follow the path: stands in for a photo in the mock.
fn synthetic(path: &str) -> Rgba8Image {
    let seed = path
        .bytes()
        .fold(0u32, |hash, byte| hash.wrapping_mul(31).wrapping_add(u32::from(byte)));
    let [red, green, blue, _] = seed.to_le_bytes();
    let mut data = Vec::with_capacity((SIDE * SIDE) as usize * CHANNELS);
    for y in 0..SIDE {
        for x in 0..SIDE {
            let shade = |base: u8| u8::try_from((u32::from(base) + x + y) % 256).unwrap_or(u8::MAX);
            data.extend_from_slice(&[shade(red), shade(green), shade(blue), u8::MAX]);
        }
    }
    Rgba8Image {
        width: SIDE,
        height: SIDE,
        data,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_padded_square_of_a_wide_picture_keeps_every_pixel() {
        let wide = [9u8; 4 * 2 * CHANNELS];
        let square = padded_square(&wide, 4, 2);
        assert_eq!((square.width, square.height), (4, 4));
        let opaque = square.data.chunks(CHANNELS).filter(|pixel| pixel[0] == 9).count();
        assert_eq!(opaque, 8);
        assert_eq!(&square.data[..CHANNELS], &[0; CHANNELS]);
    }

    #[test]
    fn the_center_square_of_a_wide_picture_drops_the_sides() {
        let wide: Vec<u8> = (0..4u8).flat_map(|column| [column, 0, 0, 255]).collect();
        let square = center_square(&wide, 4, 1);
        assert_eq!((square.width, square.height), (1, 1));
        assert_eq!(square.data[0], 1);
        let two_rows: Vec<u8> = (0..8u8).flat_map(|value| [value, 0, 0, 255]).collect();
        let square = center_square(&two_rows, 4, 2);
        assert_eq!(square.width, 2);
        assert_eq!(square.data[0], 1);
        assert!(square.is_consistent());
    }

    #[test]
    fn a_real_picture_gets_a_square_thumbnail() {
        let png = czkawka_core::common::image::encode_rgba_as_png([200, 10, 10, 255].repeat(40 * 20), 40, 20).unwrap();
        let path = std::env::temp_dir().join(format!("cedinia_thumb_{}.png", std::process::id()));
        std::fs::write(&path, png).unwrap();
        let source = make(Source::Real, path.to_str().unwrap(), true);
        std::fs::remove_file(&path).unwrap();
        let source = source.expect("a thumbnail");
        assert_eq!(store().size(&source.replace('#', "")).map(|size| size.0), Some(20));
    }

    #[test]
    fn only_image_rows_are_wanted() {
        let rows = vec![
            Row::header("group"),
            Row::file("/a/photo.jpg".to_owned(), "photo.jpg".to_owned(), String::new()),
            Row::file("/a/notes.txt".to_owned(), "notes.txt".to_owned(), String::new()),
        ];
        assert_eq!(wanted(&rows, 0..rows.len()), ["/a/photo.jpg"]);
        assert!(wanted(&rows, 2..3).is_empty());
    }
}
