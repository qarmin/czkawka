use std::{panic, path::Path};

use imagia::{ColorType, Decode, Encode, Format, Image, Limits, ops::Filter};
use log::{error, trace};

use crate::{
    common::{create_crash_message, image_extensions::IMAGE_EXTENSIONS},
    flc,
};

const MAXIMUM_IMAGE_PIXELS: u32 = 2_000_000_000;
pub(crate) const MAXIMUM_IMAGE_FILE_SIZE: u64 = 500 * 1024 * 1024;
const MAXIMUM_DECODED_BYTES: u64 = 8 * 1024 * 1024 * 1024;
const IMAGIA_ISSUES_URL: &str = "https://github.com/qarmin/imagia/issues";

pub struct LoadedImage {
    pub image: Image,
    pub original_width: u32,
    pub original_height: u32,
}

impl std::fmt::Debug for LoadedImage {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LoadedImage")
            .field("original_width", &self.original_width)
            .field("original_height", &self.original_height)
            .field(
                "image",
                &format!(
                    "{:?} image {}x{}",
                    self.image.color(),
                    self.image.width(),
                    self.image.height()
                ),
            )
            .finish()
    }
}

#[derive(Debug, Clone, Copy)]
pub struct ImgResizeOptions {
    pub max_width: u32,
    pub max_height: u32,
}

fn decode_limits() -> Limits {
    Limits {
        max_pixels: u64::from(MAXIMUM_IMAGE_PIXELS),
        max_bytes: MAXIMUM_DECODED_BYTES,
        ..Limits::default()
    }
}

fn format_of(bytes: &[u8], path: &Path) -> Option<Format> {
    Format::detect(bytes).or_else(|| Format::from_extension(path.extension()?.to_str()?))
}

fn check_file_size(path: &str) -> Result<(), String> {
    std::fs::metadata(path).map_or(Ok(()), |meta| check_byte_count(meta.len()))
}

fn check_byte_count(size: u64) -> Result<(), String> {
    if size > MAXIMUM_IMAGE_FILE_SIZE {
        let limit_mb = MAXIMUM_IMAGE_FILE_SIZE / 1024 / 1024;
        return Err(flc!("core_image_file_too_large", size = size, limit = limit_mb));
    }
    Ok(())
}

fn read_image_file(path: &str) -> Result<Vec<u8>, String> {
    check_file_size(path)?;
    imagia::read_file(path, MAXIMUM_IMAGE_FILE_SIZE).map_err(|e| e.to_string())
}

fn decode_bytes(bytes: &[u8], path: &Path, strict: bool) -> Result<Image, String> {
    let mut decode = Decode::new(bytes)
        .limits(decode_limits())
        .threads(1)
        .orient(true)
        .raw_preview(true)
        .strict(strict);
    if let Some(format) = format_of(bytes, path) {
        decode = decode.format(format);
    }
    decode.run().map_err(|e| e.to_string())
}

fn check_image_size(image: &Image, path: &str) -> Result<(), String> {
    if image.width() == 0 || image.height() == 0 {
        return Err(flc!("core_image_zero_dimensions", path = path));
    }
    if u64::from(image.width()) * u64::from(image.height()) > u64::from(MAXIMUM_IMAGE_PIXELS) {
        return Err(flc!(
            "core_image_too_large",
            width = image.width(),
            height = image.height(),
            max = MAXIMUM_IMAGE_PIXELS
        ));
    }
    Ok(())
}

fn load_image(path: &str, opts: Option<ImgResizeOptions>) -> Result<LoadedImage, String> {
    if let Some(opts) = opts {
        check_file_size(path)?;
        let thumbnail = imagia::thumbnail_file(path, opts.max_width, opts.max_height).map_err(|e| e.to_string())?;
        check_image_size(&thumbnail.image, path)?;
        return Ok(LoadedImage {
            image: thumbnail.image,
            original_width: thumbnail.original_width,
            original_height: thumbnail.original_height,
        });
    }

    let bytes = read_image_file(path)?;
    decode_full_image(&bytes, path)
}

fn decode_full_image(bytes: &[u8], path: &str) -> Result<LoadedImage, String> {
    let image = decode_bytes(bytes, Path::new(path), false)?;
    check_image_size(&image, path)?;
    Ok(LoadedImage {
        original_width: image.width(),
        original_height: image.height(),
        image,
    })
}

pub fn load_image_from_path(path: &str, opts: Option<ImgResizeOptions>) -> Result<LoadedImage, String> {
    trace!("decoding file \"{path}\"");

    panic::catch_unwind(|| load_image(path, opts).map_err(|e| flc!("core_image_open_failed", path = path, reason = e)))
        .unwrap_or_else(|_| {
            let message = create_crash_message("imagia", path, IMAGIA_ISSUES_URL);
            error!("{message}");
            Err(message)
        })
}

/// Like [`load_image_from_path`] without resizing, but decodes `bytes` already read by the caller (e.g. disk-order loading).
pub fn load_image_from_bytes(path: &str, bytes: &[u8]) -> Result<LoadedImage, String> {
    trace!("decoding preloaded file \"{path}\"");

    panic::catch_unwind(|| {
        check_byte_count(bytes.len() as u64)
            .and_then(|()| decode_full_image(bytes, path))
            .map_err(|e| flc!("core_image_open_failed", path = path, reason = e))
    })
    .unwrap_or_else(|_| {
        let message = create_crash_message("imagia", path, IMAGIA_ISSUES_URL);
        error!("{message}");
        Err(message)
    })
}

/// Fails on everything the decoders normally tolerate (cut data, bad checksums, trailing garbage).
pub fn check_image_decodes_strictly(path: &str) -> Result<(), String> {
    panic::catch_unwind(|| {
        let bytes = read_image_file(path)?;
        let image = decode_bytes(&bytes, Path::new(path), true)?;
        if image.width() == 0 || image.height() == 0 {
            return Err("Image has zero width or height".to_string());
        }
        Ok(())
    })
    .unwrap_or_else(|_| Err(create_crash_message("imagia", path, IMAGIA_ISSUES_URL)))
}

pub fn encode_rgba_as_png(rgba: Vec<u8>, width: u32, height: u32) -> Result<Vec<u8>, String> {
    Image::from_u8(width, height, ColorType::Rgba, rgba)
        .and_then(|image| image.encode(Encode::Png))
        .map_err(|e| e.to_string())
}

pub fn decode_png_as_rgba(bytes: &[u8]) -> Result<(Vec<u8>, u32, u32), String> {
    let image = Decode::new(bytes)
        .format(Format::Png)
        .limits(decode_limits())
        .threads(1)
        .run()
        .map_err(|e| e.to_string())?;
    let (width, height) = (image.width(), image.height());
    Ok((image.into_rgba8(), width, height))
}

pub fn resize_image_exact(image: &Image, width: u32, height: u32, filter: Filter) -> Image {
    image.resize(width, height, filter).unwrap_or_else(|_| image.clone())
}

pub fn check_if_can_display_image(path: &str) -> bool {
    let Some(extension) = Path::new(path).extension() else {
        return false;
    };
    let extension_str = extension.to_string_lossy().to_lowercase();
    IMAGE_EXTENSIONS.contains(&extension_str.as_str())
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEST_NORMAL_IMAGE: &str = "test_resources/images/normal.jpg";
    const TEST_ROTATED_IMAGE: &str = "test_resources/images/rotated.jpg";

    #[test]
    fn test_load_image_from_bytes_matches_path_loading() {
        let bytes = std::fs::read(TEST_ROTATED_IMAGE).unwrap();
        let from_bytes = load_image_from_bytes(TEST_ROTATED_IMAGE, &bytes).unwrap();
        let from_path = load_image_from_path(TEST_ROTATED_IMAGE, None).unwrap();
        assert_eq!(
            (from_bytes.image.width(), from_bytes.image.height()),
            (from_path.image.width(), from_path.image.height())
        );
        assert_eq!(from_bytes.image.to_png().unwrap(), from_path.image.to_png().unwrap());
    }

    #[test]
    fn test_load_image_from_bytes_rejects_corrupt_and_oversized_input() {
        let corrupt = load_image_from_bytes("corrupt.jpg", b"not an image").unwrap_err();
        assert!(corrupt.contains("corrupt.jpg"));
        assert!(check_byte_count(MAXIMUM_IMAGE_FILE_SIZE + 1).is_err());
        check_byte_count(MAXIMUM_IMAGE_FILE_SIZE).unwrap();
    }

    #[test]
    fn test_image_loading_and_exif_rotation() {
        let normal = load_image_from_path(TEST_NORMAL_IMAGE, None).unwrap();
        let rotated = load_image_from_path(TEST_ROTATED_IMAGE, None).unwrap();
        assert!(normal.image.width() > 0 && normal.image.height() > 0);
        assert!(rotated.image.width() > 0 && rotated.image.height() > 0);

        let raw_rotated = imagia::decode(&std::fs::read(TEST_ROTATED_IMAGE).unwrap()).unwrap();
        let orientation = imagia::read_exif(&std::fs::read(TEST_ROTATED_IMAGE).unwrap())
            .unwrap()
            .and_then(|exif| exif.orientation());
        if matches!(orientation, Some(5..=8)) {
            assert_eq!(rotated.image.width(), raw_rotated.height());
            assert_eq!(rotated.image.height(), raw_rotated.width());
        }
    }

    #[test]
    fn test_loading_with_resize_keeps_aspect_and_reports_original_size() {
        let full = load_image_from_path(TEST_NORMAL_IMAGE, None).unwrap();
        let small = load_image_from_path(
            TEST_NORMAL_IMAGE,
            Some(ImgResizeOptions {
                max_width: 32,
                max_height: 32,
            }),
        )
        .unwrap();
        assert!(small.image.width() <= 32 && small.image.height() <= 32);
        assert_eq!(
            (small.original_width, small.original_height),
            (full.image.width(), full.image.height())
        );
    }

    #[test]
    fn test_resize_image_exact() {
        let image = Image::from_u8(4, 4, ColorType::Rgb, vec![100; 4 * 4 * 3]).unwrap();
        let resized = resize_image_exact(&image, 2, 3, Filter::Lanczos3);
        assert_eq!((resized.width(), resized.height()), (2, 3));
    }

    #[test]
    fn test_strict_check_accepts_valid_and_rejects_truncated_files() {
        check_image_decodes_strictly(TEST_NORMAL_IMAGE).unwrap();

        let mut bytes = std::fs::read(TEST_NORMAL_IMAGE).unwrap();
        bytes.truncate(bytes.len() / 2);
        let dir = tempfile::TempDir::new().unwrap();
        let truncated = dir.path().join("truncated.jpg");
        std::fs::write(&truncated, bytes).unwrap();
        check_image_decodes_strictly(&truncated.to_string_lossy()).unwrap_err();
    }

    #[test]
    fn test_png_round_trip_keeps_rgba_pixels() {
        let rgba = vec![1, 2, 3, 255, 10, 20, 30, 128];
        let png = encode_rgba_as_png(rgba.clone(), 2, 1).unwrap();
        assert_eq!(decode_png_as_rgba(&png).unwrap(), (rgba, 2, 1));
    }

    #[test]
    fn test_check_if_can_display_image() {
        assert!(check_if_can_display_image("test.jpg"));
        assert!(check_if_can_display_image("test.png"));
        assert!(check_if_can_display_image("test.webp"));
        assert!(check_if_can_display_image("test.jxl"));
        assert!(check_if_can_display_image("test.cr2"));
        assert!(check_if_can_display_image("test.dng"));
        assert!(check_if_can_display_image("test.JPG"));

        assert!(!check_if_can_display_image("test.txt"));
        assert!(!check_if_can_display_image("test.mp4"));
        assert!(!check_if_can_display_image("test"));
    }

    #[test]
    fn test_loading_netpbm_file() {
        let dir = tempfile::TempDir::new().unwrap();
        let path = dir.path().join("tiny.ppm");
        std::fs::write(&path, [b"P6\n2 1\n255\n".as_slice(), &[255, 0, 0, 0, 255, 0]].concat()).unwrap();
        let loaded = load_image_from_path(path.to_str().unwrap(), None).unwrap();
        assert_eq!((loaded.image.width(), loaded.image.height()), (2, 1));
    }

    #[test]
    fn test_error_handling() {
        load_image_from_path("nonexistent.jpg", None).unwrap_err();
        check_image_decodes_strictly("nonexistent.jpg").unwrap_err();
    }
}
