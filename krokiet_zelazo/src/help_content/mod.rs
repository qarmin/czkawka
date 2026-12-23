//! Krokiet's help in English, in the order of the original. Built by `tools/krokiet_help.py` from czkawka's
//! `krokiet/src/help` and `krokiet/i18n/en/krokiet.ftl`; build it again instead of editing it.

mod disk_usage;
mod faq;
mod file_search;
mod general;
mod tools_files;
mod tools_media;
mod tools_other;

use krokiet_zelazo_widgets::help::Section;

use crate::data::Tool;

pub const SECTIONS: &[Section] = &[
    general::GETTING_STARTED,
    general::SELECTION,
    general::SETTINGS,
    tools_files::DUPLICATE_FILES,
    tools_files::EMPTY_FOLDERS,
    tools_files::BIG_FILES,
    tools_files::EMPTY_FILES,
    tools_files::TEMPORARY_FILES,
    tools_media::SIMILAR_IMAGES,
    tools_media::SIMILAR_VIDEOS,
    tools_media::MUSIC_DUPLICATES,
    tools_media::BROKEN_FILES,
    tools_other::INVALID_SYMLINKS,
    tools_other::BAD_EXTENSIONS,
    tools_other::BAD_NAMES,
    tools_other::EXIF_REMOVER,
    tools_other::VIDEO_OPTIMIZER,
    disk_usage::SECTION,
    file_search::SECTION,
    general::SHORTCUTS,
    faq::FAQ,
];

/// The section of each tool, what the help opens on while the tool is shown.
pub const TOOL_SECTIONS: &[(Tool, usize)] = &[
    (Tool::DuplicateFiles, 3),
    (Tool::EmptyFolders, 4),
    (Tool::BigFiles, 5),
    (Tool::EmptyFiles, 6),
    (Tool::TemporaryFiles, 7),
    (Tool::SimilarImages, 8),
    (Tool::SimilarVideos, 9),
    (Tool::MusicDuplicates, 10),
    (Tool::BrokenFiles, 11),
    (Tool::InvalidSymlinks, 12),
    (Tool::BadExtensions, 13),
    (Tool::BadNames, 14),
    (Tool::ExifRemover, 15),
    (Tool::VideoOptimizer, 16),
    (Tool::DiskUsage, 17),
    (Tool::FileSearch, 18),
];
