//! What the tool settings popup holds for each tool, in the order and with the English texts of Krokiet's
//! The settings button of a tool. A tool without any (Empty Folders, Invalid Symlinks, Bad Extensions) has no button for it.

use crate::{
    data::Tool,
    disk_detail::DetailSlider,
    options::{Combo, SubCheck, TextField},
};

#[derive(Clone, Copy, Debug)]
pub enum Item {
    /// A bold title with a grey note under it.
    Group(&'static str, &'static str),
    /// A plain line above the options it introduces.
    Label(&'static str),
    /// A shorter line above a list of checkboxes.
    SubLabel(&'static str),
    Combo(Combo),
    Check(SubCheck),
    /// A checkbox in a 40 px row, the first of a group of options.
    TallCheck(SubCheck),
    /// A checkbox in a 24 px row, as Krokiet gives the one after the combo boxes of Duplicate Files.
    LooseCheck(SubCheck),
    /// A grey explanation under the option above it.
    Hint(&'static str),
    /// An edit field with its label.
    Number(&'static str, TextField),
    /// A field like [`Item::Number`] with a Reset button that puts the default back.
    Resettable(&'static str, TextField),
    /// A field with a Reset button under the label above it, as the extensions of Temporary Files.
    ResettableField(TextField),
    Slider(SliderSpec),
    /// A slider of the Disk Usage chart.
    Detail(DetailSlider),
}

/// How a slider shows its value in the brackets after it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SliderEnd {
    OfMax,
    Percent,
    Seconds,
    Plain,
    /// The bare number, without brackets.
    Bare,
    /// The value divided by 100, as the length ratio.
    Hundredths,
}

/// A slider over a number of a text field: `scale` is how many slider steps make 1 of the stored number.
#[derive(Clone, Copy, Debug)]
pub struct SliderSpec {
    pub label: &'static str,
    pub field: TextField,
    pub range: (u32, u32),
    pub scale: f64,
    pub end: SliderEnd,
}

impl SliderSpec {
    const fn new(label: &'static str, field: TextField, range: (u32, u32), end: SliderEnd) -> Self {
        Self {
            label,
            field,
            range,
            scale: 1.0,
            end,
        }
    }

    const fn scaled(mut self, scale: f64) -> Self {
        self.scale = scale;
        self
    }

    /// The slider position of a stored number.
    pub fn position(self, stored: f64) -> u32 {
        ((stored * self.scale).round().max(0.0) as u32).clamp(self.range.0, self.range.1)
    }

    /// The text to store for a slider position.
    pub fn stored(self, position: f32) -> String {
        let value = f64::from(position.round()) / self.scale;
        format!("{value}")
    }

    /// The widest text the slider can show: the value box keeps room for it. A ratio has decimals, which the maximum
    /// (1) lacks.
    pub fn widest(self) -> String {
        match self.end {
            SliderEnd::Hundredths => "(0.00)".to_owned(),
            _ => self.shown(self.range.1),
        }
    }

    pub fn shown(self, position: u32) -> String {
        match self.end {
            SliderEnd::OfMax => format!("({position}/{})", self.range.1),
            SliderEnd::Percent => format!("({position}%)"),
            SliderEnd::Seconds => format!("({position}s)"),
            SliderEnd::Plain => format!("({position})"),
            SliderEnd::Bare => position.to_string(),
            SliderEnd::Hundredths => format!("({})", f64::from(position) / 100.0),
        }
    }
}

/// What the popup's contents depend on besides the tool.
#[derive(Clone, Copy, Debug, Default)]
pub struct View {
    /// Video Optimizer is in its crop mode.
    pub crop: bool,
    /// Similar Videos compares the sound.
    pub audio: bool,
    /// The preset of the chosen comparison is Custom, so its sliders show.
    pub custom_preset: bool,
    /// Music Duplicates compares fingerprints, not tags.
    pub fingerprint: bool,
    /// Bad Names checks the charset, so its allowed characters can be edited.
    pub limited_charset: bool,
    /// The built-in test data stands behind the scans, so its own option is offered.
    pub mock: bool,
}

const SCAN_OPTIONS: Item = Item::Group(
    "Scan options",
    "Changing these requires a new scan, because cached data cannot be reused.",
);
const FILTER_OPTIONS: Item = Item::Group(
    "Filter options",
    "Applied to already collected data, so a repeated scan reuses the cache and is fast.",
);

/// The items of a tool's popup; `crop` is the Video Optimizer's mode, which has other options than Transcode.
const DETAIL_HINT: &str = "Applied to the chart immediately. Showing more entries takes longer to draw.";
const DETECTION_HINT: &str = "Files with an unknown extension can be recognized by reading their beginning. Reading only large files is cheap and covers most of the used space; reading all of them is much slower.";

pub fn items(tool: Tool, view: View) -> Vec<Item> {
    let View {
        crop,
        audio,
        custom_preset,
        fingerprint,
        limited_charset,
        mock,
    } = view;
    use Item::{Check, Hint, Label, Number, Resettable, Slider};
    use SliderEnd::{Bare, Hundredths, OfMax, Percent, Plain, Seconds};
    match tool {
        Tool::DuplicateFiles => {
            let mut items = vec![
                Item::Combo(Combo::CheckMethod),
                Item::Combo(Combo::DuplicateHash),
                Item::LooseCheck(SubCheck::CaseSensitive),
            ];
            if mock {
                items.push(Item::Combo(Combo::MockResults));
            }
            items
        }
        Tool::BigFiles => vec![
            Item::Combo(Combo::BigFilesMethod),
            Number("Number of files", TextField::BigFilesCount),
        ],
        Tool::SimilarImages => vec![
            SCAN_OPTIONS,
            Item::Combo(Combo::HashSize),
            Item::Combo(Combo::ResizeAlgorithm),
            Item::Combo(Combo::ImageHash),
            Item::Combo(Combo::GeometricInvariance),
            FILTER_OPTIONS,
            Slider(SliderSpec::new(
                "Max difference",
                TextField::ImagesMaxDifference,
                (0, 40),
                OfMax,
            )),
            Check(SubCheck::IgnoreSameSize),
            Check(SubCheck::IgnoreSameResolution),
        ],
        Tool::SimilarVideos => {
            let mut items = vec![SCAN_OPTIONS, Check(SubCheck::VideoAudio)];
            let comparison = if audio { Combo::AudioPreset } else { Combo::VideoPreset };
            items.push(Item::Combo(comparison));
            if !audio && custom_preset {
                items.extend([
                    Slider(SliderSpec::new(
                        "Skip duration [s]",
                        TextField::VideoSkip,
                        (1, 300),
                        OfMax,
                    )),
                    Slider(SliderSpec::new(
                        "Video hash duration",
                        TextField::VideoHashDuration,
                        (1, 60),
                        OfMax,
                    )),
                    Slider(SliderSpec::new(
                        "Window count",
                        TextField::VideoWindowCount,
                        (1, 20),
                        OfMax,
                    )),
                    Check(SubCheck::CropDetect),
                ]);
            }
            items.push(FILTER_OPTIONS);
            if custom_preset {
                items.extend(if audio {
                    [
                        Slider(SliderSpec::new(
                            "Similarity [%]",
                            TextField::AudioSimilarityPercent,
                            (0, 100),
                            Percent,
                        )),
                        Slider(
                            SliderSpec::new(
                                "Min length ratio (shorter/longer)",
                                TextField::AudioLengthRatio,
                                (0, 100),
                                Hundredths,
                            )
                            .scaled(100.0),
                        ),
                        Slider(SliderSpec::new(
                            "Min file duration [s]",
                            TextField::AudioMinDuration,
                            (0, 600),
                            Seconds,
                        )),
                        Slider(SliderSpec::new(
                            "Max audio difference",
                            TextField::AudioMaxDifference,
                            (0, 10),
                            Plain,
                        )),
                    ]
                } else {
                    [
                        Slider(SliderSpec::new(
                            "Max difference",
                            TextField::VideoMaxDifference,
                            (0, 20),
                            OfMax,
                        )),
                        Slider(SliderSpec::new(
                            "Duration tolerance [%]",
                            TextField::VideoDurationTolerance,
                            (0, 100),
                            Percent,
                        )),
                        Slider(
                            SliderSpec::new(
                                "Min matching windows",
                                TextField::VideoMinMatchingWindows,
                                (20, 100),
                                Percent,
                            )
                            .scaled(100.0),
                        ),
                        Slider(
                            SliderSpec::new("Subclip min match", TextField::VideoSubclipMinMatch, (20, 100), Percent)
                                .scaled(100.0),
                        ),
                    ]
                });
            }
            items.extend([
                Check(SubCheck::IgnoreSameVideoSize),
                Check(SubCheck::IgnoreSameVideoResolution),
            ]);
            items
        }
        Tool::MusicDuplicates => {
            let mut items = vec![SCAN_OPTIONS, Item::Combo(Combo::MusicCheckType), FILTER_OPTIONS];
            if fingerprint {
                items.extend([
                    Item::TallCheck(SubCheck::SimilarTitles),
                    Slider(SliderSpec::new(
                        "Max difference",
                        TextField::MusicMaxDifference,
                        (0, 10),
                        OfMax,
                    )),
                    Slider(SliderSpec::new(
                        "Minimal fragment duration",
                        TextField::MusicMinFragment,
                        (0, 180),
                        Bare,
                    )),
                ]);
            } else {
                items.extend([
                    Item::TallCheck(SubCheck::ApproximateTags),
                    Item::SubLabel("Compared tags:"),
                    Check(SubCheck::Title),
                    Check(SubCheck::Artist),
                    Check(SubCheck::Bitrate),
                    Check(SubCheck::Genre),
                    Check(SubCheck::Year),
                    Item::LooseCheck(SubCheck::Length),
                ]);
            }
            items
        }
        Tool::EmptyFiles => vec![
            Label("Additional file types to find"),
            Check(SubCheck::NullBytes),
            Hint("Also find non-empty files whose entire content consists of null bytes (0x00)."),
            Check(SubCheck::NonPrintable),
            Hint(
                "Also find non-empty files in which every byte is not a visible ASCII character, for example null, \
                 space, tab, new lines and all bytes above 127.",
            ),
        ],
        Tool::TemporaryFiles => vec![
            Item::Label("Extensions:"),
            Item::ResettableField(TextField::TemporaryExtensions),
            Hint(
                "Comma-separated list of extensions/suffixes treated as temporary (e.g. .tmp,.bak,~). Reset restores \
                 the built-in defaults.",
            ),
        ],
        Tool::BrokenFiles => vec![
            Label("Type of files to check"),
            Check(SubCheck::Audio),
            Check(SubCheck::Pdf),
            Check(SubCheck::Archive),
            Check(SubCheck::Image),
            Check(SubCheck::VideoProbe),
            Hint("Quick video check of the container structure (header validation)."),
            Check(SubCheck::VideoDecode),
            Hint(
                "Deep video check that decodes the whole file. Very slow and may detect pedantic errors even if file \
                 plays fine.",
            ),
            Check(SubCheck::Font),
            Check(SubCheck::Markup),
            Check(SubCheck::Repairable),
            Hint(
                "Runs a trial repair on every broken file of a supported format and shows the result in the Repairable \
                 column. It is slower and only an estimate: not every damaged file can be repaired.",
            ),
            Check(SubCheck::OnlyRepairable),
            Hint("Files that are not known to be repairable are left out of the results. Requires the check above."),
            Number(
                "Largest file to try repairing [MB] (0 - no limit)",
                TextField::RepairMaxSize,
            ),
            Number("Time limit per file [s]", TextField::RepairTime),
        ],
        Tool::BadNames => {
            let mut items = vec![
                Label("Filename checks"),
                Check(SubCheck::UppercaseExtension),
                Hint(
                    "Finds files with uppercase letters in extension (e.g., .JPG, .Mp3) and suggests lowercase \
                     version",
                ),
                Check(SubCheck::Emoji),
                Hint("Finds files with emoji characters (😀, 🎉, etc.) in name and suggests removing them"),
                Check(SubCheck::Spaces),
                Hint("Finds files with spaces at the start or end of the name and suggests trimming them"),
                Check(SubCheck::NonAscii),
                Hint(
                    "Finds non-ASCII characters (ą, ć, ñ, etc.) and suggests replacing them with ASCII equivalents \
                     (a, c, n) or removing if no mapping exists",
                ),
                Check(SubCheck::LimitedCharset),
                Hint(
                    "Transliterates non-ASCII chars to ASCII, then finds files containing characters outside \
                     0-9a-zA-Z and user-defined allowed chars",
                ),
            ];
            if limited_charset {
                items.push(Number("Allowed chars", TextField::BadNamesAllowed));
            }
            items.extend([
                Check(SubCheck::DuplicatedChars),
                Hint(
                    "Finds consecutive duplicated non-alphanumeric characters (e.g., \"file---name..txt\") and \
                     suggests removing duplicates",
                ),
            ]);
            items
        }
        Tool::VideoOptimizer if crop => vec![
            Item::Combo(Combo::OptimizerMode),
            Item::Combo(Combo::CropType),
            Resettable("Black Pixel Threshold", TextField::BlackThreshold),
            Hint("Maximum RGB value for each pixel channel to be considered black (0-128). Default: 20"),
            Resettable("Black Bar Min Percentage", TextField::BlackBarPercentage),
            Hint(
                "Minimum percentage of black pixels in a row/column to be considered a black bar (50-100). Default: 90",
            ),
            Resettable("Max Samples", TextField::MaxSamples),
            Hint("Maximum number of frames to analyze per video (5-1000). Default: 60"),
            Resettable("Min Crop Size", TextField::MinCropSize),
            Hint("Minimum pixels to crop on any side (1-1000). Smaller crops are ignored. Default: 20"),
        ],
        Tool::VideoOptimizer => vec![
            Item::Combo(Combo::OptimizerMode),
            Resettable("Excluded codecs", TextField::ExcludedCodecs),
        ],
        Tool::ExifRemover => vec![
            Number("Ignored tags:", TextField::ExifIgnoredTags),
            Hint(
                "Comma-separated list of tags to exclude from scanning (e.g. GPS, Thumbnail). Some tags, such as \
                 ImageWidth in TIFF files, are hidden to prevent breaking the image.",
            ),
        ],
        Tool::DiskUsage | Tool::FileSearch => {
            let detection = if tool == Tool::DiskUsage {
                Combo::ContentDetection
            } else {
                Combo::FileSearchDetection
            };
            let mut items = vec![Item::Combo(detection), Hint(DETECTION_HINT)];
            if tool == Tool::DiskUsage {
                items.extend([
                    Item::Group("Detail", DETAIL_HINT),
                    Item::Detail(DetailSlider::GroupBelow),
                    Item::Detail(DetailSlider::MinItem),
                    Item::Detail(DetailSlider::FolderBlock),
                ]);
            }
            items
        }
        Tool::EmptyFolders | Tool::InvalidSymlinks | Tool::BadExtensions => Vec::new(),
    }
}

/// Whether the tool has a settings popup at all.
pub fn has_settings(tool: Tool) -> bool {
    !items(tool, View::default()).is_empty()
}
