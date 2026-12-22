//! The tools of Krokiet and made-up results for each: the mock stands in for `czkawka_core`, so every list looks as
//! after a scan of a small home directory, the same on every run.

use std::borrow::Cow;

pub const SIZE: f32 = 95.0;
pub const NAME: f32 = 100.0;
pub const PATH: f32 = 350.0;
pub const MODIFIED: f32 = 160.0;
pub use crate::widgets::table::CHECK;

zelazo::ir::named_enum! {
    /// The columns of the result lists, named by their titles.
    pub enum Column: "column" {
        Size => "Size",
        FileName => "File Name",
        Path => "Path",
        ModificationDate => "Modification Date",
        FolderName => "Folder Name",
        Similarity => "Similarity",
        Dimensions => "Dimensions",
        Duration => "Duration",
        Bitrate => "Bitrate",
        Fps => "FPS",
        Codec => "Codec",
        Title => "Title",
        Artist => "Artist",
        Year => "Year",
        Length => "Length",
        Genre => "Genre",
        SymlinkName => "Symlink Name",
        SymlinkFolder => "Symlink Folder",
        DestinationPath => "Destination Path",
        ErrorType => "Type of Error",
        CurrentExtension => "Current Extension",
        ProperExtension => "Proper Extension",
        NewName => "New Name",
        ExifTags => "EXIF Tags",
        NewDimensions => "New Dimensions",
        Category => "Category",
        Repairable => "Repairable",
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Tool {
    DuplicateFiles,
    EmptyFolders,
    BigFiles,
    EmptyFiles,
    TemporaryFiles,
    SimilarImages,
    SimilarVideos,
    MusicDuplicates,
    InvalidSymlinks,
    BrokenFiles,
    BadExtensions,
    BadNames,
    ExifRemover,
    VideoOptimizer,
    DiskUsage,
    FileSearch,
}

impl Tool {
    /// In the order of the list on the left.
    pub const ALL: [Self; 16] = [
        Self::DuplicateFiles,
        Self::EmptyFolders,
        Self::BigFiles,
        Self::EmptyFiles,
        Self::TemporaryFiles,
        Self::SimilarImages,
        Self::SimilarVideos,
        Self::MusicDuplicates,
        Self::InvalidSymlinks,
        Self::BrokenFiles,
        Self::BadExtensions,
        Self::BadNames,
        Self::ExifRemover,
        Self::VideoOptimizer,
        Self::DiskUsage,
        Self::FileSearch,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::DuplicateFiles => "Duplicate Files",
            Self::EmptyFolders => "Empty Folders",
            Self::BigFiles => "Big Files",
            Self::EmptyFiles => "Empty Files",
            Self::TemporaryFiles => "Temporary Files",
            Self::SimilarImages => "Similar Images",
            Self::SimilarVideos => "Similar Videos",
            Self::MusicDuplicates => "Music Duplicates",
            Self::InvalidSymlinks => "Invalid Symlinks",
            Self::BrokenFiles => "Broken Files",
            Self::BadExtensions => "Bad Extensions",
            Self::BadNames => "Bad Names",
            Self::ExifRemover => "Exif Remover",
            Self::VideoOptimizer => "Video Optimizer",
            Self::DiskUsage => "Disk Usage",
            Self::FileSearch => "File Search",
        }
    }

    pub fn key(self) -> String {
        self.name().to_lowercase().replace(' ', "_")
    }

    /// Results come in groups (an original and its copies) with a header row above each.
    pub fn has_groups(self) -> bool {
        matches!(
            self,
            Self::DuplicateFiles | Self::SimilarImages | Self::SimilarVideos | Self::MusicDuplicates
        )
    }

    /// The title of a column of this tool: File Search names three of them differently.
    pub fn column_title(self, column: Column) -> &'static str {
        match (self, column) {
            (Self::FileSearch, Column::Category) => "Type",
            (Self::FileSearch, Column::FileName) => "Name",
            (Self::FileSearch, Column::Path) => "Folder",
            (Self::FileSearch, Column::ModificationDate) => "Modified",
            _ => column.as_str(),
        }
    }

    /// The columns (the checkbox column is 0) whose width is fixed in Krokiet until unlocked: sizes and dates.
    pub const fn default_locked(self) -> &'static [usize] {
        match self {
            Self::DuplicateFiles | Self::BigFiles | Self::EmptyFiles | Self::TemporaryFiles => &[1, 4],
            Self::EmptyFolders => &[3],
            Self::SimilarImages => &[6],
            Self::SimilarVideos | Self::VideoOptimizer => &[1, 9],
            Self::MusicDuplicates => &[1, 10],
            Self::InvalidSymlinks => &[4],
            Self::BrokenFiles => &[4, 5],
            Self::FileSearch => &[1, 4, 5],
            Self::ExifRemover => &[1, 5],
            Self::BadExtensions | Self::BadNames | Self::DiskUsage => &[],
        }
    }

    /// Column titles and widths after the selection column, as in Krokiet's settings.
    pub fn columns(self) -> Vec<(Column, f32)> {
        match self {
            Self::DuplicateFiles | Self::BigFiles | Self::TemporaryFiles | Self::EmptyFiles => vec![
                (Column::Size, SIZE),
                (Column::FileName, NAME),
                (Column::Path, PATH),
                (Column::ModificationDate, MODIFIED),
            ],
            Self::EmptyFolders => vec![
                (Column::FolderName, NAME),
                (Column::Path, PATH),
                (Column::ModificationDate, MODIFIED),
            ],
            Self::SimilarImages => vec![
                (Column::Similarity, 80.0),
                (Column::Size, 80.0),
                (Column::Dimensions, 80.0),
                (Column::FileName, NAME),
                (Column::Path, PATH),
                (Column::ModificationDate, MODIFIED),
            ],
            Self::SimilarVideos => vec![
                (Column::Size, SIZE),
                (Column::FileName, NAME),
                (Column::Path, PATH),
                (Column::Dimensions, 80.0),
                (Column::Duration, 80.0),
                (Column::Bitrate, 80.0),
                (Column::Fps, 80.0),
                (Column::Codec, 80.0),
                (Column::ModificationDate, MODIFIED),
            ],
            Self::MusicDuplicates => vec![
                (Column::Size, SIZE),
                (Column::FileName, NAME),
                (Column::Title, 80.0),
                (Column::Artist, 80.0),
                (Column::Year, 80.0),
                (Column::Bitrate, 80.0),
                (Column::Length, 80.0),
                (Column::Genre, 80.0),
                (Column::Path, PATH),
                (Column::ModificationDate, MODIFIED),
            ],
            Self::InvalidSymlinks => vec![
                (Column::SymlinkName, NAME),
                (Column::SymlinkFolder, PATH),
                (Column::DestinationPath, PATH),
                (Column::ModificationDate, MODIFIED),
            ],
            Self::BrokenFiles => vec![
                (Column::FileName, NAME),
                (Column::Path, PATH),
                (Column::ErrorType, 200.0),
                (Column::Repairable, 110.0),
                (Column::Size, SIZE),
                (Column::ModificationDate, MODIFIED),
            ],
            Self::BadExtensions => vec![
                (Column::FileName, NAME),
                (Column::Path, PATH),
                (Column::CurrentExtension, 40.0),
                (Column::ProperExtension, 200.0),
            ],
            Self::BadNames => vec![(Column::FileName, NAME), (Column::NewName, 300.0), (Column::Path, PATH)],
            Self::ExifRemover => vec![
                (Column::Size, SIZE),
                (Column::FileName, NAME),
                (Column::Path, PATH),
                (Column::ExifTags, 300.0),
                (Column::ModificationDate, MODIFIED),
            ],
            Self::VideoOptimizer => vec![
                (Column::Size, SIZE),
                (Column::FileName, NAME),
                (Column::Path, PATH),
                (Column::Codec, 100.0),
                (Column::Dimensions, 120.0),
                (Column::NewDimensions, 160.0),
                (Column::Duration, 90.0),
                (Column::Bitrate, 100.0),
                (Column::ModificationDate, MODIFIED),
            ],
            Self::DiskUsage => Vec::new(),
            Self::FileSearch => vec![
                (Column::Category, 50.0),
                (Column::FileName, NAME),
                (Column::Path, PATH),
                (Column::Size, SIZE),
                (Column::ModificationDate, MODIFIED),
            ],
        }
    }
}

/// The values of a row: written out, or made from the row's number when a million rows would not fit as text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Values {
    Text(Vec<String>),
    /// The n-th duplicate of the large mock: four files to a group.
    Generated(u32),
    /// An entry of File Search: the cells are made from the shared table only when a row is drawn or sorted, so a
    /// filter over a million entries makes a million small rows and no strings.
    Entry(crate::backend::SharedTable, u32),
}

/// One line of a result list: a group header (no values) or a result.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub header: bool,
    pub checked: bool,
    pub selected: bool,
    pub values: Values,
    /// What a few tools keep besides the cells; boxed, so a row of a million is not made of empty room.
    extra: Option<Box<Extra>>,
    /// The exact size of the file, which the size cell only rounds; 0 when the scan did not give one.
    bytes: u64,
}

/// The crop of Video Optimizer's crop mode (the part of the picture to keep) and the hidden value of a row.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Extra {
    crop: Option<Crop>,
    hidden: Hidden,
}

static NO_HIDDEN: Hidden = Hidden::None;

/// What an action needs besides the visible cells, as Krokiet keeps in hidden columns.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Hidden {
    #[default]
    None,
    /// Bad Extensions: the extension the content was detected as.
    ProperExtension(String),
    /// Similar Images: the hash difference, which the translated similarity word in the cell sorts by.
    Difference(u32),
    /// Similar Videos and Video Optimizer: the picture generated for the video, which the preview panel shows.
    Thumbnail(String),
    /// Clean EXIF: the code and group of every tag the scan kept.
    ExifTags(Vec<(u16, String)>),
}

/// What a crop of one video needs besides its path.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Crop {
    pub rectangle: (u32, u32, u32, u32),
    pub static_content: bool,
}

impl Row {
    pub fn hidden(&self) -> &Hidden {
        self.extra.as_ref().map_or(&NO_HIDDEN, |extra| &extra.hidden)
    }

    pub fn crop(&self) -> Option<Crop> {
        self.extra.as_ref().and_then(|extra| extra.crop)
    }

    pub const fn with_bytes(mut self, bytes: u64) -> Self {
        self.bytes = bytes;
        self
    }

    pub const fn bytes(&self) -> u64 {
        self.bytes
    }

    pub fn set_hidden(&mut self, hidden: Hidden) {
        self.extra.get_or_insert_default().hidden = hidden;
    }

    pub fn set_crop(&mut self, crop: Crop) {
        self.extra.get_or_insert_default().crop = Some(crop);
    }

    pub fn from_source(values: Values) -> Self {
        Self {
            header: false,
            checked: false,
            selected: false,
            values,
            extra: None,
            bytes: 0,
        }
    }

    pub fn header() -> Self {
        Self {
            header: true,
            checked: false,
            selected: false,
            values: Values::Text(Vec::new()),
            extra: None,
            bytes: 0,
        }
    }

    /// The row as the header of its group: how Krokiet shows the original of a reference folder.
    pub fn into_header(mut self) -> Self {
        self.header = true;
        self
    }

    /// A header that carries the original of a reference folder, not an empty group separator.
    pub fn is_reference(&self) -> bool {
        self.header && !self.is_empty()
    }

    pub fn from_values(values: Vec<String>) -> Self {
        Self {
            header: false,
            checked: false,
            selected: false,
            values: Values::Text(values),
            extra: None,
            bytes: 0,
        }
    }

    pub(crate) fn of(values: &[&str]) -> Self {
        Self {
            header: false,
            checked: false,
            selected: false,
            values: Values::Text(values.iter().map(|value| (*value).to_owned()).collect()),
            extra: None,
            bytes: 0,
        }
    }

    /// The value of column `index` (after the checkbox), empty past the end or on a header.
    pub fn value(&self, index: usize) -> Cow<'_, str> {
        match &self.values {
            Values::Text(values) => values
                .get(index)
                .map_or(Cow::Borrowed(""), |value| Cow::Borrowed(value)),
            Values::Generated(n) => Cow::Owned(generated(*n, index)),
            Values::Entry(table, entry) => Cow::Owned(crate::file_search::cell(&table.read(), *entry, index)),
        }
    }

    pub fn len(&self) -> usize {
        match &self.values {
            Values::Text(values) => values.len(),
            Values::Generated(_) => 4,
            Values::Entry(..) => Tool::FileSearch.columns().len(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

const GENERATED_NAMES: [&str; 4] = ["IMG_{}.jpg", "report_{}.pdf", "song_{}.mp3", "backup_{}.zip"];

/// Column `column` of the n-th generated duplicate: size, file name, path, date, like a large home directory.
fn generated(n: u32, column: usize) -> String {
    let (group, member) = (n / 4, n % 4);
    match column {
        0 => format!("{}.{:02} KiB", 1 + group * 7919 % 4096, group * 37 % 100),
        1 => GENERATED_NAMES
            .get((group % 4) as usize)
            .copied()
            .unwrap_or("{}")
            .replace("{}", &format!("{group:07}")),
        2 => format!(
            "{HOME}/generated/folder_{:03}/{}",
            group % 997,
            ["a", "b", "c", "d"].get(member as usize).copied().unwrap_or("a")
        ),
        3 => DATE.to_owned(),
        _ => String::new(),
    }
}

/// What the generated duplicates take beyond one file per group, as czkawka reports it.
fn generated_waste(rows: &[Row]) -> String {
    let mut bytes = 0_u64;
    for row in rows {
        if let Values::Generated(n) = row.values
            && n % 4 != 0
        {
            bytes += u64::from(1 + n / 4 * 7919 % 4096) * 1024;
        }
    }
    let gib = bytes as f64 / (1024.0 * 1024.0 * 1024.0);
    format!("{gib:.2} GiB")
}

/// `count` made-up results of `tool`: in groups of four under a header row for the tools that group, flat for the rest,
/// as a large scan would find them.
pub fn many_rows(tool: Tool, count: usize) -> Vec<Row> {
    let grouped = tool.has_groups();
    let mut rows = Vec::with_capacity(count + count / 4 + 1);
    for n in 0..count as u32 {
        if grouped && n % 4 == 0 {
            rows.push(Row::header());
        }
        rows.push(Row {
            header: false,
            checked: false,
            selected: false,
            values: Values::Generated(n),
            extra: None,
            bytes: 0,
        });
    }
    rows
}

/// A made-up home: the mock never looks at the disk, every path it shows is invented.
pub const HOME: &str = "/home/user";
pub use crate::samples::results;

/// When every made-up file was last changed.
pub const DATE: &str = "2026-11-13 16:33:22";

/// What the line under the buttons says after a scan of `tool`.
pub fn summary(tool: Tool, rows: &[Row]) -> String {
    let results = rows.iter().filter(|row| !row.header).count();
    let groups = rows.iter().filter(|row| row.header).count();
    match tool {
        // Every group keeps one file: the rest are the duplicates.
        Tool::DuplicateFiles => {
            let duplicates = results - groups;
            let taking = if rows.iter().any(|row| matches!(row.values, Values::Generated(_))) {
                generated_waste(rows)
            } else {
                "585.94 KiB".to_owned()
            };
            format!("Found {duplicates} duplicate files in {groups} groups taking {taking} in 161ms")
        }
        Tool::BigFiles => format!("Found {results} big files with size 5.68 MiB in 20ms"),
        Tool::EmptyFolders => format!("Found {results} empty folders in 12ms"),
        Tool::EmptyFiles => format!("Found {results} empty files in 20ms"),
        Tool::SimilarImages => format!("Found {results} similar images in {groups} groups in 310ms"),
        Tool::TemporaryFiles => format!("Found {results} temporary files in 9ms"),
        Tool::SimilarVideos => format!("Found {results} similar videos in {groups} groups in 1.4s"),
        Tool::MusicDuplicates => format!("Found {results} similar music files in {groups} groups in 210ms"),
        Tool::InvalidSymlinks => format!("Found {results} invalid symlinks in 11ms"),
        Tool::BrokenFiles => format!("Found {results} broken files in 420ms"),
        Tool::BadExtensions => format!("Found {results} files with invalid extension in 35ms"),
        Tool::BadNames => format!("Found {results} files with bad names in 14ms"),
        Tool::ExifRemover => format!("Found {results} files with EXIF tags in 64ms"),
        Tool::VideoOptimizer => format!("Found {results} videos to optimize in 880ms"),
        Tool::DiskUsage => "Measured 12 files in 20ms, 5.68 MiB in total".to_owned(),
        Tool::FileSearch => format!("Found {results} entries in 5ms"),
    }
}
