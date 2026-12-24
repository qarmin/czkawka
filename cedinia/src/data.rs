//! What the screens show: the tools and the rows of a result list.

use czkawka_core::tools::disk_usage::category::FileCategory;

use crate::i18n::{ids, tr};

/// The tools of this port: the ones whose results are plain files that a phone can delete right away.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Tool {
    DuplicateFiles,
    EmptyFolders,
    EmptyFiles,
    BigFiles,
    TemporaryFiles,
    SimilarImages,
    BrokenFiles,
    BadExtensions,
    BadNames,
    SimilarVideos,
    SameMusic,
    ExifRemover,
    DiskUsage,
    FileSearch,
}

impl Tool {
    pub const ALL: [Self; 14] = [
        Self::DuplicateFiles,
        Self::EmptyFolders,
        Self::SimilarImages,
        Self::EmptyFiles,
        Self::TemporaryFiles,
        Self::BigFiles,
        Self::BrokenFiles,
        Self::BadExtensions,
        Self::SameMusic,
        Self::BadNames,
        Self::ExifRemover,
        Self::SimilarVideos,
        Self::DiskUsage,
        Self::FileSearch,
    ];

    pub fn name(self) -> String {
        match self {
            Self::DuplicateFiles => tr(ids::TOOL_DUPLICATE_FILES),
            Self::EmptyFolders => tr(ids::TOOL_EMPTY_FOLDERS),
            Self::EmptyFiles => tr(ids::TOOL_EMPTY_FILES),
            Self::BigFiles => tr(ids::TOOL_BIG_FILES),
            Self::TemporaryFiles => tr(ids::TOOL_TEMPORARY_FILES),
            Self::SimilarImages => tr(ids::TOOL_SIMILAR_IMAGES),
            Self::BrokenFiles => tr(ids::TOOL_BROKEN_FILES),
            Self::BadExtensions => tr(ids::TOOL_BAD_EXTENSIONS),
            Self::BadNames => tr(ids::TOOL_BAD_NAMES),
            Self::SimilarVideos => tr(ids::TOOL_SIMILAR_VIDEOS),
            Self::SameMusic => tr(ids::TOOL_SAME_MUSIC),
            Self::ExifRemover => tr(ids::TOOL_EXIF_REMOVER),
            Self::DiskUsage => tr(ids::TOOL_DISK_USAGE),
            Self::FileSearch => tr(ids::TOOL_FILE_SEARCH),
        }
    }

    pub fn description(self) -> String {
        match self {
            Self::DuplicateFiles => tr(ids::HOME_DUP_DESCRIPTION),
            Self::EmptyFolders => tr(ids::HOME_EMPTY_FOLDERS_DESCRIPTION),
            Self::EmptyFiles => tr(ids::HOME_EMPTY_FILES_DESCRIPTION),
            Self::BigFiles => tr(ids::HOME_BIG_FILES_DESCRIPTION),
            Self::TemporaryFiles => tr(ids::HOME_TEMP_FILES_DESCRIPTION),
            Self::SimilarImages => tr(ids::HOME_SIMILAR_IMAGES_DESCRIPTION),
            Self::BrokenFiles => tr(ids::HOME_BROKEN_FILES_DESCRIPTION),
            Self::BadExtensions => tr(ids::HOME_BAD_EXTENSIONS_DESCRIPTION),
            Self::BadNames => tr(ids::HOME_BAD_NAMES_DESCRIPTION),
            Self::SimilarVideos => tr(ids::HOME_SIMILAR_VIDEOS_DESCRIPTION),
            Self::SameMusic => tr(ids::HOME_SAME_MUSIC_DESCRIPTION),
            Self::ExifRemover => tr(ids::HOME_EXIF_DESCRIPTION),
            Self::DiskUsage => tr(ids::HOME_DISK_USAGE_DESCRIPTION),
            Self::FileSearch => tr(ids::HOME_FILE_SEARCH_DESCRIPTION),
        }
    }

    /// The band over the settings of this tool.
    pub fn settings_header(self) -> String {
        tr(match self {
            Self::DuplicateFiles => ids::SETTINGS_DUPLICATES_HEADER,
            Self::SimilarImages => ids::SETTINGS_SIMILAR_IMAGES_HEADER,
            Self::BigFiles => ids::SETTINGS_BIG_FILES_HEADER,
            Self::SameMusic => ids::SETTINGS_SAME_MUSIC_HEADER,
            Self::TemporaryFiles => ids::SETTINGS_TEMPORARY_FILES_HEADER,
            Self::BrokenFiles => ids::SETTINGS_BROKEN_FILES_HEADER,
            Self::SimilarVideos => ids::SETTINGS_SIMILAR_VIDEOS_HEADER,
            Self::DiskUsage | Self::FileSearch => ids::SETTINGS_DISK_USAGE_HEADER,
            Self::BadNames => ids::SETTINGS_BAD_NAMES_HEADER,
            Self::EmptyFolders | Self::EmptyFiles | Self::BadExtensions | Self::ExifRemover => return self.name(),
        })
    }

    /// The part of every node key that belongs to this tool.
    pub const fn slug(self) -> &'static str {
        match self {
            Self::DuplicateFiles => "duplicates",
            Self::EmptyFolders => "empty-folders",
            Self::EmptyFiles => "empty-files",
            Self::BigFiles => "big-files",
            Self::TemporaryFiles => "temporary-files",
            Self::SimilarImages => "similar-images",
            Self::BrokenFiles => "broken-files",
            Self::BadExtensions => "bad-extensions",
            Self::BadNames => "bad-names",
            Self::SimilarVideos => "similar-videos",
            Self::SameMusic => "same-music",
            Self::ExifRemover => "exif-remover",
            Self::DiskUsage => "disk-usage",
            Self::FileSearch => "file-search",
        }
    }

    /// The action that repairs a checked file instead of deleting it.
    pub const fn fix(self) -> Option<Fix> {
        match self {
            Self::BadExtensions => Some(Fix::Extension),
            Self::BadNames => Some(Fix::Name),
            Self::ExifRemover => Some(Fix::ExifTags),
            _ => None,
        }
    }

    /// Files of a group differ in size, so the sheet offers the selection by size.
    pub const fn compares_sizes(self) -> bool {
        matches!(self, Self::SimilarImages | Self::SimilarVideos | Self::SameMusic)
    }

    /// The path is one line and the extra line is under it in full (the other tools wrap the path).
    pub const fn extra_below(self) -> bool {
        matches!(
            self,
            Self::BrokenFiles | Self::BadExtensions | Self::BadNames | Self::SimilarVideos
        )
    }

    pub const fn compares_resolutions(self) -> bool {
        matches!(self, Self::SimilarImages)
    }

    /// Results come in groups of equal files, each under a header row.
    pub const fn grouped(self) -> bool {
        matches!(
            self,
            Self::DuplicateFiles | Self::SimilarImages | Self::SimilarVideos | Self::SameMusic
        )
    }
}

/// What the fix action does to a checked file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fix {
    /// Give the file its proper extension.
    Extension,
    /// Give the file its proposed name.
    Name,
    /// Remove the EXIF tags.
    ExifTags,
}

/// One line of a result list: a file, or the header of a group.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub header: bool,
    /// The whole path, what is deleted; empty in a header.
    pub path: String,
    pub title: String,
    pub detail: String,
    /// A second muted line under the path: what the tool found about the file (the error, the proper name).
    pub extra: String,
    /// What the tool's fix action needs: the new file name, or the proper extension; empty when there is none.
    pub fix: String,
    /// Bytes, for the selection by size; 0 when the tool does not know it.
    pub size: u64,
    /// The tool knows the size, so the row shows it even when it is 0 B.
    pub sized: bool,
    /// Width times height, for the selection by resolution; 0 when unknown.
    pub pixels: u64,
    /// A directory of the disk usage tool: a tap goes into it.
    pub dir: bool,
    /// The row is a folder that a deletion takes with everything in it (file search).
    pub folder: bool,
    /// The share of the shown directory, in thousandths (the disk usage tool).
    pub share: u32,
    /// The file of a referenced folder: kept as the original of its group, never checked or deleted.
    pub reference: bool,
    /// The file type of an entry of the disk usage tool.
    pub category: FileCategory,
    /// An entry of the disk usage tool that could not be read: it has no menu and a tap does nothing.
    pub inert: bool,
}

impl Row {
    pub fn header(title: impl Into<String>) -> Self {
        Self {
            header: true,
            path: String::new(),
            title: title.into(),
            detail: String::new(),
            extra: String::new(),
            fix: String::new(),
            size: 0,
            sized: false,
            pixels: 0,
            dir: false,
            folder: false,
            share: 0,
            reference: false,
            category: FileCategory::Other,
            inert: false,
        }
    }

    pub fn file(path: String, title: String, detail: String) -> Self {
        Self {
            header: false,
            path,
            title,
            detail,
            extra: String::new(),
            fix: String::new(),
            size: 0,
            sized: false,
            pixels: 0,
            dir: false,
            folder: false,
            share: 0,
            reference: false,
            category: FileCategory::Other,
            inert: false,
        }
    }

    pub const fn with_category(mut self, category: FileCategory) -> Self {
        self.category = category;
        self
    }

    pub const fn with_reference(mut self) -> Self {
        self.reference = true;
        self
    }

    /// A file the user may check: not a header, not the original of a referenced folder.
    pub const fn selectable(&self) -> bool {
        !self.header && !self.reference
    }

    pub const fn with_folder(mut self, folder: bool) -> Self {
        self.folder = folder;
        self
    }

    pub const fn with_size(mut self, size: u64) -> Self {
        self.size = size;
        self.sized = true;
        self
    }

    pub const fn with_pixels(mut self, width: u32, height: u32) -> Self {
        self.pixels = width as u64 * height as u64;
        self
    }

    pub fn with_extra(mut self, extra: impl Into<String>) -> Self {
        self.extra = extra.into();
        self
    }

    pub fn with_fix(mut self, fix: impl Into<String>) -> Self {
        self.fix = fix.into();
        self
    }
}
