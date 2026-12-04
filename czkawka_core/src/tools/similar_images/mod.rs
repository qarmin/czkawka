pub mod burst;
pub mod core;
pub mod traits;

use core::get_string_from_similarity;
pub use core::return_similarity_from_similarity_preset;

use burst::get_string_from_burst_offset;

#[cfg(test)]
mod tests;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

use hamming_bitwise_fast::hamming_bitwise_fast;
use image_hasher::{FilterType, HashAlg};
use indexmap::IndexMap;
use serde::{Deserialize, Serialize};

use crate::common::bk_tree::BKTree;
use crate::common::model::FileEntry;
use crate::common::tool_data::CommonToolData;
use crate::common::traits::ResultEntry;

type ImHash = Vec<u8>;

// 40 is a little useless in 8 similarity - but this value is kept to simplify harder Krokiet max value calculations
pub const SIMILAR_VALUES: [[u32; 6]; 4] = [
    [1, 2, 5, 7, 14, 40],    // 8
    [2, 5, 15, 30, 40, 40],  // 16
    [4, 10, 20, 40, 40, 40], // 32
    [6, 20, 40, 40, 40, 40], // 64
];

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ImagesEntry {
    pub path: PathBuf,
    pub size: u64,
    pub width: u32,
    pub height: u32,
    pub modified_date: u64,
    pub hashes: Vec<ImHash>,
    pub difference: u32,
}

impl ResultEntry for ImagesEntry {
    fn get_path(&self) -> &Path {
        &self.path
    }
    fn get_modified_date(&self) -> u64 {
        self.modified_date
    }
    fn get_size(&self) -> u64 {
        self.size
    }
}
impl FileEntry {
    fn into_images_entry(self) -> ImagesEntry {
        ImagesEntry {
            size: self.size,
            path: self.path,
            modified_date: self.modified_date,

            width: 0,
            height: 0,
            hashes: Vec::new(),
            difference: 0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum GeometricInvariance {
    Off,
    MirrorFlip,
    MirrorFlipRotate90,
}

impl GeometricInvariance {
    pub const fn as_cache_tag(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::MirrorFlip => "mirror_flip",
            Self::MirrorFlipRotate90 => "mirror_flip_rotate90",
        }
    }
}

#[derive(Clone, Debug, Copy)]
pub enum SimilarityPreset {
    Original,
    VeryHigh,
    High,
    Medium,
    Small,
    VerySmall,
    Minimal,
    None,
}

struct Hamming;

impl crate::common::bk_tree::Metric<ImHash> for Hamming {
    fn distance(&self, a: &ImHash, b: &ImHash) -> u32 {
        hamming_bitwise_fast(a, b)
    }

    // Returning None when distance exceeds the threshold lets BKTree::find skip
    // the entire subtree under this node (see bk_tree::Find::next). The
    // distance itself is still computed in full because hamming_bitwise_fast is
    // already very fast - a chunked early-exit was measurably slower.
    fn threshold_distance(&self, a: &ImHash, b: &ImHash, threshold: u32) -> Option<u32> {
        let d = hamming_bitwise_fast(a, b);
        if d > threshold { None } else { Some(d) }
    }
}

/// How found images are split into groups.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SimilarImagesGrouping {
    /// Groups images whose perceptual hashes are within `max_difference` of each other.
    PerceptualHash,
    /// Groups photos taken in quick succession (bursts), without decoding or hashing them.
    ///
    /// Images are sorted by capture time (EXIF `DateTimeOriginal` with sub-second precision and
    /// time zone offset when present, otherwise the file modification time) and consecutive
    /// images closer to each other than `max_gap` end up in the same group. Hash related
    /// parameters are ignored in this mode.
    CaptureTime { max_gap: Duration },
}

#[derive(Clone)]
pub struct SimilarImagesParameters {
    pub max_difference: u32,
    pub hash_size: u8,
    pub hash_alg: HashAlg,
    pub image_filter: FilterType,
    pub exclude_images_with_same_size: bool,
    pub exclude_images_with_same_resolution: bool,
    pub geometric_invariance: GeometricInvariance,
    pub grouping: SimilarImagesGrouping,
}

impl SimilarImagesParameters {
    pub fn new(
        max_difference: u32,
        hash_size: u8,
        hash_alg: HashAlg,
        image_filter: FilterType,
        exclude_images_with_same_size: bool,
        exclude_images_with_same_resolution: bool,
        geometric_invariance: GeometricInvariance,
    ) -> Self {
        assert!([8, 16, 32, 64].contains(&hash_size));
        Self {
            max_difference,
            hash_size,
            hash_alg,
            image_filter,
            exclude_images_with_same_size,
            exclude_images_with_same_resolution,
            geometric_invariance,
            grouping: SimilarImagesGrouping::PerceptualHash,
        }
    }

    /// Replaces the default [`SimilarImagesGrouping::PerceptualHash`] grouping.
    #[must_use]
    pub fn with_grouping(mut self, grouping: SimilarImagesGrouping) -> Self {
        self.grouping = grouping;
        self
    }

    /// Human readable form of [`ImagesEntry::difference`], which means hash distance or burst offset depending on the grouping.
    pub fn difference_to_string(&self, difference: u32) -> String {
        match self.grouping {
            SimilarImagesGrouping::PerceptualHash => get_string_from_similarity(difference, self.hash_size),
            SimilarImagesGrouping::CaptureTime { .. } => get_string_from_burst_offset(difference),
        }
    }
}

pub struct SimilarImages {
    common_data: CommonToolData,
    information: Info,
    bktree: BKTree<ImHash, Hamming>,
    similar_vectors: Vec<Vec<ImagesEntry>>,
    similar_referenced_vectors: Vec<(ImagesEntry, Vec<ImagesEntry>)>,
    // Hashmap with image hashes and Vector with names of files
    image_hashes: IndexMap<ImHash, Vec<ImagesEntry>>,
    images_to_check: BTreeMap<String, ImagesEntry>,
    params: SimilarImagesParameters,
}

#[derive(Default, Clone, Copy)]
pub struct Info {
    pub initial_found_files: usize,
    pub number_of_duplicates: usize,
    pub number_of_groups: usize,
    pub scanning_time: Duration,
}

impl SimilarImages {
    pub fn get_params(&self) -> &SimilarImagesParameters {
        &self.params
    }

    pub const fn get_similar_images(&self) -> &Vec<Vec<ImagesEntry>> {
        &self.similar_vectors
    }

    pub fn get_similar_images_referenced(&self) -> &Vec<(ImagesEntry, Vec<ImagesEntry>)> {
        &self.similar_referenced_vectors
    }

    pub fn get_use_reference(&self) -> bool {
        self.common_data.use_reference_folders
    }

    pub const fn get_information(&self) -> Info {
        self.information
    }
}
