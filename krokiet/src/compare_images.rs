//! The pictures of a real Compare: decoded on worker threads within the size Krokiet uses, kept in the assets the
//! renderer draws from, and the difference of the two shown, computed in the background.

use std::{
    collections::{HashMap, HashSet},
    sync::OnceLock,
};

use czkawka_core::{
    common::image::{ImgResizeOptions, load_image_from_path, resize_image_exact},
    re_exported::{Image, ResizeFilter},
};
use zelazo::assets::{Rgba8Image, SharedAssets};

/// The size a compared picture is decoded to at most, as in Krokiet.
const MAX_WIDTH: u32 = 1200;
const MAX_HEIGHT: u32 = 900;
/// The size of the pictures in the strip of the group, as in Krokiet.
const THUMB_WIDTH: u32 = 200;
const THUMB_HEIGHT: u32 = 150;
const CHANNELS: usize = 4;
const COLOR_CHANNELS: usize = 3;
const MAX_CHANNEL: f32 = 255.0;

static STORE: OnceLock<SharedAssets> = OnceLock::new();

/// The pictures every renderer of the application draws from.
pub fn store() -> &'static SharedAssets {
    STORE.get_or_init(SharedAssets::new)
}

/// A decoded picture in the store: what to draw it by and its size.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Preview {
    pub source: String,
    pub size: (u32, u32),
    /// The small copy the strip of the group draws, when it was made.
    pub thumbnail: Option<String>,
}

/// The pictures of the group on screen, how many of them are still being decoded and the difference of the pair.
#[derive(Debug, Default)]
pub struct CompareImages {
    loaded: HashMap<String, Preview>,
    pending: HashSet<String>,
    pub total: usize,
    pub done: usize,
    /// Changes when the group changes or Compare closes, so that late results of the old group are dropped.
    pub generation: u64,
    diff: Option<Diff>,
}

#[derive(Debug)]
struct Diff {
    pair: (String, String),
    preview: Option<Preview>,
}

fn asset_name(path: &str) -> String {
    format!("compare:{path}")
}

fn thumbnail_name(path: &str) -> String {
    format!("compare-thumb:{path}")
}

fn diff_name(left: &str, right: &str) -> String {
    format!("compare-diff:{left}|{right}")
}

fn register(path: &str, (image, thumbnail): (Rgba8Image, Option<Rgba8Image>)) -> Preview {
    let size = (image.width, image.height);
    Preview {
        source: store().replace(&asset_name(path), image),
        size,
        thumbnail: thumbnail.map(|small| store().replace(&thumbnail_name(path), small)),
    }
}

fn to_rgba(image: Image) -> Rgba8Image {
    Rgba8Image {
        width: image.width(),
        height: image.height(),
        data: image.into_rgba8(),
    }
}

/// The picture scaled to fit the strip box, never enlarged.
fn make_thumbnail(image: &Image) -> Option<Rgba8Image> {
    let (width, height) = (image.width(), image.height());
    if width == 0 || height == 0 || (width <= THUMB_WIDTH && height <= THUMB_HEIGHT) {
        return None;
    }
    let scale = (f64::from(THUMB_WIDTH) / f64::from(width)).min(f64::from(THUMB_HEIGHT) / f64::from(height));
    let fitted = |side: u32| ((f64::from(side) * scale).round() as u32).max(1);
    Some(to_rgba(resize_image_exact(
        image,
        fitted(width),
        fitted(height),
        ResizeFilter::Lanczos3,
    )))
}

fn decode(path: &str) -> Option<(Rgba8Image, Option<Rgba8Image>)> {
    let loaded = load_image_from_path(
        path,
        Some(ImgResizeOptions {
            max_width: MAX_WIDTH,
            max_height: MAX_HEIGHT,
        }),
    )
    .ok()?;
    let thumbnail = make_thumbnail(&loaded.image);
    Some((to_rgba(loaded.image), thumbnail))
}

/// Decodes `path` into the store.
pub fn load(path: &str) -> Option<Preview> {
    decode(path).map(|images| register(path, images))
}

/// Gray level of one pixel: colours are compared as shown over black, so the hidden colour of fully transparent pixels
/// does not count, and alpha differences count on their own (as in Krokiet).
fn pixel_difference(left: [u8; CHANNELS], right: [u8; CHANNELS]) -> u8 {
    let [left_red, left_green, left_blue, left_alpha] = left.map(f32::from);
    let [right_red, right_green, right_blue, right_alpha] = right.map(f32::from);
    let squared = |left_color: f32, right_color: f32| {
        (left_color * left_alpha / MAX_CHANNEL - right_color * right_alpha / MAX_CHANNEL).powi(2)
    };
    let sum = squared(left_red, right_red) + squared(left_green, right_green) + squared(left_blue, right_blue);
    let color = (sum / (COLOR_CHANNELS as f32 * MAX_CHANNEL * MAX_CHANNEL)).sqrt() * MAX_CHANNEL;
    let alpha = (left_alpha - right_alpha).abs();
    color.max(alpha).clamp(0.0, MAX_CHANNEL) as u8
}

/// Gray levels: the root of the mean squared difference of the color channels, 255 for black against white.
fn diff_pixels(left: &Rgba8Image, right: &Rgba8Image) -> Rgba8Image {
    let mut data = Vec::with_capacity(left.data.len());
    for (a, b) in left
        .data
        .as_chunks::<CHANNELS>()
        .0
        .iter()
        .zip(right.data.as_chunks::<CHANNELS>().0)
    {
        let level = pixel_difference(*a, *b);
        data.extend_from_slice(&[level, level, level, u8::MAX]);
    }
    Rgba8Image {
        width: left.width,
        height: left.height,
        data,
    }
}

/// The difference of two files at the size of the first, the second one resized with Lanczos when it differs.
pub fn make_diff(left: &str, right: &str) -> Option<Preview> {
    let options = Some(ImgResizeOptions {
        max_width: MAX_WIDTH,
        max_height: MAX_HEIGHT,
    });
    let first = load_image_from_path(left, options).ok()?.image;
    let second = load_image_from_path(right, options).ok()?.image;
    let (width, height) = (first.width(), first.height());
    let second = if (second.width(), second.height()) == (width, height) {
        second
    } else {
        resize_image_exact(&second, width, height, ResizeFilter::Lanczos3)
    };
    let left_pixels = Rgba8Image {
        width,
        height,
        data: first.into_rgba8(),
    };
    let right_pixels = Rgba8Image {
        width,
        height,
        data: second.into_rgba8(),
    };
    let image = diff_pixels(&left_pixels, &right_pixels);
    let size = (image.width, image.height);
    Some(Preview {
        source: store().replace(&diff_name(left, right), image),
        size,
        thumbnail: None,
    })
}

/// Takes the picture of `path` out of the store.
pub fn forget(path: &str) {
    store().remove(&asset_name(path));
    store().remove(&thumbnail_name(path));
}

impl CompareImages {
    pub fn preview(&self, path: &str) -> Option<&Preview> {
        self.loaded.get(path)
    }

    pub fn loading(&self) -> bool {
        self.done < self.total
    }

    /// Whether the picture of `path` is in the store or on its way there.
    pub fn wants(&self, path: &str) -> bool {
        self.loaded.contains_key(path) || self.pending.contains(path)
    }

    /// Starts a request for `wanted`: pictures that are not needed any more leave the store; returns the paths to
    /// decode, the ones neither loaded nor on their way.
    pub fn request(&mut self, wanted: &[String]) -> Vec<String> {
        let gone: Vec<String> = self
            .loaded
            .keys()
            .filter(|path| !wanted.contains(path))
            .cloned()
            .collect();
        for path in &gone {
            self.loaded.remove(path);
            forget(path);
        }
        if self.pending.iter().any(|path| !wanted.contains(path)) {
            self.generation += 1;
            self.pending.clear();
        }
        if self.pending.is_empty() {
            (self.total, self.done) = (0, 0);
        }
        let missing: Vec<String> = wanted.iter().filter(|path| !self.wants(path)).cloned().collect();
        self.total += missing.len();
        self.pending.extend(missing.iter().cloned());
        missing
    }

    /// A result of the current generation.
    pub fn loaded(&mut self, path: String, preview: Option<Preview>) {
        self.done += 1;
        self.pending.remove(&path);
        if let Some(preview) = preview {
            self.loaded.insert(path, preview);
        }
    }

    /// Drops everything: Compare closed or cancelled.
    pub fn clear(&mut self) {
        self.generation += 1;
        for path in self.loaded.keys() {
            forget(path);
        }
        if let Some(Diff { pair, .. }) = self.diff.take() {
            store().remove(&diff_name(&pair.0, &pair.1));
        }
        self.loaded.clear();
        self.pending.clear();
        (self.total, self.done) = (0, 0);
    }

    /// The difference of the pair, when it is made.
    pub fn diff_of(&self, left: &str, right: &str) -> Option<&Preview> {
        let diff = self.diff.as_ref()?;
        let same = (diff.pair.0 == left && diff.pair.1 == right) || (diff.pair.0 == right && diff.pair.1 == left);
        same.then_some(diff.preview.as_ref()).flatten()
    }

    /// Whether the difference of the pair is made or being made.
    pub fn diff_started(&self, left: &str, right: &str) -> bool {
        self.diff.as_ref().is_some_and(|diff| {
            (diff.pair.0 == left && diff.pair.1 == right) || (diff.pair.0 == right && diff.pair.1 == left)
        })
    }

    pub fn start_diff(&mut self, left: &str, right: &str) {
        if let Some(Diff { pair, .. }) = self.diff.take() {
            store().remove(&diff_name(&pair.0, &pair.1));
        }
        self.diff = Some(Diff {
            pair: (left.to_owned(), right.to_owned()),
            preview: None,
        });
    }

    pub fn finish_diff(&mut self, left: &str, right: &str, preview: Option<Preview>) {
        if let Some(diff) = self.diff.as_mut()
            && diff.pair.0 == left
            && diff.pair.1 == right
        {
            diff.preview = preview;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flat(value: u8) -> Rgba8Image {
        Rgba8Image {
            width: 2,
            height: 1,
            data: vec![value, value, value, 255, value, value, value, 255],
        }
    }

    #[test]
    fn a_change_of_alpha_alone_shows_in_the_difference() {
        assert_eq!(pixel_difference([10, 20, 30, 255], [10, 20, 30, 255]), 0);
        assert_eq!(pixel_difference([10, 20, 30, 255], [10, 20, 30, 0]), 255);
        assert_eq!(
            pixel_difference([200, 0, 0, 0], [0, 200, 0, 0]),
            0,
            "hidden colour does not count"
        );
    }

    #[test]
    fn the_difference_is_black_for_equal_and_white_for_black_against_white() {
        assert_eq!(diff_pixels(&flat(7), &flat(7)).data[..4], [0, 0, 0, 255]);
        assert_eq!(diff_pixels(&flat(0), &flat(255)).data[..4], [255, 255, 255, 255]);
    }

    #[test]
    fn the_strip_copy_fits_the_box_and_small_pictures_have_none() {
        let picture = |width: u32, height: u32| {
            Image::from_u8(
                width,
                height,
                czkawka_core::re_exported::ColorType::Rgba,
                vec![128; (width * height * 4) as usize],
            )
            .unwrap()
        };
        let thumbnail = make_thumbnail(&picture(800, 400)).unwrap();
        assert_eq!((thumbnail.width, thumbnail.height), (200, 100));
        let thumbnail = make_thumbnail(&picture(300, 600)).unwrap();
        assert_eq!((thumbnail.width, thumbnail.height), (75, 150));
        assert!(make_thumbnail(&picture(30, 25)).is_none());
    }

    #[test]
    fn a_new_request_keeps_the_pictures_it_still_needs_and_counts_the_rest() {
        let mut images = CompareImages::default();
        let missing = images.request(&["a".to_owned(), "b".to_owned()]);
        assert_eq!(missing.len(), 2);
        assert!(images.loading());
        images.loaded(
            "a".to_owned(),
            Some(Preview {
                source: "x".to_owned(),
                size: (1, 1),
                thumbnail: None,
            }),
        );
        images.loaded("b".to_owned(), None);
        assert!(!images.loading());
        let missing = images.request(&["a".to_owned(), "c".to_owned()]);
        assert_eq!(missing, vec!["c".to_owned()]);
        assert!(images.preview("b").is_none() && images.preview("a").is_some());
    }
}
