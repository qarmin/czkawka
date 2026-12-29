//! The per-tool options: every one is a choice among a short list, kept as an index and saved under the stable name of
//! the option (the config names), so that reordering a list never remaps a saved choice.

use std::collections::BTreeMap;

use czkawka_core::{
    common::model::{CheckingMethod, HashType},
    re_exported::{FilterType, HashAlg},
    tools::{
        big_file::SearchMode,
        broken_files::CheckedTypes,
        similar_images::{GeometricInvariance, SimilarityPreset},
    },
};
use serde::{Deserialize, Serialize};

use crate::{
    data::Tool,
    i18n::{ids, tr},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Choice {
    DuplicateMethod,
    DuplicateHash,
    Similarity,
    HashSize,
    HashAlg,
    ImageFilter,
    Geometric,
    BigFilesMode,
    BigFilesCount,
    AudioPreset,
    MusicMethod,
    VideoMethod,
    VideoSimilarity,
}

pub const MUSIC_AUDIO_CONTENT: usize = 1;
pub const VIDEO_METHOD_AUDIO: usize = 1;
pub const VIDEO_TOLERANCES: [i32; 3] = [5, 10, 15];
pub const HASH_SIZES: [u8; 4] = [8, 16, 32, 64];
pub const BIG_FILES_COUNTS: [usize; 4] = [10, 100, 1000, 10_000];

/// The values behind the buttons of each `Choice`, in the order of `Choice::options`.
const METHODS: [CheckingMethod; 4] = [
    CheckingMethod::Hash,
    CheckingMethod::Name,
    CheckingMethod::SizeName,
    CheckingMethod::Size,
];
const HASH_TYPES: [HashType; 3] = [HashType::Blake3, HashType::Crc32, HashType::Xxh3];
const PRESETS: [SimilarityPreset; 6] = [
    SimilarityPreset::VeryHigh,
    SimilarityPreset::High,
    SimilarityPreset::Medium,
    SimilarityPreset::Small,
    SimilarityPreset::VerySmall,
    SimilarityPreset::Minimal,
];
const HASH_ALGS: [HashAlg; 6] = [
    HashAlg::Mean,
    HashAlg::Gradient,
    HashAlg::DoubleGradient,
    HashAlg::VertGradient,
    HashAlg::Median,
    HashAlg::Blockhash,
];
const FILTERS: [FilterType; 5] = [
    FilterType::Nearest,
    FilterType::Triangle,
    FilterType::CatmullRom,
    FilterType::Gaussian,
    FilterType::Lanczos3,
];
const GEOMETRIC: [GeometricInvariance; 3] = [
    GeometricInvariance::Off,
    GeometricInvariance::MirrorFlip,
    GeometricInvariance::MirrorFlipRotate90,
];
const SEARCH_MODES: [SearchMode; 2] = [SearchMode::BiggestFiles, SearchMode::SmallestFiles];

impl Choice {
    pub const ALL: [Self; 13] = [
        Self::DuplicateMethod,
        Self::DuplicateHash,
        Self::Similarity,
        Self::HashSize,
        Self::HashAlg,
        Self::ImageFilter,
        Self::Geometric,
        Self::BigFilesMode,
        Self::BigFilesCount,
        Self::AudioPreset,
        Self::MusicMethod,
        Self::VideoMethod,
        Self::VideoSimilarity,
    ];

    pub const fn slug(self) -> &'static str {
        match self {
            Self::DuplicateMethod => "duplicate-method",
            Self::DuplicateHash => "duplicate-hash",
            Self::Similarity => "similarity",
            Self::HashSize => "hash-size",
            Self::HashAlg => "hash-alg",
            Self::ImageFilter => "image-filter",
            Self::Geometric => "geometric",
            Self::BigFilesMode => "big-files-mode",
            Self::BigFilesCount => "big-files-count",
            Self::AudioPreset => "audio-preset",
            Self::MusicMethod => "music-method",
            Self::VideoMethod => "video-method",
            Self::VideoSimilarity => "video-similarity",
        }
    }

    pub fn label(self) -> String {
        tr(match self {
            Self::DuplicateMethod => ids::SETTINGS_CHECK_METHOD,
            Self::DuplicateHash => ids::SETTINGS_HASH_TYPE,
            Self::Similarity => ids::SETTINGS_SIMILARITY_PRESET,
            Self::HashSize => ids::SETTINGS_HASH_SIZE,
            Self::HashAlg => ids::SETTINGS_HASH_ALG,
            Self::ImageFilter => ids::SETTINGS_IMAGE_FILTER,
            Self::Geometric => ids::SETTINGS_GEOMETRIC_INVARIANCE,
            Self::BigFilesMode => ids::SETTINGS_SEARCH_MODE,
            Self::BigFilesCount => ids::SETTINGS_FILE_COUNT,
            Self::AudioPreset => ids::SETTINGS_SIMILAR_VIDEOS_AUDIO_PRESET,
            Self::MusicMethod => ids::SETTINGS_MUSIC_CHECK_METHOD,
            Self::VideoMethod => ids::SETTINGS_SIMILAR_VIDEOS_METHOD,
            Self::VideoSimilarity => ids::SETTINGS_SIMILAR_VIDEOS_SIMILARITY,
        })
    }

    /// The muted line under the title; empty for a choice that has none.
    pub fn detail(self) -> String {
        match self {
            Self::DuplicateHash => tr(ids::SETTINGS_HASH_TYPE_DESC),
            Self::Similarity => tr(ids::SETTINGS_SIMILARITY_DESC),
            Self::HashSize => tr(ids::SETTINGS_HASH_SIZE_DESC),
            Self::AudioPreset => tr(ids::SETTINGS_SIMILAR_VIDEOS_AUDIO_PRESET_DESC),
            Self::VideoSimilarity => tr(ids::SETTINGS_SIMILAR_VIDEOS_SIMILARITY_DESC),
            _ => String::new(),
        }
    }

    /// The stable names of the options, in the order of `options`.
    const fn keys(self) -> &'static [&'static str] {
        match self {
            Self::DuplicateMethod => &["hash", "name", "size_and_name", "size"],
            Self::DuplicateHash => &["blake3", "crc32", "xxh3"],
            Self::Similarity => &["very_high", "high", "medium", "low", "very_low", "minimal"],
            Self::HashSize => &["8", "16", "32", "64"],
            Self::HashAlg => &[
                "mean",
                "gradient",
                "double_gradient",
                "vert_gradient",
                "median",
                "blockhash",
            ],
            Self::ImageFilter => &["nearest", "triangle", "catmull_rom", "gaussian", "lanczos3"],
            Self::Geometric => &["off", "mirror_flip", "mirror_flip_rotate90"],
            Self::BigFilesMode => &["biggest", "smallest"],
            Self::BigFilesCount => &["10", "100", "1000", "10000"],
            Self::AudioPreset => &["identical", "clip_in_longer", "similar"],
            Self::MusicMethod => &["tags", "audio"],
            Self::VideoMethod => &["picture", "audio"],
            Self::VideoSimilarity => &["high", "medium", "low"],
        }
    }

    /// The texts of the buttons; the names of algorithms and numbers are the same in every language.
    pub fn options(self) -> Vec<String> {
        let plain = |names: &[&str]| names.iter().map(|name| (*name).to_owned()).collect();
        let translated = |names: &[&str]| names.iter().map(|id| tr(id)).collect();
        match self {
            Self::DuplicateMethod => translated(&[
                ids::OPTION_CHECK_METHOD_HASH,
                ids::OPTION_CHECK_METHOD_NAME,
                ids::OPTION_CHECK_METHOD_SIZE_AND_NAME,
                ids::OPTION_CHECK_METHOD_SIZE,
            ]),
            Self::DuplicateHash => plain(&["Blake3", "CRC32", "XXH3"]),
            Self::Similarity => translated(&[
                ids::OPTION_SIMILARITY_VERY_HIGH,
                ids::OPTION_SIMILARITY_HIGH,
                ids::OPTION_SIMILARITY_MEDIUM,
                ids::OPTION_SIMILARITY_LOW,
                ids::OPTION_SIMILARITY_VERY_LOW,
                ids::OPTION_SIMILARITY_MINIMAL,
            ]),
            Self::HashSize => plain(&["8", "16", "32", "64"]),
            Self::HashAlg => plain(&["Mean", "Gradient", "D.Grad.", "V.Grad.", "Median", "Blockhash"]),
            Self::ImageFilter => plain(&["Nearest", "Triangle", "CatmullRom", "Gaussian", "Lanczos3"]),
            Self::Geometric => plain(&["Off", "Mirror + Flip", "Mirror + Flip + Rotate 90"]),
            Self::BigFilesMode => translated(&[ids::OPTION_SEARCH_MODE_BIGGEST, ids::OPTION_SEARCH_MODE_SMALLEST]),
            Self::BigFilesCount => plain(&["10", "100", "1000", "10000"]),
            Self::AudioPreset => translated(&[
                ids::OPTION_AUDIO_PRESET_IDENTICAL,
                ids::OPTION_AUDIO_PRESET_CLIP,
                ids::OPTION_AUDIO_PRESET_SIMILAR,
            ]),
            Self::MusicMethod => translated(&[ids::OPTION_MUSIC_METHOD_TAGS, ids::OPTION_MUSIC_METHOD_AUDIO]),
            Self::VideoMethod => translated(&[ids::OPTION_VIDEO_METHOD_PICTURE, ids::OPTION_VIDEO_METHOD_AUDIO]),
            Self::VideoSimilarity => translated(&[
                ids::OPTION_SIMILARITY_HIGH,
                ids::OPTION_SIMILARITY_MEDIUM,
                ids::OPTION_SIMILARITY_LOW,
            ]),
        }
    }

    const fn default_index(self) -> usize {
        match self {
            Self::Similarity => 2,
            Self::HashSize | Self::ImageFilter | Self::AudioPreset | Self::VideoSimilarity => 1,
            Self::BigFilesCount => 3,
            _ => 0,
        }
    }

    /// The tool whose group of the settings the choice belongs to.
    pub const fn tool(self) -> Tool {
        match self {
            Self::DuplicateMethod | Self::DuplicateHash => Tool::DuplicateFiles,
            Self::BigFilesMode | Self::BigFilesCount => Tool::BigFiles,
            Self::AudioPreset | Self::VideoMethod | Self::VideoSimilarity => Tool::SimilarVideos,
            Self::MusicMethod => Tool::SameMusic,
            _ => Tool::SimilarImages,
        }
    }

    const fn slot(self) -> usize {
        self as usize
    }
}

/// The kinds of files the broken files tool opens to look for damage.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BrokenType {
    Audio,
    Pdf,
    Archive,
    Image,
    Font,
    Markup,
}

impl BrokenType {
    pub const ALL: [Self; 6] = [
        Self::Audio,
        Self::Pdf,
        Self::Archive,
        Self::Image,
        Self::Font,
        Self::Markup,
    ];

    pub const fn slug(self) -> &'static str {
        match self {
            Self::Audio => "broken-audio",
            Self::Pdf => "broken-pdf",
            Self::Archive => "broken-archive",
            Self::Image => "broken-image",
            Self::Font => "broken-font",
            Self::Markup => "broken-markup",
        }
    }

    pub fn label(self) -> String {
        tr(match self {
            Self::Audio => ids::SETTINGS_BROKEN_AUDIO,
            Self::Pdf => ids::SETTINGS_BROKEN_PDF,
            Self::Archive => ids::SETTINGS_BROKEN_ARCHIVE,
            Self::Image => ids::SETTINGS_BROKEN_IMAGE,
            Self::Font => ids::SETTINGS_BROKEN_FONT,
            Self::Markup => ids::SETTINGS_BROKEN_MARKUP,
        })
    }

    pub const fn flag(self) -> CheckedTypes {
        match self {
            Self::Audio => CheckedTypes::AUDIO,
            Self::Pdf => CheckedTypes::PDF,
            Self::Archive => CheckedTypes::ARCHIVE,
            Self::Image => CheckedTypes::IMAGE,
            Self::Font => CheckedTypes::FONT,
            Self::Markup => CheckedTypes::MARKUP,
        }
    }

    const fn slot(self) -> usize {
        self as usize
    }
}

/// Which kinds of files the broken files tool checks.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct BrokenTypes([bool; BrokenType::ALL.len()]);

impl Default for BrokenTypes {
    fn default() -> Self {
        Self([true; BrokenType::ALL.len()])
    }
}

impl BrokenTypes {
    pub fn get(self, kind: BrokenType) -> bool {
        self.0.get(kind.slot()).copied().unwrap_or(true)
    }

    pub fn flip(&mut self, kind: BrokenType) {
        if let Some(slot) = self.0.get_mut(kind.slot()) {
            *slot = !*slot;
        }
    }

    pub fn checked(self) -> CheckedTypes {
        BrokenType::ALL
            .into_iter()
            .filter(|kind| self.get(*kind))
            .fold(CheckedTypes::NONE, |all, kind| all | kind.flag())
    }
}

/// The index picked for every `Choice`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Choices([usize; Choice::ALL.len()]);

/// A file of the settings holds either the names of the options or, from older versions, plain indexes.
#[derive(Deserialize)]
#[serde(untagged)]
enum SavedChoices {
    Named(BTreeMap<String, String>),
    Indexes(Vec<usize>),
}

impl Serialize for Choices {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let named: BTreeMap<&str, &str> = Choice::ALL
            .into_iter()
            .map(|choice| {
                (
                    choice.slug(),
                    choice.keys().get(self.get(choice)).copied().unwrap_or_default(),
                )
            })
            .collect();
        named.serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for Choices {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let mut choices = Self::default();
        match SavedChoices::deserialize(deserializer)? {
            SavedChoices::Named(named) => {
                for choice in Choice::ALL {
                    let index = named
                        .get(choice.slug())
                        .and_then(|name| choice.keys().iter().position(|key| key == name));
                    if let Some(index) = index {
                        choices.set(choice, index);
                    }
                }
            }
            SavedChoices::Indexes(indexes) => {
                for (choice, index) in Choice::ALL.into_iter().zip(indexes) {
                    choices.set(choice, index);
                }
            }
        }
        Ok(choices)
    }
}

impl Default for Choices {
    fn default() -> Self {
        Self(Choice::ALL.map(Choice::default_index))
    }
}

impl Choices {
    pub fn get(&self, choice: Choice) -> usize {
        self.0
            .get(choice.slot())
            .copied()
            .unwrap_or_else(|| choice.default_index())
            .min(choice.options().len() - 1)
    }

    fn pick<T: Copy>(&self, choice: Choice, values: &[T], fallback: T) -> T {
        values.get(self.get(choice)).copied().unwrap_or(fallback)
    }

    pub fn duplicate_method(&self) -> CheckingMethod {
        self.pick(Choice::DuplicateMethod, &METHODS, CheckingMethod::Hash)
    }

    pub fn duplicate_hash(&self) -> HashType {
        self.pick(Choice::DuplicateHash, &HASH_TYPES, HashType::Blake3)
    }

    pub fn similarity(&self) -> SimilarityPreset {
        self.pick(Choice::Similarity, &PRESETS, SimilarityPreset::Medium)
    }

    pub fn hash_alg(&self) -> HashAlg {
        self.pick(Choice::HashAlg, &HASH_ALGS, HashAlg::Mean)
    }

    pub fn image_filter(&self) -> FilterType {
        self.pick(Choice::ImageFilter, &FILTERS, FilterType::Triangle)
    }

    pub fn geometric(&self) -> GeometricInvariance {
        self.pick(Choice::Geometric, &GEOMETRIC, GeometricInvariance::Off)
    }

    pub fn big_files_mode(&self) -> SearchMode {
        self.pick(Choice::BigFilesMode, &SEARCH_MODES, SearchMode::BiggestFiles)
    }

    pub fn hash_size(&self) -> u8 {
        self.pick(Choice::HashSize, &HASH_SIZES, 16)
    }

    pub fn big_files_count(&self) -> usize {
        self.pick(Choice::BigFilesCount, &BIG_FILES_COUNTS, 10_000)
    }

    pub fn set(&mut self, choice: Choice, index: usize) {
        if let Some(slot) = self.0.get_mut(choice.slot()) {
            *slot = index.min(choice.options().len() - 1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_in_range_and_set_clamps() {
        let mut choices = Choices::default();
        for choice in Choice::ALL {
            assert!(choices.get(choice) < choice.options().len());
        }
        choices.set(Choice::HashSize, 99);
        assert_eq!(choices.get(Choice::HashSize), HASH_SIZES.len() - 1);
        assert_eq!(Choice::HashSize.options().len(), HASH_SIZES.len());
        assert_eq!(Choice::BigFilesCount.options().len(), BIG_FILES_COUNTS.len());
        assert_eq!(Choice::DuplicateMethod.options().len(), METHODS.len());
        assert_eq!(Choice::DuplicateHash.options().len(), HASH_TYPES.len());
        assert_eq!(Choice::Similarity.options().len(), PRESETS.len());
        assert_eq!(Choice::HashAlg.options().len(), HASH_ALGS.len());
        assert_eq!(Choice::ImageFilter.options().len(), FILTERS.len());
        assert_eq!(Choice::Geometric.options().len(), GEOMETRIC.len());
        assert_eq!(Choice::BigFilesMode.options().len(), SEARCH_MODES.len());
        assert_eq!(Choice::MusicMethod.options().len(), 2);
        assert_eq!(Choice::AudioPreset.options().len(), 3);
        assert_eq!(Choice::VideoMethod.options().len(), 2);
        assert_eq!(Choice::VideoSimilarity.options().len(), VIDEO_TOLERANCES.len());
        for choice in Choice::ALL {
            assert_eq!(choice.keys().len(), choice.options().len(), "{choice:?}");
        }
    }

    #[test]
    fn choices_are_saved_by_name_and_old_indexes_are_still_read() {
        let mut choices = Choices::default();
        choices.set(Choice::DuplicateHash, 2);
        choices.set(Choice::Similarity, 0);
        let text = serde_json::to_string(&choices).unwrap();
        assert!(text.contains(r#""duplicate-hash":"xxh3""#), "{text}");
        assert!(text.contains(r#""similarity":"very_high""#), "{text}");
        assert_eq!(serde_json::from_str::<Choices>(&text).unwrap(), choices);

        let legacy = serde_json::to_string(&Choice::ALL.map(|choice| choices.get(choice))).unwrap();
        assert_eq!(serde_json::from_str::<Choices>(&legacy).unwrap(), choices);

        let unknown = r#"{"duplicate-hash":"sha9","similarity":"high"}"#;
        let read = serde_json::from_str::<Choices>(unknown).unwrap();
        assert_eq!(
            read.get(Choice::DuplicateHash),
            Choices::default().get(Choice::DuplicateHash)
        );
        assert_eq!(read.get(Choice::Similarity), 1);
    }
}
