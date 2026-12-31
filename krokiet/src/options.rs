//! Every option of the settings and the tool settings as a type: the checkboxes as [`Switch`] (made of the options
//! of each section) and the combo boxes as [`Combo`]. The view, the state and the defaults all name an option by its
//! variant, so a renamed or mistyped option is a compile error, not a checkbox that quietly stops working.

use crate::data::Tool;

zelazo::ir::named_enum! {
    /// The checkboxes of the General section, named by their labels.
    pub enum General: "general option" {
        DarkTheme => "Dark theme",
        ShowOnlyIcons => "Show only icons",
        LoadWindowSize => "Load windows size at startup",
        LoadTabSizes => "Load tabs sizes at startup",
        FillColumnWidths => "Columns fill the window (off - fixed widths with scrolling)",
        ManualScale => "Use manual application scale",
        ShowNotification => "Show notification when scan completes",
    }
}

zelazo::ir::named_enum! {
    /// The checkboxes at the end of the Search section.
    pub enum Search: "search option" {
        Recursive => "Recursive search",
        UseCache => "Use cache",
        JsonCache => "Also save cache as JSON file",
        OtherFilesystems => "Ignore other filesystems (only Linux)",
        HideHardLinks => "Hide hard links",
        DeleteOutdated => "Delete automatically outdated cache entries",
    }
}

zelazo::ir::named_enum! {
    /// The rows of "Select Popup Options": what a selection compares.
    pub enum Selector: "selector" {
        Size => "Size",
        Date => "Modification Date",
        Resolution => "Resolution",
        Path => "Path",
    }
}

/// The four columns of a selector's row: keep one or keep all but one, by either end of the comparison.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Pick {
    First,
    Second,
    ExceptFirst,
    ExceptSecond,
}

impl Pick {
    pub const ALL: [Self; 4] = [Self::First, Self::Second, Self::ExceptFirst, Self::ExceptSecond];
}

impl Selector {
    pub fn label(self, pick: Pick) -> &'static str {
        let labels = match self {
            Self::Size | Self::Resolution => ["One smallest", "One biggest", "Except smallest", "Except biggest"],
            Self::Date => ["One oldest", "One newest", "Except oldest", "Except newest"],
            Self::Path => ["Shortest", "Longest", "Except shortest", "Except longest"],
        };
        let index = Pick::ALL.iter().position(|candidate| *candidate == pick).unwrap_or(0);
        labels.get(index).copied().unwrap_or("")
    }
}

/// The checkboxes of the Tools section besides the visible tools; the text is the path the original's ids use.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ToolOption {
    DuplicatePreview,
    UsePrehash,
    ImagesPreview,
    VideosPreview,
    GenerateThumbnails,
    GenerateGrid,
    ClearUnusedThumbnails,
}

impl ToolOption {
    pub const ALL: [Self; 7] = [
        Self::DuplicatePreview,
        Self::UsePrehash,
        Self::ImagesPreview,
        Self::VideosPreview,
        Self::GenerateThumbnails,
        Self::GenerateGrid,
        Self::ClearUnusedThumbnails,
    ];

    fn path(self) -> &'static str {
        match self {
            Self::DuplicatePreview => "Duplicate Files/Image preview",
            Self::UsePrehash => "Use prehash",
            Self::ImagesPreview => "Similar Images tool/Image preview",
            Self::VideosPreview => "Similar Videos tool/Image preview",
            Self::GenerateThumbnails => "Generate thumbnails",
            Self::GenerateGrid => "Generate thumbnail grid instead of single image",
            Self::ClearUnusedThumbnails => "Delete unused video thumbnails older than 7 days at app startup",
        }
    }
}

zelazo::ir::named_enum! {
    /// The checkboxes of the tool settings popup, with Krokiet's English texts.
    pub enum SubCheck: "tool option" {
        CaseSensitive => "Case Sensitive(only name modes)",
        IgnoreSameSize => "Ignore images with same size",
        IgnoreSameResolution => "Ignore images with same resolution",
        VideoAudio => "Compare by audio fingerprint",
        CropDetect => "Letterbox crop detect",
        IgnoreSameVideoSize => "Ignore videos with same size",
        IgnoreSameVideoResolution => "Ignore videos with same resolution",
        ApproximateTags => "Approximate Tag Comparison",
        Title => "Title",
        Artist => "Artist",
        Bitrate => "Bitrate",
        Genre => "Genre",
        Year => "Year",
        Length => "Length",
        SimilarTitles => "Compare within groups of similar titles",
        NullBytes => "Files filled with null bytes",
        NonPrintable => "Files filled with non-printable characters",
        Audio => "Audio",
        Pdf => "Pdf",
        Archive => "Archive",
        Image => "Image",
        VideoProbe => "Video (structure)",
        VideoDecode => "Video (full decode)",
        Font => "Font",
        Markup => "Markup (JSON/XML/TOML)",
        Repairable => "Check beforehand whether a supported file is probably repairable",
        OnlyRepairable => "Only include fixable files in results",
        UppercaseExtension => "Uppercase extension",
        Emoji => "Emoji in name",
        Spaces => "Leading/trailing spaces",
        NonAscii => "Non-ASCII chars",
        LimitedCharset => "Limited charset",
        DuplicatedChars => "Duplicated chars",
    }
}

/// The checkboxes of the confirmations of Move, Clean and Optimize.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DialogOption {
    Copy,
    PreserveFolders,
    RenameOnConflict,
    CleanOverwrite,
    FailIfBigger,
    OptimizeOverwrite,
    LimitSize,
    LimitFps,
    CropReencode,
    RepairReplaceOriginal,
}

impl DialogOption {
    pub const ALL: [Self; 10] = [
        Self::Copy,
        Self::PreserveFolders,
        Self::RenameOnConflict,
        Self::CleanOverwrite,
        Self::FailIfBigger,
        Self::OptimizeOverwrite,
        Self::LimitSize,
        Self::LimitFps,
        Self::CropReencode,
        Self::RepairReplaceOriginal,
    ];
    pub const MOVE: [Self; 3] = [Self::Copy, Self::PreserveFolders, Self::RenameOnConflict];
    pub const CLEAN: [Self; 1] = [Self::CleanOverwrite];
    pub const REPAIR: [Self; 1] = [Self::RepairReplaceOriginal];
    pub const OPTIMIZE: [Self; 4] = [
        Self::FailIfBigger,
        Self::OptimizeOverwrite,
        Self::LimitSize,
        Self::LimitFps,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Copy => "Copy files instead of moving",
            Self::PreserveFolders => "Preserve folder structure",
            Self::RenameOnConflict => "Rename on conflict (instead of skipping)",
            Self::CleanOverwrite | Self::OptimizeOverwrite => "Overwrite files",
            Self::FailIfBigger => "Fail if optimized file is bigger",
            Self::LimitSize => "Limit video size",
            Self::LimitFps => "Limit video fps",
            Self::CropReencode => "Re-encode video",
            Self::RepairReplaceOriginal => "Replace the original (it goes to the trash)",
        }
    }

    /// Unique among the options, for keys: two of them say "Overwrite files".
    const fn id(self) -> &'static str {
        match self {
            Self::Copy => "copy",
            Self::PreserveFolders => "preserve-folders",
            Self::RenameOnConflict => "rename-on-conflict",
            Self::CleanOverwrite => "clean-overwrite",
            Self::FailIfBigger => "fail-if-bigger",
            Self::OptimizeOverwrite => "optimize-overwrite",
            Self::LimitSize => "limit-size",
            Self::LimitFps => "limit-fps",
            Self::CropReencode => "crop-reencode",
            Self::RepairReplaceOriginal => "repair-replace-original",
        }
    }
}

zelazo::ir::named_enum! {
    /// The text fields of the Search and Tools sections.
    pub enum TextField: "text field" {
        ExcludedItems => "excluded-items",
        AllowedExtensions => "allowed-extensions",
        ExcludedExtensions => "excluded-extensions",
        MinimumSize => "file-size-min",
        MaximumSize => "file-size-max",
        HashMinimum => "hash-minimum",
        PrehashMinimum => "prehash-minimum",
        BigFilesCount => "big-files-count",
        ImagesMaxDifference => "images-max-difference",
        VideoSkip => "video-skip",
        VideoHashDuration => "video-hash-duration",
        VideoWindowCount => "video-window-count",
        VideoMaxDifference => "video-max-difference",
        VideoDurationTolerance => "video-duration-tolerance",
        MusicMaxDifference => "music-max-difference",
        MusicMinFragment => "music-min-fragment",
        TemporaryExtensions => "temporary-extensions",
        BadNamesAllowed => "bad-names-allowed",
        BlackThreshold => "black-threshold",
        BlackBarPercentage => "black-bar-percentage",
        MaxSamples => "max-samples",
        MinCropSize => "min-crop-size",
        Threads => "threads",
        VideoQuality => "video-quality",
        ThumbnailPosition => "thumbnail-position",
        ThumbnailTiles => "thumbnail-tiles",
        ExifIgnoredTags => "exif-ignored-tags",
        VideoMinMatchingWindows => "video-min-matching-windows",
        VideoSubclipMinMatch => "video-subclip-min-match",
        AudioSimilarityPercent => "audio-similarity-percent",
        AudioMaxDifference => "audio-max-difference",
        AudioLengthRatio => "audio-length-ratio",
        AudioMinDuration => "audio-min-duration",
        OptimizeMaxWidth => "optimize-max-width",
        OptimizeMaxHeight => "optimize-max-height",
        OptimizeMaxFps => "optimize-max-fps",
        NoiseStrength => "noise-strength",
        ExcludedCodecs => "excluded-codecs",
        RepairMaxSize => "repair-max-size",
        RepairTime => "repair-time",
        RepairOutputDir => "repair-output-dir",
        RepairReference => "repair-reference",
        ReferenceProfilesLimit => "reference-profiles-limit",
    }
}

impl TextField {
    /// What a fresh Krokiet has in the field.
    pub fn default_text(self) -> String {
        match self {
            Self::ExcludedCodecs => "h265,hevc,av1,vp9".to_owned(),
            Self::ExcludedItems => czkawka_core::common::items::DEFAULT_EXCLUDED_ITEMS.to_owned(),
            Self::AllowedExtensions | Self::ExcludedExtensions | Self::RepairOutputDir | Self::RepairReference => {
                String::new()
            }
            Self::MinimumSize => "16".to_owned(),
            Self::MaximumSize => i64::MAX.to_string(),
            Self::HashMinimum | Self::PrehashMinimum => "256".to_owned(),
            Self::BigFilesCount => "50".to_owned(),
            Self::VideoWindowCount | Self::MusicMinFragment | Self::NoiseStrength => "5".to_owned(),
            Self::VideoSkip | Self::VideoMaxDifference => "15".to_owned(),
            Self::ImagesMaxDifference | Self::VideoHashDuration | Self::ThumbnailPosition | Self::AudioMinDuration => {
                "10".to_owned()
            }
            Self::MusicMaxDifference | Self::AudioMaxDifference => "3".to_owned(),
            Self::TemporaryExtensions => czkawka_core::tools::temporary::DEFAULT_TEMP_EXTENSIONS_STR.to_owned(),
            Self::BadNamesAllowed => "_- .".to_owned(),
            Self::VideoDurationTolerance | Self::BlackThreshold | Self::MinCropSize | Self::RepairTime => {
                "20".to_owned()
            }
            Self::BlackBarPercentage => "90".to_owned(),
            Self::MaxSamples | Self::OptimizeMaxFps => "60".to_owned(),
            Self::Threads => "0".to_owned(),
            Self::VideoQuality => "23".to_owned(),
            Self::ThumbnailTiles => "2".to_owned(),
            Self::ExifIgnoredTags => "GPS, Thumbnail".to_owned(),
            Self::VideoMinMatchingWindows => "0.6".to_owned(),
            Self::VideoSubclipMinMatch => "0.5".to_owned(),
            Self::AudioSimilarityPercent => "80".to_owned(),
            Self::AudioLengthRatio => "0.1".to_owned(),
            Self::OptimizeMaxWidth | Self::OptimizeMaxHeight => "1920".to_owned(),
            Self::RepairMaxSize => "4096".to_owned(),
            Self::ReferenceProfilesLimit => {
                czkawka_core::file_fixer::formats::mp4_profile_store::DEFAULT_MAX_PROFILES.to_string()
            }
        }
    }
}

/// One checkbox anywhere in the settings.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Switch {
    General(General),
    Search(Search),
    Select(Selector, Pick),
    Visible(Tool),
    Tools(ToolOption),
    Sub(Tool, SubCheck),
    Dialog(DialogOption),
}

impl Switch {
    /// Krokiet keeps these in the general settings, not in a preset: loading a preset leaves them as they are.
    pub const fn is_general(self) -> bool {
        matches!(self, Self::General(_) | Self::Select(..) | Self::Visible(_))
    }

    /// Every checkbox there is: what a saved file is read against.
    pub fn every() -> Vec<Self> {
        let mut all: Vec<Self> = Vec::new();
        all.extend(General::ALL.iter().map(|option| Self::General(*option)));
        all.extend(Search::ALL.iter().map(|option| Self::Search(*option)));
        for selector in Selector::ALL {
            all.extend(Pick::ALL.iter().map(|pick| Self::Select(*selector, *pick)));
        }
        all.extend(Tool::ALL.iter().map(|tool| Self::Visible(*tool)));
        all.extend(ToolOption::ALL.iter().map(|option| Self::Tools(*option)));
        for tool in Tool::ALL {
            all.extend(SubCheck::ALL.iter().map(|check| Self::Sub(tool, *check)));
        }
        all.extend(DialogOption::ALL.iter().map(|option| Self::Dialog(*option)));
        all
    }

    /// What the checkbox says.
    pub fn label(self) -> &'static str {
        match self {
            Self::General(option) => option.as_str(),
            Self::Search(option) => option.as_str(),
            Self::Select(selector, pick) => selector.label(pick),
            Self::Visible(tool) => tool.name(),
            Self::Tools(option) => option.path().rsplit('/').next().unwrap_or(""),
            Self::Sub(_, option) => option.as_str(),
            Self::Dialog(option) => option.label(),
        }
    }

    /// Where the checkbox is, as text: the source of its node key, so the tree reads the same as before.
    pub fn path(self) -> String {
        match self {
            Self::General(option) => format!("General/{option}"),
            Self::Search(option) => format!("Search/{option}"),
            Self::Select(selector, pick) => format!("Search/{selector}/{}", selector.label(pick)),
            Self::Visible(tool) => format!("Tools/visible/{}", tool.name()),
            Self::Tools(option) => format!("Tools/{}", option.path()),
            Self::Sub(tool, option) => format!("Subsettings/{}/{option}", tool.name()),
            Self::Dialog(option) => format!("Dialog/{}", option.id()),
        }
    }

    /// What a fresh Krokiet has checked, as the screenshots of the original show.
    pub fn defaults() -> Vec<Self> {
        let mut on = vec![
            Self::General(General::DarkTheme),
            Self::General(General::LoadWindowSize),
            Self::General(General::LoadTabSizes),
            Self::General(General::FillColumnWidths),
            Self::Search(Search::Recursive),
            Self::Search(Search::UseCache),
            Self::Search(Search::DeleteOutdated),
            Self::Tools(ToolOption::DuplicatePreview),
            Self::Tools(ToolOption::UsePrehash),
            Self::Tools(ToolOption::ImagesPreview),
            Self::Tools(ToolOption::VideosPreview),
            Self::Tools(ToolOption::ClearUnusedThumbnails),
            Self::Sub(Tool::SimilarVideos, SubCheck::CropDetect),
        ];
        on.extend(Tool::ALL.iter().map(|tool| Self::Visible(*tool)));
        on.extend([SubCheck::Title, SubCheck::Artist].map(|check| Self::Sub(Tool::MusicDuplicates, check)));
        on.extend(
            [
                SubCheck::Audio,
                SubCheck::Pdf,
                SubCheck::Archive,
                SubCheck::Image,
                SubCheck::Font,
                SubCheck::Markup,
            ]
            .map(|check| Self::Sub(Tool::BrokenFiles, check)),
        );
        on.extend(
            [
                SubCheck::UppercaseExtension,
                SubCheck::Emoji,
                SubCheck::Spaces,
                SubCheck::NonAscii,
            ]
            .map(|check| Self::Sub(Tool::BadNames, check)),
        );
        for selector in Selector::ALL {
            on.extend([Pick::ExceptFirst, Pick::ExceptSecond].map(|pick| Self::Select(*selector, pick)));
        }
        on
    }
}

/// A combo box of the settings or the tool settings popup, with its values.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Combo {
    CheckMethod,
    DuplicateHash,
    BigFilesMethod,
    HashSize,
    ResizeAlgorithm,
    ImageHash,
    GeometricInvariance,
    /// Not in Krokiet: how many duplicates the mock's next scan finds, to see how the toolkit copes with many.
    MockResults,
    Preset,
    Language,
    VideoPreset,
    AudioPreset,
    MusicCheckType,
    OptimizerMode,
    CropType,
    VideoCodec,
    ContentDetection,
    FileSearchDetection,
    NoiseReduction,
    /// The scan scope set a tool uses; the list is the sets, so it has no fixed values.
    ToolSet,
    /// The set shown in the Search section.
    ViewedSet,
}

impl Combo {
    pub const ALL: [Self; 21] = [
        Self::CheckMethod,
        Self::DuplicateHash,
        Self::BigFilesMethod,
        Self::HashSize,
        Self::ResizeAlgorithm,
        Self::ImageHash,
        Self::GeometricInvariance,
        Self::MockResults,
        Self::Preset,
        Self::Language,
        Self::VideoPreset,
        Self::AudioPreset,
        Self::MusicCheckType,
        Self::OptimizerMode,
        Self::CropType,
        Self::VideoCodec,
        Self::ContentDetection,
        Self::FileSearchDetection,
        Self::NoiseReduction,
        Self::ToolSet,
        Self::ViewedSet,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Self::CheckMethod => "Check method",
            Self::DuplicateHash | Self::ImageHash => "Hash Type",
            Self::BigFilesMethod => "Method",
            Self::HashSize => "Hash Size",
            Self::ResizeAlgorithm => "Resize Algorithm",
            Self::GeometricInvariance => "Geometric invariance",
            Self::MockResults => "Mock results",
            Self::Preset => "Current preset",
            Self::VideoPreset | Self::AudioPreset => "Quick preset",
            Self::MusicCheckType => "Audio check type",
            Self::OptimizerMode => "Mode",
            Self::VideoCodec => "Video codec",
            Self::ContentDetection | Self::FileSearchDetection => "File type detection",
            Self::NoiseReduction => "Noise Reduction",
            Self::CropType => "Crop Type",
            Self::Language => "Language",
            Self::ToolSet | Self::ViewedSet => "Scan scope set",
        }
    }

    /// The value a fresh Krokiet shows: the first one, but Transcode for the optimizer's mode.
    pub const fn default_index(self) -> usize {
        match self {
            Self::OptimizerMode | Self::ContentDetection | Self::HashSize => 1,
            _ => 0,
        }
    }

    pub fn values(self) -> &'static [&'static str] {
        match self {
            Self::CheckMethod => &["Hash", "Size", "Name", "Size and Name"],
            Self::DuplicateHash => &["Blake3", "CRC32", "XXH3"],
            Self::BigFilesMethod => &["The Biggest", "The Smallest"],
            Self::HashSize => &["8", "16", "32", "64"],
            Self::ResizeAlgorithm => &["Lanczos3", "Gaussian", "CatmullRom", "Triangle", "Nearest"],
            Self::ImageHash => &[
                "Mean",
                "Gradient",
                "BlockHash",
                "VertGradient",
                "DoubleGradient",
                "Median",
            ],
            Self::GeometricInvariance => &["Off", "Mirror + Flip", "Mirror + Flip + Rotate 90"],
            Self::MockResults => &["Sample", "100 000", "1 000 000"],
            Self::VideoPreset => &["Custom", "Near-identical", "Similar", "Movies (long skip)"],
            Self::AudioPreset => &["Custom", "Identical videos", "Clip in longer video", "Similar content"],
            Self::MusicCheckType => &["Tags", "Fingerprint"],
            Self::OptimizerMode => &["Crop", "Transcode"],
            Self::VideoCodec => &["HEVC/H265", "H264", "VP9", "AV1"],
            Self::ContentDetection | Self::FileSearchDetection => {
                &["Extension only", "Content of large files", "Content of all files"]
            }
            Self::NoiseReduction => &["None", "hqdn3d (fast)"],
            Self::CropType => &["Black Bars", "Static Content"],
            Self::ToolSet | Self::ViewedSet => &[],
            Self::Preset => &[
                "Preset 1",
                "Preset 2",
                "Preset 3",
                "Preset 4",
                "Preset 5",
                "Preset 6",
                "Preset 7",
                "Preset 8",
                "Preset 9",
                "Preset 10",
                "CLI Folders",
            ],
            Self::Language => &[
                "English",
                "Polski (Polish)",
                "Français (French)",
                "Italiano (Italian)",
                "Русский (Russian)",
                "український (Ukrainian)",
                "한국어 (Korean)",
                "Česky (Czech)",
                "Deutsch (German)",
                "日本語 (Japanese)",
                "Português (Portuguese)",
                "Português Brasileiro (Brazilian Portuguese)",
                "简体中文 (Simplified Chinese)",
                "繁體中文 (Traditional Chinese)",
                "Español (Spanish)",
                "Norsk (Norwegian)",
                "Svenska (Swedish)",
                "العربية (Arabic)",
                "Български (Bulgarian)",
                "Ελληνικά (Greek)",
                "Nederlands (Dutch)",
                "Română (Romanian)",
                "Türkçe (Turkish)",
                "فارسی (Persian)",
                "हिंदी (Hindi)",
                "Bahasa Indonesia (Indonesian)",
                "Tiếng Việt (Vietnamese)",
            ],
        }
    }
}

/// How many duplicates a scan finds for each value of [`Combo::MockResults`]: 0 is the small sample.
pub const MOCK_COUNTS: [usize; 3] = [0, 100_000, 1_000_000];
