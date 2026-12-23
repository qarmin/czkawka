use zelazo::{
    app::{Element, ViewCx},
    ir::{Dimension, Edges, FlexDirection, LayoutStyle, Overflow},
};

use super::page;
use crate::{
    Msg,
    data::Tool,
    keys,
    look::{self, Icon, tokens},
};

const HOME_GAP: f32 = 10.0;
const HOME_PADDING: f32 = 12.0;

/// The icon of a tool and its color, with the color of the round behind the icon.
pub(crate) const fn style(tool: Tool) -> (Icon, &'static str, &'static str) {
    match tool {
        Tool::DuplicateFiles => (
            Icon::FolderOpen,
            zelazo::ir::tokens::color::ACCENT,
            tokens::TOOL_DUPLICATES_CIRCLE,
        ),
        Tool::EmptyFolders => (
            Icon::Folder,
            tokens::TOOL_EMPTY_FOLDERS,
            tokens::TOOL_EMPTY_FOLDERS_CIRCLE,
        ),
        Tool::EmptyFiles => (Icon::File, tokens::TOOL_EMPTY_FILES, tokens::TOOL_EMPTY_FILES_CIRCLE),
        Tool::BigFiles => (Icon::Archive, tokens::TOOL_BIG_FILES, tokens::TOOL_BIG_FILES_CIRCLE),
        Tool::TemporaryFiles => (
            Icon::Trash,
            tokens::TOOL_TEMPORARY_FILES,
            tokens::TOOL_TEMPORARY_FILES_CIRCLE,
        ),
        Tool::SimilarImages => (
            Icon::Image,
            tokens::TOOL_SIMILAR_IMAGES,
            tokens::TOOL_SIMILAR_IMAGES_CIRCLE,
        ),
        Tool::BrokenFiles => (
            Icon::Warning,
            tokens::TOOL_BROKEN_FILES,
            tokens::TOOL_BROKEN_FILES_CIRCLE,
        ),
        Tool::BadExtensions => (
            Icon::Tag,
            tokens::TOOL_BAD_EXTENSIONS,
            tokens::TOOL_BAD_EXTENSIONS_CIRCLE,
        ),
        Tool::BadNames => (Icon::Edit, tokens::TOOL_BAD_NAMES, tokens::TOOL_BAD_NAMES_CIRCLE),
        Tool::SimilarVideos => (
            Icon::Video,
            tokens::TOOL_SIMILAR_VIDEOS,
            tokens::TOOL_SIMILAR_VIDEOS_CIRCLE,
        ),
        Tool::SameMusic => (Icon::Music, tokens::TOOL_SAME_MUSIC, tokens::TOOL_SAME_MUSIC_CIRCLE),
        Tool::ExifRemover => (Icon::Camera, tokens::TOOL_EXIF, tokens::TOOL_EXIF_CIRCLE),
        Tool::FileSearch => (
            Icon::FolderOpen,
            tokens::TOOL_FILE_SEARCH,
            tokens::TOOL_FILE_SEARCH_CIRCLE,
        ),
        Tool::DiskUsage => (Icon::Chart, tokens::TOOL_DISK_USAGE, tokens::TOOL_DISK_USAGE_CIRCLE),
    }
}

pub fn home(cx: &ViewCx) -> Element<Msg> {
    let cards = Tool::ALL.map(|tool| {
        let note = tool.description();
        look::tool_card(
            &keys::tool_card(tool),
            style(tool),
            &tool.name(),
            &note,
            Msg::Open(tool),
        )
    });
    let list = Element::container(keys::HOME_LIST)
        .layout(LayoutStyle {
            direction: FlexDirection::Column,
            gap: HOME_GAP,
            padding: Edges::all(HOME_PADDING),
            overflow_y: Overflow::ScrollHidden,
            grow: 1.0,
            basis: Dimension::Px(0.0),
            ..LayoutStyle::default()
        })
        .with_children(cards);
    page(cx, keys::HOME, [list])
}
