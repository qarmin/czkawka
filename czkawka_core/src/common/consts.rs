pub const DEFAULT_THREAD_SIZE: usize = 8 * 1024 * 1024; // 8 MB
pub const DEFAULT_WORKER_THREAD_SIZE: usize = 4 * 1024 * 1024; // 4 MB
pub const VIDEO_RESOLUTION_LIMIT: u32 = 16 * 1024; // Cap so width * height fits in i32 (the GUI stores the product as i32; larger values would overflow).

pub const ZIP_FILES_EXTENSIONS: &[&str] = &["zip", "jar"];
pub const SEVENZ_FILES_EXTENSIONS: &[&str] = &["7z"];
pub const GZ_FILES_EXTENSIONS: &[&str] = &["gz", "tgz"];
pub const TAR_FILES_EXTENSIONS: &[&str] = &["tar"];
pub const ZST_FILES_EXTENSIONS: &[&str] = &["zst", "tzst"];
// WOFF and WOFF2 are excluded: they wrap TTF/OTF in a compressed container that ttf-parser cannot read.
pub const FONT_FILES_EXTENSIONS: &[&str] = &["ttf", "otf", "ttc"];
// Markup/structured-text files - validated as JSON, XML, TOML or YAML
pub const JSON_FILES_EXTENSIONS: &[&str] = &["json"];
pub const XML_FILES_EXTENSIONS: &[&str] = &["xml", "xhtml", "xsd", "xsl", "xslt", "rss", "atom"];
pub const SVG_FILES_EXTENSIONS: &[&str] = &["svg", "svgz"];
pub const TOML_FILES_EXTENSIONS: &[&str] = &["toml"];
pub const YAML_FILES_EXTENSIONS: &[&str] = &["yaml", "yml"];
pub const BZ2_FILES_EXTENSIONS: &[&str] = &["bz2", "tbz2", "tbz"];
pub const XZ_FILES_EXTENSIONS: &[&str] = &["xz", "txz"];
pub const PDF_FILES_EXTENSIONS: &[&str] = &["pdf"];
// Every ending that audia::ContainerFormat::extensions lists (a test keeps both in sync); "pcm" is not here, as raw PCM has no header to recognize.
pub const AUDIO_FILES_EXTENSIONS: &[&str] = &[
    "wav", "wave", "bwf", "rf64", "w64", "aiff", "aif", "aifc", "afc", "adx", "au", "snd", "gsm", "dsf", "dff",
    "flac", // PCM, DSD, lossless
    "mp3", "mp2", "mp1", "mpa", "mpga", "mp2a", "m3a", "aac", "adts", "ac3", "eac3", "ec3", "sbc", // Frame based
    "thd", "mlp", "truehd", "dts", "dtshd", "ogg", "oga", "opus", "spx", // Disc and Ogg
    "m4a", "m4b", "m4p", "m4r", "mp4a", "f4a", "f4b", "caf", "mka", "weba", // Containers
    "wv", "tta", "ape", "mpc", "mp+", "mpp", "wma", // Other codecs
];
// Endings of audia and vidia containers that hold pictures. "ts" and "mts" are left out on purpose, they are mostly TypeScript.
pub const VIDEO_FILES_EXTENSIONS: &[&str] = &[
    "mp4", "m4v", "mkv", "mk3d", "avi", "divx", "mov", "webm", "flv", "wmv", "asf", // Popular
    "mpeg", "mpg", "mpe", "m2p", "m2ts", "m2t", "vob", "evo", // MPEG / broadcast
    "3gp", "3g2", "f4v", "f4p", "qt", // Mobile / legacy
    "ogv", "ogx", "ogm", "ivf", // Ogg and IVF
    "dv", "dif", "mxf", // Professional
    "h264", "264", "h265", "265", "hevc", "av1", "obu", "rcv", "vc1", "mpv", "m1v", "m2v", // Bare streams
];

pub const TEXT_FILES_EXTENSIONS: &[&str] = &[
    "txt", "md", "csv", "log", "ini", "json", "xml", "yaml", "yml", "toml", "doc", "docx", "rtf", "odt",
];

// "dng" - is theoretically a tiff file, but little_exif have problem with saving metadata to it
pub const EXIF_FILES_EXTENSIONS: &[&str] = &[
    "jpg", "jpeg", "jfif", "png", "tiff", "tif", "avif", "jxl", "webp", "heic", "heif",
];

#[cfg(test)]
mod tests {
    use audia::containers::ContainerFormat;

    use super::*;

    const EXCLUDED_VIDEO_EXTENSIONS: &[&str] = &["ts", "mts"];

    #[test]
    fn audio_extensions_cover_audia() {
        for extension in ContainerFormat::ALL.into_iter().flat_map(ContainerFormat::extensions) {
            assert!(
                AUDIO_FILES_EXTENSIONS.contains(extension),
                "missing audio extension {extension}"
            );
        }
    }

    #[test]
    fn video_extensions_cover_audia() {
        for extension in ContainerFormat::ALL
            .into_iter()
            .flat_map(ContainerFormat::video_extensions)
        {
            if !EXCLUDED_VIDEO_EXTENSIONS.contains(extension) {
                assert!(
                    VIDEO_FILES_EXTENSIONS.contains(extension),
                    "missing video extension {extension}"
                );
            }
        }
    }

    #[test]
    fn excluded_extensions_are_not_scanned() {
        for extension in EXCLUDED_VIDEO_EXTENSIONS {
            assert!(!VIDEO_FILES_EXTENSIONS.contains(extension));
            assert!(!AUDIO_FILES_EXTENSIONS.contains(extension));
        }
    }
}
