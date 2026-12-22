//! The icons of Cedinia, SVG files built into the binary and drawn as masks in the color of the node's foreground.

use zelazo::{
    app::Element,
    assets::{SharedAssets, SvgAssets},
    ir::{Dimension, LayoutStyle, Size, Style, Token},
    svg::SvgSource,
};

macro_rules! icons {
    ($($variant:ident => $file:literal),* $(,)?) => {
        zelazo::ir::named_enum! {
            pub enum Icon: "icon" {
                $($variant => $file),*
            }
        }

        const FILES: &[(Icon, &[u8])] = &[
            $((Icon::$variant, include_bytes!(concat!("../../assets/icons/", $file, ".svg")))),*
        ];
    };
}

icons! {
    Archive => "archive",
    TypeAudio => "type_audio",
    TypeVideo => "type_video",
    TypeImage => "type_image",
    TypeArchive => "type_archive",
    TypeDocument => "type_document",
    TypeCode => "type_code",
    TypeDiskImage => "type_disk_image",
    TypeBinary => "type_binary",
    TypeOther => "type_other",
    Bell => "bell",
    Camera => "camera",
    Chart => "chart",
    Check => "check",
    ChevronLeft => "chevron-left",
    ChevronRight => "chevron-right",
    Close => "close",
    Edit => "edit",
    ExternalLink => "external-link",
    File => "file",
    FolderOpen => "folder-open",
    Folder => "folder",
    Image => "image",
    Lock => "lock",
    Music => "music",
    Play => "play",
    Save => "save",
    Search => "search",
    Stop => "stop",
    CompareSwap => "compare_swap",
    ComparePrev => "compare_prev",
    CompareNext => "compare_next",
    CompareBack => "compare_back",
    Info => "info",
    Tag => "tag",
    Trash => "trash",
    Video => "video",
    Warning => "warning",
    NavFolder => "nav_folder",
    NavHome => "nav_home",
    NavLogo => "nav_logo",
    NavMore => "nav_more",
}

/// Every icon, then the thumbnails made while the application runs: ready for the harness.
pub fn assets() -> SvgAssets<SharedAssets> {
    let assets = SvgAssets::new().or(crate::thumbs::store().clone());
    for (icon, bytes) in FILES {
        assets.add_lazily(icon.as_str(), *bytes);
    }
    assets
}

/// An icon `size` square in the color of `tint` (a token).
pub fn icon<Msg>(key: impl Into<String>, icon: Icon, size: f32, tint: &'static str) -> Element<Msg> {
    let pixels = size.round().max(1.0) as u32;
    Element::image(key.into(), SvgSource::new(icon.as_str(), pixels, pixels).to_string())
        .layout(LayoutStyle {
            size: Size {
                width: Dimension::Px(size),
                height: Dimension::Px(size),
            },
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .style(Style {
            foreground: Some(Token::new(tint)),
            ..Style::default()
        })
}
