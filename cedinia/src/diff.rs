//! The difference picture of the compare view: how far apart the colors of two pictures are, pixel by pixel.

use czkawka_core::re_exported::{ColorType, Image, ResizeFilter};
use zelazo::assets::Rgba8Image;

use crate::{
    Source,
    thumbs::{self, Preview},
};

const CHANNELS: usize = 4;
const COLOR_CHANNELS: usize = 3;
const MAX_CHANNEL: f32 = 255.0;

/// The pictures a diff was made from, in either order, and the result.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Diff {
    pub paths: (String, String),
    pub picture: Preview,
}

impl Diff {
    pub fn is_of(&self, left: &str, right: &str) -> bool {
        let (a, b) = (self.paths.0.as_str(), self.paths.1.as_str());
        (a == left && b == right) || (a == right && b == left)
    }
}

/// The right picture drawn at the size of the left one with Lanczos3.
fn fit_to(image: &Rgba8Image, width: u32, height: u32) -> Vec<u8> {
    if (image.width, image.height) == (width, height) {
        return image.data.clone();
    }
    Image::from_u8(image.width, image.height, ColorType::Rgba, image.data.clone())
        .and_then(|source| source.resize(width, height, ResizeFilter::Lanczos3))
        .map_or_else(|_| nearest(image, width, height), Image::into_rgba8)
}

/// Each pixel from the nearest source pixel, for a picture the resizer refuses.
fn nearest(image: &Rgba8Image, width: u32, height: u32) -> Vec<u8> {
    let mut data = Vec::with_capacity(width as usize * height as usize * CHANNELS);
    for y in 0..height as usize {
        let source_y = y * image.height as usize / height.max(1) as usize;
        for x in 0..width as usize {
            let source_x = x * image.width as usize / width.max(1) as usize;
            let start = (source_y * image.width as usize + source_x) * CHANNELS;
            data.extend_from_slice(image.data.get(start..start + CHANNELS).unwrap_or(&[0; CHANNELS]));
        }
    }
    data
}

/// Gray levels: the root of the mean squared difference of the color channels, 255 for black against white.
pub fn diff_pixels(left: &Rgba8Image, right: &Rgba8Image) -> Rgba8Image {
    let other = fit_to(right, left.width, left.height);
    let mut data = Vec::with_capacity(left.data.len());
    for (a, b) in left
        .data
        .as_chunks::<CHANNELS>()
        .0
        .iter()
        .zip(other.as_chunks::<CHANNELS>().0)
    {
        let squares: f32 = a
            .iter()
            .zip(b)
            .take(COLOR_CHANNELS)
            .map(|(a, b)| (f32::from(*a) - f32::from(*b)).powi(2))
            .sum();
        let level = (squares / COLOR_CHANNELS as f32).sqrt().clamp(0.0, MAX_CHANNEL) as u8;
        data.extend_from_slice(&[level, level, level, u8::MAX]);
    }
    Rgba8Image {
        width: left.width,
        height: left.height,
        data,
    }
}

/// Makes the difference of two pictures and registers it for drawing; `None` when one cannot be loaded.
pub fn make(source: Source, left: &str, right: &str) -> Option<Diff> {
    let a = thumbs::preview_image(source, left)?;
    let b = thumbs::preview_image(source, right)?;
    let picture = thumbs::register(&format!("diff:{left}:{right}"), diff_pixels(&a, &b));
    Some(Diff {
        paths: (left.to_owned(), right.to_owned()),
        picture,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flat(width: u32, height: u32, value: u8) -> Rgba8Image {
        Rgba8Image {
            width,
            height,
            data: [value, value, value, u8::MAX].repeat((width * height) as usize),
        }
    }

    #[test]
    fn a_smaller_picture_is_scaled_up_before_the_comparison() {
        let diff = diff_pixels(&flat(8, 8, 40), &flat(4, 4, 40));
        assert_eq!((diff.width, diff.height), (8, 8));
        assert!(diff.data.chunks(4).all(|p| p[0] == 0));
    }

    #[test]
    fn equal_pictures_are_black_and_opposite_ones_white() {
        assert!(
            diff_pixels(&flat(2, 2, 40), &flat(2, 2, 40))
                .data
                .chunks(4)
                .all(|p| p[0] == 0)
        );
        assert!(
            diff_pixels(&flat(2, 2, 0), &flat(2, 2, 255))
                .data
                .chunks(4)
                .all(|p| p[0] == 255)
        );
    }

    #[test]
    fn a_picture_of_another_size_is_stretched_to_the_first() {
        let diff = diff_pixels(&flat(4, 4, 10), &flat(2, 2, 10));
        assert_eq!((diff.width, diff.height, diff.data.len()), (4, 4, 64));
        assert!(diff.data.chunks(4).all(|p| p[0] == 0));
    }
}
