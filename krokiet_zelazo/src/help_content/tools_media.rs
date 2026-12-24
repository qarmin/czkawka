//! Built by `tools/krokiet_help.py` from czkawka's `krokiet/src/help` and `krokiet/i18n/en/krokiet.ftl`; build it
//! again instead of editing it.

use krokiet_zelazo_widgets::help::{Block, Section, Tab};

pub const SIMILAR_IMAGES: Section = Section {
    title: "Similar Images",
    is_tool: true,
    tabs: &[
        Tab {
            title: "Overview",
            blocks: &[
                Block::Heading("Finding similar pictures"),
                Block::Paragraph(
                    "Similar Images finds pictures that look alike, even if they differ in size, quality, format or have small edits. Every image gets a short perceptual fingerprint, and images with close fingerprints are grouped.",
                ),
                Block::Paragraph(
                    "The content is compared, not the file format, so a JPEG and a WebP of the same picture are grouped together. The orientation saved in EXIF is applied before the comparison.",
                ),
                Block::Paragraph(
                    "Supported formats: JPEG, PNG, BMP, TIFF, WebP, TGA, Farbfeld, QOI, EXR, JXL and RAW files. HEIC needs a build with heif support and AVIF a build with avif support. GIF and ICO are not scanned. The optional libraw library only replaces the built in RAW decoder.",
                ),
                Block::Paragraph(
                    "The algorithms ignore colors, so a black and white copy of a picture is found as similar to the original.",
                ),
            ],
        },
        Tab {
            title: "Options",
            blocks: &[
                Block::Heading("Options of the tool"),
                Block::Bullet(
                    "Max difference: the maximal distance of the fingerprints, from 0 to 40 and 10 by default. Lower values are stricter. A fingerprint of hash size 8 has 64 bits, so 40 matches almost everything.",
                ),
                Block::Bullet(
                    "Hash size: 8, 16, 32 or 64, 16 by default. A bigger fingerprint is more precise and gives fewer false matches, but needs a higher max difference to find re-encoded copies.",
                ),
                Block::Bullet(
                    "Hash type: Mean (default, fastest and most permissive), Gradient, VertGradient, DoubleGradient, Median and BlockHash. Gradient types are more sensitive to structure, Median resists brightness changes and BlockHash does not resize the image.",
                ),
                Block::Bullet(
                    "Resize algorithm: how the image is shrunk before hashing: Lanczos3 (default), Gaussian, CatmullRom, Triangle or Nearest.",
                ),
                Block::Bullet(
                    "Geometric invariance: off by default, or also finds mirrored and flipped images, or additionally images rotated by 90, 180 and 270 degrees. It makes the scan slower.",
                ),
                Block::Bullet(
                    "Ignore images with the same size or the same resolution: hides groups where all images have identical byte size or pixel dimensions.",
                ),
            ],
        },
        Tab {
            title: "Tips",
            blocks: &[
                Block::Heading("Good to know"),
                Block::Bullet(
                    "Known copies are not found: lower the minimal file size, which is 16 KB by default, raise the max difference, or try Gradient or DoubleGradient with hash size 32 or 64.",
                ),
                Block::Bullet(
                    "Too many unrelated pictures in a group: lower the max difference to 4 or 5 and raise the hash size. Large uniform areas like black borders make pictures look similar.",
                ),
                Block::Bullet(
                    "A good start for re-encoded or resized copies is Mean with hash size 16 and max difference between 8 and 10. For stricter matching use Gradient with size 32 and difference 4 or 5.",
                ),
                Block::Bullet(
                    "The Compare button opens a side by side view of the images from a group, with an overlay and a difference mode.",
                ),
                Block::Bullet(
                    "HEIC pictures are found only by builds with heif support, AVIF by builds with avif support.",
                ),
                Block::Bullet(
                    "Changing the hash size, the hash type, the resize algorithm or the geometric invariance needs the images to be hashed again, because they are part of the cache key. The image preview option is in the general settings.",
                ),
            ],
        },
    ],
};

pub const SIMILAR_VIDEOS: Section = Section {
    title: "Similar Videos",
    is_tool: true,
    tabs: &[
        Tab {
            title: "Overview",
            blocks: &[
                Block::Heading("Finding similar videos"),
                Block::Paragraph(
                    "Similar Videos samples frames from each video, computes their perceptual hashes and compares the sequences in short windows of time. It finds re-encoded or resized copies of the same material, and also a shorter clip that is a part of a longer video.",
                ),
                Block::Paragraph(
                    "The visual mode needs ffmpeg and ffprobe available in PATH. They are not bundled. Restart the application after installing them. The audio fingerprint mode does not need them, but the thumbnails do.",
                ),
                Block::Bullet("Linux: sudo apt install ffmpeg or sudo pacman -S ffmpeg."),
                Block::Bullet("macOS: brew install ffmpeg."),
                Block::Bullet(
                    "Windows: install ffmpeg and add its folder to PATH, or place ffmpeg.exe next to the Krokiet executable.",
                ),
                Block::Paragraph(
                    "There is also an audio fingerprint mode that compares the sound of the videos. It is more demanding and is switched on in the options.",
                ),
            ],
        },
        Tab {
            title: "Options",
            blocks: &[
                Block::Heading("Options of the visual mode"),
                Block::Paragraph(
                    "A quick preset sets the values for you: Near-identical, Similar and Movies (long skip). Choose Custom to change them yourself, the sliders are shown only then.",
                ),
                Block::Bullet(
                    "Max difference: how different two videos can be, from 0 to 20, 15 by default. Lower is stricter.",
                ),
                Block::Bullet(
                    "Skip duration: the number of seconds skipped at the start, from 0 to 300 and 15 by default, to avoid intros and black openers. It is never more than 15 percent of the length of a video.",
                ),
                Block::Bullet(
                    "Video hash duration: the length of every sampled window, from 2 to 60 seconds and 10 by default.",
                ),
                Block::Bullet(
                    "Window count: how many places of the video are sampled, from 1 to 20 and 5 by default. More is more accurate and slower.",
                ),
                Block::Bullet(
                    "Duration tolerance: videos are compared only if their lengths differ by no more than this percentage, 20 by default.",
                ),
                Block::Bullet(
                    "Min matching windows: the share of windows that must agree to call two videos the same, from 20 to 100 percent and 60 by default.",
                ),
                Block::Bullet(
                    "Subclip min match: the share of windows that must agree to find a shorter clip inside a longer video, 50 percent by default.",
                ),
                Block::Bullet(
                    "Letterbox crop detection, which is on by default, and ignoring videos with the same size or the same resolution.",
                ),
                Block::Heading("Options of the audio mode"),
                Block::Bullet(
                    "Presets: Identical videos, Clip in longer video and Similar content, or Custom with the similarity (80 percent by default), the length ratio (0.1), the minimal duration of a file (10 seconds) and the maximal audio difference (3).",
                ),
            ],
        },
        Tab {
            title: "Tips",
            blocks: &[
                Block::Heading("Good to know"),
                Block::Bullet(
                    "Nothing is found: raise the video hash duration and the window count, lower the skip duration, raise the max difference, lower the min matching windows or raise the duration tolerance.",
                ),
                Block::Bullet(
                    "Too many false matches: lower the max difference. Common intros and outros can also cause them. Short videos are still compared, the windows are made smaller for them.",
                ),
                Block::Bullet(
                    "Every video is processed only once. In the visual mode the cache depends on the skip duration, the hash duration, the crop detection and the window count, so changing them needs a new processing. Parameters of grouping, such as max difference, do not invalidate the cache.",
                ),
                Block::Bullet(
                    "Thumbnails of the results are configured in the general settings: the position in the video, a grid of tiles instead of one picture and removing unused thumbnails older than 7 days.",
                ),
            ],
        },
    ],
};

pub const MUSIC_DUPLICATES: Section = Section {
    title: "Music Duplicates",
    is_tool: true,
    tabs: &[Tab {
        title: "Overview",
        blocks: &[
            Block::Heading("Finding duplicate music"),
            Block::Paragraph(
                "Music Duplicates finds the same songs stored in different files or in different quality. There are two ways of comparing them.",
            ),
            Block::Bullet(
                "Tags: compares the tags saved in the files. Title and artist are compared by default. You can also compare bitrate, genre, year and length. All selected tags must match. The approximate comparison works only for the title and the artist, it ignores the case, the text in brackets and the punctuation. Files with an empty tag are not grouped by it.",
            ),
            Block::Bullet(
                "Fingerprint: compares the sound itself, so it finds the same recording even with missing or different tags. The option to compare within groups of similar titles is off by default. The max difference is from 0 to 10 and 3 by default, and the minimal duration of the compared fragment is from 0 to 180 seconds and 5 by default.",
            ),
            Block::Paragraph("Fingerprints need more time than tags."),
        ],
    }],
};

pub const BROKEN_FILES: Section = Section {
    title: "Broken Files",
    is_tool: true,
    tabs: &[Tab {
        title: "Overview",
        blocks: &[
            Block::Heading("Finding damaged files"),
            Block::Paragraph(
                "Broken Files checks if the files can be opened by a library for their type. Files that fail are probably corrupted or truncated.",
            ),
            Block::Paragraph(
                "Choose the checked types in the options. Enabled by default: audio, PDF, archives, images, fonts and markup (JSON, XML, TOML, YAML and SVG). Disabled by default: video.",
            ),
            Block::Bullet(
                "The files are chosen by their extension, and a video is checked only if one of the two video options is enabled.",
            ),
            Block::Bullet("Video (ffprobe) is a quick check of the header and needs ffmpeg."),
            Block::Bullet("Video (ffmpeg) decodes the whole file, which is very slow, and needs ffmpeg."),
            Block::Paragraph(
                "The libraries can report problems in files that work fine. For example the message about an invalid main_data offset in MP3 files is caused by a very strict decoder and most players play such files. Check the files before deleting them.",
            ),
        ],
    }],
};
