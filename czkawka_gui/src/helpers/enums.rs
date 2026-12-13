// ...new file: enums.rs...
use czkawka_core::tools::{
    bad_extensions::BadExtensions, big_file::BigFile, broken_files::BrokenFiles, duplicate::DuplicateFinder,
    empty_files::EmptyFiles, empty_folder::EmptyFolder, invalid_symlinks::InvalidSymlinks, same_music::SameMusic,
    similar_images::SimilarImages, similar_videos::SimilarVideos, temporary::Temporary,
};

#[derive(Eq, PartialEq, Copy, Clone, Debug)]
pub enum PopoverTypes {
    All,
    Size,
    Reverse,
    Custom,
    Date,
    PathLength,
}

#[derive(Eq, PartialEq, Copy, Clone, Hash, Debug)]
pub enum BottomButtonsEnum {
    Search,
    Select,
    Delete,
    Save,
    Symlink,
    Hardlink,
    Move,
    Compare,
    Sort,
}

pub enum Message {
    Duplicates(DuplicateFinder),
    EmptyFolders(EmptyFolder),
    EmptyFiles(EmptyFiles),
    BigFiles(BigFile),
    Temporary(Temporary),
    SimilarImages(SimilarImages),
    SimilarVideos(SimilarVideos),
    SameMusic(SameMusic),
    InvalidSymlinks(InvalidSymlinks),
    BrokenFiles(BrokenFiles),
    BadExtensions(BadExtensions),
}

impl Message {
    pub(crate) fn get_message_type(&self) -> crate::notebook_enums::NotebookMainEnum {
        match self {
            Self::Duplicates(_) => crate::notebook_enums::NotebookMainEnum::Duplicate,
            Self::EmptyFolders(_) => crate::notebook_enums::NotebookMainEnum::EmptyDirectories,
            Self::EmptyFiles(_) => crate::notebook_enums::NotebookMainEnum::EmptyFiles,
            Self::BigFiles(_) => crate::notebook_enums::NotebookMainEnum::BigFiles,
            Self::Temporary(_) => crate::notebook_enums::NotebookMainEnum::Temporary,
            Self::SimilarImages(_) => crate::notebook_enums::NotebookMainEnum::SimilarImages,
            Self::SimilarVideos(_) => crate::notebook_enums::NotebookMainEnum::SimilarVideos,
            Self::SameMusic(_) => crate::notebook_enums::NotebookMainEnum::SameMusic,
            Self::InvalidSymlinks(_) => crate::notebook_enums::NotebookMainEnum::Symlinks,
            Self::BrokenFiles(_) => crate::notebook_enums::NotebookMainEnum::BrokenFiles,
            Self::BadExtensions(_) => crate::notebook_enums::NotebookMainEnum::BadExtensions,
        }
    }
}

#[derive(Clone, Copy)]
pub enum ColumnsDuplicates {
    // Columns for duplicate treeview
    ActivatableSelectButton = 0,
    SelectionButton,
    Size,
    SizeAsBytes,
    Name,
    Path,
    Modification,
    ModificationAsSecs,
    Color,
    IsHeader,
    TextColor,
}

#[derive(Clone, Copy)]
pub enum ColumnsEmptyFolders {
    // Columns for empty folder treeview
    SelectionButton = 0,
    Name,
    Path,
    Modification,
    ModificationAsSecs,
}

#[derive(Clone, Copy)]
pub enum ColumnsIncludedDirectory {
    // Columns for Included Paths in upper Notebook
    Path = 0,
    ReferenceButton,
}

#[derive(Clone, Copy)]
pub enum ColumnsExcludedDirectory {
    // Columns for Excluded Paths in upper Notebook
    Path = 0,
}

#[derive(Clone, Copy)]
pub enum ColumnsBigFiles {
    SelectionButton = 0,
    Size,
    Name,
    Path,
    Modification,
    SizeAsBytes,
    ModificationAsSecs,
}

#[derive(Clone, Copy)]
pub enum ColumnsEmptyFiles {
    SelectionButton = 0,
    Name,
    Path,
    Modification,
    ModificationAsSecs,
}

#[derive(Clone, Copy)]
pub enum ColumnsTemporaryFiles {
    SelectionButton = 0,
    Name,
    Path,
    Modification,
    ModificationAsSecs,
}

#[derive(Clone, Copy)]
pub enum ColumnsSimilarImages {
    ActivatableSelectButton = 0,
    SelectionButton,
    Similarity,
    Size,
    SizeAsBytes,
    Dimensions,
    Name,
    Path,
    Modification,
    ModificationAsSecs,
    Color,
    IsHeader,
    TextColor,
}

#[derive(Clone, Copy)]
pub enum ColumnsSimilarVideos {
    ActivatableSelectButton = 0,
    SelectionButton,
    Size,
    SizeAsBytes,
    Fps,
    Codec,
    Bitrate,
    Dimensions,
    Duration,
    Name,
    Path,
    Modification,
    ModificationAsSecs,
    Color,
    IsHeader,
    TextColor,
}

#[derive(Clone, Copy)]
pub enum ColumnsSameMusic {
    ActivatableSelectButton = 0,
    SelectionButton,
    Size,
    SizeAsBytes,
    Name,
    Path,
    Title,
    Artist,
    Year,
    Bitrate,
    BitrateAsNumber,
    Length,
    Genre,
    Modification,
    ModificationAsSecs,
    Color,
    IsHeader,
    TextColor,
}

#[derive(Clone, Copy)]
pub enum ColumnsInvalidSymlinks {
    SelectionButton = 0,
    Name,
    Path,
    DestinationPath,
    TypeOfError,
    Modification,
    ModificationAsSecs,
}

#[derive(Clone, Copy)]
pub enum ColumnsBrokenFiles {
    SelectionButton = 0,
    Name,
    Path,
    ErrorType,
    Modification,
    ModificationAsSecs,
}

#[derive(Clone, Copy)]
pub enum ColumnsBadExtensions {
    SelectionButton = 0,
    Name,
    Path,
    CurrentExtension,
    ValidExtensions,
    Modification,
    ModificationAsSecs,
}
