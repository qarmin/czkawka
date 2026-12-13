macro_rules! concat_extensions {
    ($($part:expr),+ $(,)?) => {{
        const LEN: usize = 0 $(+ $part.len())+;
        // Indices are in bounds by construction of LEN, a mistake would be a compile error
        #[expect(clippy::indexing_slicing)]
        const JOINED: [&str; LEN] = {
            let mut joined = [""; LEN];
            let mut position = 0;
            $(
                let part: &[&str] = $part;
                let mut index = 0;
                while index < part.len() {
                    joined[position] = part[index];
                    position += 1;
                    index += 1;
                }
            )+
            joined
        };
        &JOINED
    }};
}

const STILL_IMAGES: &[&str] = &[
    "jpg", "jpeg", "jpe", "jfif", "jif", "jfi", "png", "bmp", "dib", "tiff", "tif", "tga", "ff", "webp", "exr", "qoi",
    "jxl", "avif", "dds", "hdr", "ppm", "pgm", "pbm", "pnm", "pam", "pfm",
];
const HEIC: &[&str] = &["heif", "heifs", "heic", "heics", "avci", "avcs", "hif"];
const RAW: &[&str] = &[
    "ari", "cr3", "cr2", "crw", "dng", "erf", "raf", "3fr", "kdc", "dcs", "dcr", "iiq", "mos", "mef", "mrw", "nef",
    "nrw", "orf", "rw2", "pef", "srw", "arw", "srf", "sr2",
];
// Icons and animations: their frames mix up similarity results
const ICONS_AND_ANIMATIONS: &[&str] = &["gif", "apng", "avifs", "ico", "cur"];
const BROKEN_CHECK_ONLY: &[&str] = &["pnz"];

/// Everything that can be decoded and displayed
pub const IMAGE_EXTENSIONS: &[&str] = concat_extensions!(STILL_IMAGES, HEIC, RAW, ICONS_AND_ANIMATIONS);
pub const SIMILAR_IMAGES_EXTENSIONS: &[&str] = concat_extensions!(STILL_IMAGES, HEIC, RAW);
// HEIC and RAW are left out: strict decoding covers only PNG, JPEG, GIF and WebP, so they would give false positives
pub const BROKEN_IMAGE_FILES_EXTENSIONS: &[&str] =
    concat_extensions!(STILL_IMAGES, ICONS_AND_ANIMATIONS, BROKEN_CHECK_ONLY);

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    fn assert_unique(extensions: &[&str]) {
        let unique: HashSet<_> = extensions.iter().collect();
        assert_eq!(unique.len(), extensions.len(), "duplicates in {extensions:?}");
    }

    #[test]
    fn lists_have_no_duplicates() {
        assert_unique(IMAGE_EXTENSIONS);
        assert_unique(SIMILAR_IMAGES_EXTENSIONS);
        assert_unique(BROKEN_IMAGE_FILES_EXTENSIONS);
    }

    #[test]
    fn similar_images_skips_icons_and_animations() {
        for extension in ICONS_AND_ANIMATIONS {
            assert!(!SIMILAR_IMAGES_EXTENSIONS.contains(extension));
            assert!(IMAGE_EXTENSIONS.contains(extension));
        }
    }

    #[test]
    fn similar_images_is_subset_of_all_images() {
        assert!(SIMILAR_IMAGES_EXTENSIONS.iter().all(|e| IMAGE_EXTENSIONS.contains(e)));
    }

    #[test]
    fn broken_files_skips_heic_and_raw() {
        assert!(
            HEIC.iter()
                .chain(RAW)
                .all(|e| !BROKEN_IMAGE_FILES_EXTENSIONS.contains(e))
        );
    }

    #[test]
    fn imagia_recognizes_extensions() {
        // imagia has no extension mapping for these, they are decoded through header detection
        let header_only = ["jif", "jfi", "heifs", "heics", "avci", "avcs"];
        for extension in STILL_IMAGES
            .iter()
            .chain(HEIC)
            .chain(ICONS_AND_ANIMATIONS)
            .filter(|e| !header_only.contains(e))
        {
            assert!(
                imagia::Format::from_extension(extension).is_some(),
                "{extension} is not known to imagia"
            );
        }
    }
}
