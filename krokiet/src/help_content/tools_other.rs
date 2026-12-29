//! Built by `tools/krokiet_help.py` from czkawka's `krokiet/src/help` and `krokiet/i18n/en/krokiet.ftl`; build it
//! again instead of editing it.

use crate::widgets::help::{Block, Section, Tab};

pub const INVALID_SYMLINKS: Section = Section {
    title: "Invalid Symlinks",
    is_tool: true,
    tabs: &[Tab {
        title: "Overview",
        blocks: &[
            Block::Heading("Finding broken links"),
            Block::Paragraph(
                "Invalid Symlinks finds symbolic links that point to a missing target or form an endless loop. A link in the middle of a chain that is not a link itself is skipped. The tool has no options.",
            ),
            Block::Paragraph(
                "Deleting a result removes the link only. In all other tools symbolic links are not followed and not scanned.",
            ),
        ],
    }],
};

pub const BAD_EXTENSIONS: Section = Section {
    title: "Bad Extensions",
    is_tool: true,
    tabs: &[Tab {
        title: "Overview",
        blocks: &[
            Block::Heading("Finding wrong extensions"),
            Block::Paragraph(
                "Bad Extensions compares the extension of a file with its real type, which is detected from the first bytes of the content. The Proper Extension column shows what the file really is. The tool has no options, and some extensions are never reported.",
            ),
            Block::Paragraph(
                "Use the Rename button to apply the suggestion to the checked files, or the Rename entry in the context menu for one file. The rename is skipped with a warning if a file with the new name already exists.",
            ),
            Block::Paragraph(
                "Many formats share the same beginning, so the detection is not always unambiguous. ZIP based files like docx, xlsx, jar, apk and epub all look like ZIP archives, and old doc, xls and ppt files share one container. In such cases the tool can only report the family of the format, so check the results before renaming.",
            ),
        ],
    }],
};

pub const BAD_NAMES: Section = Section {
    title: "Bad Names",
    is_tool: true,
    tabs: &[Tab {
        title: "Overview",
        blocks: &[
            Block::Heading("Finding problematic names"),
            Block::Paragraph(
                "Bad Names finds files whose names can cause problems, for example when moving them between systems, and suggests a corrected name. Use Rename to apply it, a file is not renamed if the new name already exists.",
            ),
            Block::Bullet("Uppercase extension, for example .JPG. On by default."),
            Block::Bullet("Emoji in the name. On by default."),
            Block::Bullet("Spaces at the beginning or at the end of the name. On by default."),
            Block::Bullet(
                "Non-ASCII characters like ą, ć or ñ, replaced with ASCII equivalents, and characters illegal in filenames or shell globs (< > : \" / \\ | ? * [ ]) are removed. On by default.",
            ),
            Block::Bullet(
                "Limited charset: allows only ASCII letters, digits and the characters that you list, by default a space and the characters _ . , - ( ) [ ] ! ' and the quotation mark. Letters are first replaced with their ASCII equivalents and the rest is removed, in the name and in the extension. Off by default.",
            ),
            Block::Bullet(
                "Duplicated characters, for example file---name: only repeated characters that are not letters or digits are merged. Off by default.",
            ),
        ],
    }],
};

pub const EXIF_REMOVER: Section = Section {
    title: "Exif Remover",
    is_tool: true,
    tabs: &[Tab {
        title: "Overview",
        blocks: &[
            Block::Heading("Removing metadata from pictures"),
            Block::Paragraph(
                "Exif Remover finds images that contain EXIF metadata such as GPS position, the camera model or the date of creation. It is useful before sharing pictures.",
            ),
            Block::Paragraph(
                "Press Clean to remove the metadata from the checked files. The list of ignored tags keeps the listed tags, separated by commas, using their exact names with the same case. By default it contains Orientation, so that pictures are not rotated. When the list is empty, all tags are removed.",
            ),
            Block::Paragraph(
                "The Clean popup has the option Overwrite files, which is off by default. Without it the original stays untouched and a copy named name.czkawka_cleaned_exif.ext is created. When you overwrite, make a backup of pictures that you cannot afford to lose.",
            ),
            Block::Paragraph(
                "Only the formats supported by the cleaning library are handled, for example JPEG, PNG, TIFF, WebP, JXL and HEIF.",
            ),
        ],
    }],
};

pub const VIDEO_OPTIMIZER: Section = Section {
    title: "Video Optimizer",
    is_tool: true,
    tabs: &[Tab {
        title: "Overview",
        blocks: &[
            Block::Heading("Making videos smaller"),
            Block::Paragraph(
                "Video Optimizer finds videos that can be made smaller and processes them with ffmpeg. It works in one of two modes.",
            ),
            Block::Bullet(
                "Crop: finds videos with black bars or with a static area and cuts them off. Black Bars is the default type, with a threshold of the black pixels (20 by default) and a minimal percentage of the bars (90 by default). The second type is Static Content.",
            ),
            Block::Bullet(
                "Transcode, the default mode: re-encodes videos to a better codec. Videos that already use the codecs from the excluded list, by default h265, hevc, av1 and vp9, are skipped. The Reset button restores the list.",
            ),
            Block::Paragraph(
                "Press Optimize to open a popup with the output settings and to start the processing. For transcoding the popup offers the video codec, the hardware encoder, the CRF quality, noise reduction, limits of the size and of the frame rate, overwriting of files, and a custom ffmpeg command. The tool needs ffmpeg installed.",
            ),
        ],
    }],
};
