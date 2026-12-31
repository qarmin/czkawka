//! Krokiet's icons, SVG files built into the binary: monochrome ones are drawn as a mask and get their color from the
//! theme, colorized (the text color, grey when disabled, the color on the accent); the file types and the
//! logos keep their own colors. Every icon is a variant of [`Icon`], so a name in the view cannot drift from a file on disk.

use zelazo::{assets::SvgAssets, ir::tokens::color, svg::SvgSource};

use crate::widgets::tokens;

/// The color of a monochrome icon: the text's, grey (disabled, inactive) or the one on the accent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tint {
    Plain,
    Dim,
    /// The icon of a disabled button: it is drawn in the disabled text colour.
    Disabled,
    /// Krokiet's resting icons: the text color at about 65%.
    Muted,
    OnAccent,
    /// The icon of a disabled button that is on the accent (checked).
    OnAccentDisabled,
    /// A tool with results: Krokiet's teal.
    Done,
}

impl Tint {
    pub const fn token(self) -> &'static str {
        match self {
            Self::Plain => color::ON_SURFACE,
            Self::Dim => tokens::ICON_DIM,
            Self::Disabled => tokens::TEXT_DISABLED,
            Self::OnAccent => color::ON_ACCENT,
            Self::OnAccentDisabled => tokens::PRIMARY_DISABLED_TEXT,
            Self::Muted => tokens::ICON_MUTED,
            Self::Done => tokens::TAB_DONE_ICON,
        }
    }
}

macro_rules! monochrome {
    (mono) => {
        true
    };
    (color) => {
        false
    };
}

/// Declares the icons: each with its file name in `assets/icons` and whether it is a mask the theme colors.
macro_rules! icons {
    ($($variant:ident => $file:literal $kind:ident),* $(,)?) => {
        zelazo::ir::named_enum! {
            pub enum Icon: "icon" {
                $($variant => $file),*
            }
        }

        impl Icon {
            pub const fn is_monochrome(self) -> bool {
                match self {
                    $(Self::$variant => monochrome!($kind)),*
                }
            }
        }

        const FILES: &[(Icon, &[u8])] = &[
            $((Icon::$variant, include_bytes!(concat!("../../assets/icons/", $file, ".svg")))),*
        ];
    };
}

icons! {
    Search => "search" mono,
    Stop => "stop" mono,
    Select => "select" mono,
    Move => "move" mono,
    Delete => "delete" mono,
    Trash => "trash" mono,
    Save => "save" mono,
    Sort => "sort" mono,
    Dir => "dir" mono,
    Info => "info" mono,
    FolderAdd => "folder_add" mono,
    FileAdd => "file_add" mono,
    ManualAdd => "manual_add" mono,
    Settings => "settings" mono,
    Subsettings => "subsettings" mono,
    Help => "help" mono,
    Rename => "rename" mono,
    Optimize => "optimize" mono,
    Clean => "clean" mono,
    Repair => "repair" mono,
    VideoSearch => "video_search" mono,
    Compare => "compare" mono,
    Hardlink => "hardlink" mono,
    Symlink => "symlink" mono,
    FolderHeader => "folder_header" mono,
    Borders => "borders" mono,
    Extensions => "extensions" mono,
    ZoomUp => "zoom_up" mono,
    ZoomReset => "zoom_reset" mono,
    Square => "square" mono,
    Check => "check" mono,
    ArrowLeft => "arrow_left" mono,
    ArrowRight => "arrow_right" mono,
    ComparePrev => "compare_prev" mono,
    CompareNext => "compare_next" mono,
    CompareSwap => "compare_swap" mono,
    CompareDiff => "compare_diff" mono,
    CompareSplit => "compare_split" mono,
    CompareOverlay => "compare_overlay" mono,
    CompareBack => "compare_back" mono,
    TypeAudio => "type_audio" color,
    TypeVideo => "type_video" color,
    TypeImage => "type_image" color,
    TypeArchive => "type_archive" color,
    TypeDocument => "type_document" color,
    TypeCode => "type_code" color,
    TypeDiskImage => "type_disk_image" color,
    TypeBinary => "type_binary" color,
    TypeOther => "type_other" color,
    LogoFlag => "logo_flag" color,
    LogoAbout => "logo_flag_name_vertical" color,
    ToolDuplicates => "tool_duplicates" mono,
    ToolEmptyFolders => "tool_empty_folders" mono,
    ToolBigFiles => "tool_big_files" mono,
    ToolEmptyFiles => "tool_empty_files" mono,
    ToolTemporaryFiles => "tool_temporary_files" mono,
    ToolInvalidSymlinks => "tool_invalid_symlinks" mono,
    ToolBrokenFiles => "tool_broken_files" mono,
    ToolExifRemover => "tool_exif_remover" mono,
    ToolVideoOptimizer => "tool_video_optimizer" mono,
    ToolDiskUsage => "tool_disk_usage" mono,
    ToolBadNames => "tool_bad_names" mono,
    Remove => "remove" mono,
    Dismiss => "dismiss" mono,
    Dropdown => "dropdown" mono,
    Checkmark => "checkmark" mono,
    Lock => "lock" mono,
    SortAscending => "sort_ascending" mono,
    SortDescending => "sort_descending" mono,
    Scope => "scope" mono,
    Reset => "reset" mono,
    Close => "close" mono,
}

/// The source an image node uses for an icon drawn `size` pixels square: `search@20x20`.
pub fn source(icon: Icon, size: f32) -> String {
    source_in(icon, size, size)
}

/// The source of an icon drawn to fit a `width` by `height` box.
pub fn source_in(icon: Icon, width: f32, height: f32) -> String {
    let pixel = |length: f32| length.round().max(1.0) as u32;
    let source = SvgSource::new(icon.as_str(), pixel(width), pixel(height));
    if icon.is_monochrome() { source } else { source.colors() }.to_string()
}

/// The source of any icon drawn as a mask: the color comes from the node's foreground, whatever the file's own. The gallery stretches the two add icons over a square, unlike the bottom panel.
pub fn masked(icon: Icon, size: f32) -> String {
    let pixel = size.round().max(1.0) as u32;
    let source = SvgSource::new(icon.as_str(), pixel, pixel);
    if matches!(icon, Icon::FileAdd | Icon::FolderAdd) {
        source.stretched()
    } else {
        source
    }
    .to_string()
}

/// Every icon, ready for the harness; a file that does not parse draws nothing and the frame reports it missing.
pub fn assets() -> SvgAssets {
    let assets = SvgAssets::new();
    for (icon, bytes) in FILES {
        assets.add_lazily(icon.as_str(), *bytes);
    }
    assets
}
