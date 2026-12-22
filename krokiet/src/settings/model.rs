use std::{collections::BTreeMap, env, path::PathBuf};

use czkawka_core::{
    common::{
        items::{DEFAULT_EXCLUDED_DIRECTORIES, DEFAULT_EXCLUDED_ITEMS},
        model::{CheckingMethod, HashType},
    },
    localizer_core::LANGUAGE_LIST,
    re_exported::{FilterType, HashAlg},
    tools::{
        big_file::SearchMode,
        similar_images::GeometricInvariance,
        similar_videos::{
            DEFAULT_AUDIO_LENGTH_RATIO, DEFAULT_AUDIO_MAXIMUM_DIFFERENCE, DEFAULT_AUDIO_MIN_DURATION_SECONDS,
            DEFAULT_AUDIO_SIMILARITY_PERCENT, DEFAULT_CROP_DETECT, DEFAULT_DURATION_TOLERANCE_PCT,
            DEFAULT_MIN_MATCHING_WINDOWS, DEFAULT_SKIP_FORWARD_AMOUNT, DEFAULT_SUBCLIP_MIN_MATCH,
            DEFAULT_VID_HASH_DURATION, DEFAULT_VIDEO_PERCENTAGE_FOR_THUMBNAIL, DEFAULT_WINDOW_COUNT,
        },
        temporary::DEFAULT_TEMP_EXTENSIONS_STR,
        video_optimizer::{NoiseReductionMethod, VideoCodec, VideoCroppingMechanism, VideoOptimizerMode},
    },
};
use home::home_dir;
use serde::{Deserialize, Serialize};

use crate::{
    connect_translation::find_the_closest_language_idx_to_system,
    settings::{
        combo_box::StringComboBoxItem,
        disk_usage::DiskUsageSettings,
        file_search::FileSearchSettings,
        scope_model::{FolderSet, ToolScopeOverride},
    },
};

pub const DEFAULT_MINIMUM_SIZE_KB: i32 = 16;
pub const DEFAULT_MAXIMUM_SIZE_KB: i32 = i32::MAX;
pub const DEFAULT_MINIMUM_CACHE_SIZE: i32 = 256;
pub const DEFAULT_MINIMUM_PREHASH_CACHE_SIZE: i32 = 256;
pub const DEFAULT_BIGGEST_FILES: i32 = 50;
pub const DEFAULT_IMAGE_SIMILARITY: i32 = 10;
pub const DEFAULT_VIDEO_SIMILARITY: i32 = 15;
pub const DEFAULT_HASH_SIZE: &str = "16";
pub const DEFAULT_MAXIMUM_DIFFERENCE_VALUE: f32 = 3.0;
pub const DEFAULT_MINIMAL_FRAGMENT_DURATION_VALUE: f32 = 5.0;
pub const MAX_HASH_SIZE: f32 = 40.0;
pub const DEFAULT_WINDOW_WIDTH: u32 = 800;
pub const DEFAULT_WINDOW_HEIGHT: u32 = 600;
pub const DEFAULT_MIN_VIDEO_THUMBNAIL_POSITION_PERCENT: u8 = 1;
pub const DEFAULT_MAX_VIDEO_THUMBNAIL_POSITION_PERCENT: u8 = 99;

pub const DEFAULT_REGULAR_PRESETS: usize = 3;
pub const MAX_REGULAR_PRESETS: usize = 50;
pub const PRESET_NAME_RESERVED: &str = "CLI Folders";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SettingsCustom {
    #[serde(default = "default_included_paths")]
    pub included_paths: Vec<PathBuf>,
    #[serde(default)]
    pub included_paths_referenced: Vec<PathBuf>,
    #[serde(default = "default_excluded_paths")]
    pub excluded_paths: Vec<PathBuf>,
    #[serde(default = "default_excluded_items")]
    pub excluded_items: String,
    #[serde(default)]
    pub allowed_extensions: String,
    #[serde(default)]
    pub excluded_extensions: String,
    #[serde(default = "minimum_file_size")]
    pub minimum_file_size: i32,
    #[serde(default = "maximum_file_size")]
    pub maximum_file_size: i32,
    #[serde(default = "ttrue")]
    pub recursive_search: bool,
    #[serde(default = "ttrue")]
    pub use_cache: bool,
    #[serde(default)]
    pub save_also_as_json: bool,
    #[serde(default)]
    pub ignore_other_file_systems: bool,
    #[serde(default)]
    pub thread_number: i32,
    #[serde(default = "ttrue")]
    pub duplicate_image_preview: bool,
    #[serde(default = "ttrue")]
    pub duplicate_use_prehash: bool,
    #[serde(default = "minimal_hash_cache_size")]
    pub duplicate_minimal_hash_cache_size: i32,
    #[serde(default = "minimal_prehash_cache_size")]
    pub duplicate_minimal_prehash_cache_size: i32,
    #[serde(default = "ttrue")]
    pub delete_outdated_cache_entries: bool,
    #[serde(default = "ttrue")]
    pub hide_hard_links: bool,
    #[serde(default = "ttrue")]
    pub similar_images_show_image_preview: bool,
    #[serde(default = "ttrue")]
    pub video_thumbnails_preview: bool,
    #[serde(default = "ttrue", alias = "video_thumbnails_unused_thumbnails")]
    pub clear_unused_video_thumbnails: bool,
    #[serde(default = "default_sub_hash_size")]
    pub similar_images_sub_hash_size: String,
    #[serde(default = "default_hash_type")]
    pub similar_images_sub_hash_alg: String,
    #[serde(default = "default_resize_algorithm")]
    pub similar_images_sub_resize_algorithm: String,
    #[serde(default = "default_geometric_invariance")]
    pub similar_images_sub_geometric_invariance: String,
    #[serde(default)]
    pub similar_images_sub_ignore_same_size: bool,
    #[serde(default)]
    pub similar_images_sub_ignore_same_resolution: bool,
    #[serde(default = "default_image_similarity")]
    pub similar_images_sub_similarity: i32,
    #[serde(default = "default_duplicates_check_method")]
    pub duplicates_sub_check_method: String,
    #[serde(default = "default_duplicates_hash_type")]
    pub duplicates_sub_available_hash_type: String,
    #[serde(default)]
    pub duplicates_sub_name_case_sensitive: bool,
    #[serde(default = "default_biggest_method")]
    pub biggest_files_sub_method: String,
    #[serde(default = "default_biggest_files")]
    pub biggest_files_sub_number_of_files: i32,
    #[serde(default)]
    pub similar_videos_sub_ignore_same_size: bool,
    #[serde(default)]
    pub similar_videos_sub_ignore_same_resolution: bool,
    #[serde(default = "default_video_similarity")]
    pub similar_videos_sub_similarity: i32,
    #[serde(default = "default_audio_check_type")]
    pub similar_music_sub_audio_check_type: String,
    #[serde(default)]
    pub similar_music_sub_approximate_comparison: bool,
    #[serde(default)]
    pub similar_music_compare_fingerprints_only_with_similar_titles: bool,
    #[serde(default = "ttrue")]
    pub similar_music_sub_title: bool,
    #[serde(default = "ttrue")]
    pub similar_music_sub_artist: bool,
    #[serde(default)]
    pub similar_music_sub_year: bool,
    #[serde(default)]
    pub similar_music_sub_bitrate: bool,
    #[serde(default)]
    pub similar_music_sub_genre: bool,
    #[serde(default)]
    pub similar_music_sub_length: bool,
    #[serde(default = "default_maximum_difference_value")]
    pub similar_music_sub_maximum_difference_value: f32,
    #[serde(default = "default_minimal_fragment_duration_value")]
    pub similar_music_sub_minimal_fragment_duration_value: f32,
    #[serde(default)]
    pub empty_files_sub_zero_byte_content: bool,
    #[serde(default)]
    pub empty_files_sub_non_printable_content: bool,
    #[serde(default = "ttrue")]
    pub broken_files_sub_audio: bool,
    #[serde(default = "ttrue")]
    pub broken_files_sub_pdf: bool,
    #[serde(default = "ttrue")]
    pub broken_files_sub_archive: bool,
    #[serde(default = "ttrue")]
    pub broken_files_sub_image: bool,
    #[serde(default)]
    pub broken_files_sub_video_ffprobe: bool,
    #[serde(default)]
    pub broken_files_sub_video_ffmpeg: bool,
    #[serde(default = "ttrue")]
    pub broken_files_sub_font: bool,
    #[serde(default = "ttrue")]
    pub broken_files_sub_markup: bool,
    #[serde(default = "ttrue")]
    pub broken_files_check_repairable: bool,
    #[serde(default)]
    pub broken_files_only_repairable: bool,
    #[serde(default = "default_repair_max_size_mb")]
    pub broken_files_repair_max_size_mb: u32,
    #[serde(default = "default_repair_time_budget_seconds")]
    pub broken_files_repair_time_budget_seconds: u32,
    #[serde(default = "ttrue")]
    pub bad_names_sub_uppercase_extension: bool,
    #[serde(default = "ttrue")]
    pub bad_names_sub_emoji_used: bool,
    #[serde(default = "ttrue")]
    pub bad_names_sub_space_at_start_end: bool,
    #[serde(default = "ttrue")]
    pub bad_names_sub_non_ascii: bool,
    #[serde(default)]
    pub bad_names_sub_restricted_charset_enabled: bool,
    #[serde(default = "default_bad_names_restricted_charset")]
    pub bad_names_sub_restricted_charset: Vec<char>,
    #[serde(default)]
    pub bad_names_sub_remove_duplicated: bool,
    #[serde(default = "default_similar_videos_skip_forward_amount")]
    pub similar_videos_skip_forward_amount: u32,
    #[serde(default = "default_similar_videos_vid_hash_duration")]
    pub similar_videos_vid_hash_duration: u32,
    #[serde(
        default = "default_similar_videos_crop_detect",
        deserialize_with = "deserialize_crop_detect_bool"
    )]
    pub similar_videos_crop_detect: bool,
    #[serde(default = "default_similar_videos_window_count")]
    pub similar_videos_window_count: u32,
    #[serde(default)]
    pub similar_videos_visual_preset_index: i32,
    #[serde(default = "default_similar_videos_duration_tolerance_pct")]
    pub similar_videos_duration_tolerance_pct: f32,
    #[serde(default = "default_similar_videos_min_matching_windows")]
    pub similar_videos_min_matching_windows: f32,
    #[serde(default = "default_similar_videos_subclip_min_match")]
    pub similar_videos_subclip_min_match: f32,
    #[serde(default)]
    pub similar_videos_audio_check_content: bool,
    #[serde(default)]
    pub similar_videos_audio_preset_index: i32,
    #[serde(default = "default_similar_videos_audio_similarity_percent")]
    pub similar_videos_audio_similarity_percent: f32,
    #[serde(default = "default_similar_videos_audio_length_ratio")]
    pub similar_videos_audio_length_ratio: f32,
    #[serde(default = "default_similar_videos_audio_min_duration_seconds")]
    pub similar_videos_audio_min_duration_seconds: u32,
    #[serde(default = "default_similar_videos_audio_maximum_difference")]
    pub similar_videos_audio_maximum_difference: f32,
    #[serde(default)]
    pub video_thumbnails_generate: bool,
    #[serde(default = "default_similar_videos_thumbnail_percentage")]
    pub video_thumbnails_percentage: u8,
    #[serde(default)]
    pub video_thumbnails_generate_grid: bool,
    #[serde(default = "default_video_thumbnails_grid_tiles_per_side")]
    pub video_thumbnails_grid_tiles_per_side: u8,
    #[serde(default = "default_video_optimizer_mode")]
    pub video_optimizer_mode: String,
    #[serde(default = "default_video_optimizer_crop_type")]
    pub video_optimizer_crop_type: String,
    #[serde(default = "default_video_optimizer_black_pixel_threshold")]
    pub video_optimizer_black_pixel_threshold: u8,
    #[serde(default = "default_video_optimizer_black_bar_min_percentage")]
    pub video_optimizer_black_bar_min_percentage: u8,
    #[serde(default = "default_video_optimizer_max_samples")]
    pub video_optimizer_max_samples: usize,
    #[serde(default = "default_video_optimizer_min_crop_size")]
    pub video_optimizer_min_crop_size: u32,
    #[serde(default = "default_video_optimizer_video_codec")]
    pub video_optimizer_video_codec: String,
    #[serde(default = "default_video_optimizer_excluded_codecs")]
    pub video_optimizer_excluded_codecs: String,
    #[serde(default = "default_video_optimizer_video_quality")]
    pub video_optimizer_video_quality: u32,
    #[serde(default)]
    pub video_optimizer_fail_if_bigger: bool,
    #[serde(default)]
    pub video_optimizer_overwrite_files: bool,
    #[serde(default)]
    pub video_optimizer_limit_video_size: bool,
    #[serde(default = "default_video_optimizer_max_width")]
    pub video_optimizer_max_width: u32,
    #[serde(default = "default_video_optimizer_max_height")]
    pub video_optimizer_max_height: u32,
    #[serde(default = "default_video_optimizer_image_threshold")]
    pub video_optimizer_image_threshold: u8,
    #[serde(default = "default_video_optimizer_noise_reduction")]
    pub video_optimizer_noise_reduction: String,
    #[serde(default = "default_video_optimizer_noise_reduction_strength")]
    pub video_optimizer_noise_reduction_strength: u32,
    #[serde(default)]
    pub video_optimizer_use_custom_command: bool,
    #[serde(default)]
    pub video_optimizer_custom_command: String,
    #[serde(default = "default_video_optimizer_hardware_encoder")]
    pub video_optimizer_hardware_encoder: String,
    #[serde(default = "default_ignored_exif_tags")]
    pub ignored_exif_tags: String,
    #[serde(default = "default_temporary_files_extensions")]
    pub temporary_files_extensions: String,
    /// Legacy per-preset column widths, only read to migrate them into `BasicSettings::column_sizes_fixed`.
    #[serde(default, skip_serializing)]
    pub column_sizes: BTreeMap<String, Vec<f32>>,

    #[serde(default)]
    pub popup_move_preserve_folder_structure: bool,
    #[serde(default)]
    pub popup_move_copy_mode: bool,
    #[serde(default)]
    pub popup_move_rename_on_conflict: bool,
    #[serde(default)]
    pub popup_clean_exif_overwrite_files: bool,
    #[serde(default)]
    pub popup_reencode_video_overwrite_files: bool,
    #[serde(default = "default_video_optimizer_video_quality")]
    pub popup_reencode_video_quality: u32,
    #[serde(default)]
    pub popup_reencode_video_fail_if_bigger: bool,
    #[serde(default)]
    pub popup_reencode_video_limit_video_size: bool,
    #[serde(default = "default_video_optimizer_max_width")]
    pub popup_reencode_video_max_width: u32,
    #[serde(default = "default_video_optimizer_max_height")]
    pub popup_reencode_video_max_height: u32,
    #[serde(default)]
    pub popup_reencode_video_limit_fps: bool,
    #[serde(default = "default_video_optimizer_max_fps")]
    pub popup_reencode_video_max_fps: u32,
    #[serde(default)]
    pub popup_crop_video_overwrite_files: bool,
    #[serde(default)]
    pub popup_crop_video_reencode: bool,
    #[serde(default = "default_video_optimizer_video_quality")]
    pub popup_crop_video_quality: u32,

    #[serde(default)]
    pub popup_custom_select_save_restore: bool,

    #[serde(default)]
    pub disk_usage: DiskUsageSettings,
    #[serde(default)]
    pub file_search: FileSearchSettings,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub tool_scopes: BTreeMap<String, ToolScopeOverride>,
    /// Name of the folder set the folders of the preset come from
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub folder_set: Option<String>,
}

impl Default for SettingsCustom {
    fn default() -> Self {
        serde_json::from_str("{}").expect("Cannot fail creating {} from string")
    }
}

pub struct ComboBoxItems {
    pub language: StringComboBoxItem<String>,
    pub hash_size: StringComboBoxItem<u8>,
    pub resize_algorithm: StringComboBoxItem<FilterType>,
    pub image_hash_alg: StringComboBoxItem<HashAlg>,
    pub image_geometric_invariance: StringComboBoxItem<GeometricInvariance>,
    pub duplicates_hash_type: StringComboBoxItem<HashType>,
    pub biggest_files_method: StringComboBoxItem<SearchMode>,
    pub audio_check_type: StringComboBoxItem<CheckingMethod>,
    pub duplicates_check_method: StringComboBoxItem<CheckingMethod>,
    pub video_optimizer_crop_type: StringComboBoxItem<VideoCroppingMechanism>,
    pub video_optimizer_mode: StringComboBoxItem<VideoOptimizerMode>,
    pub video_optimizer_video_codec: StringComboBoxItem<VideoCodec>,
    pub video_optimizer_noise_reduction: StringComboBoxItem<NoiseReductionMethod>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BasicSettings {
    #[serde(default)]
    pub default_preset: i32,
    #[serde(default = "default_preset_names")]
    pub preset_names: Vec<String>,
    #[serde(default)]
    pub folder_sets: Vec<FolderSet>,
    #[serde(default)]
    pub default_folder_set: Option<String>,
    #[serde(default = "default_window_width")]
    pub window_width: u32,
    #[serde(default = "default_window_height")]
    pub window_height: u32,
    #[serde(default = "detect_language")]
    pub language: String,
    #[serde(default = "ttrue")]
    pub dark_theme: bool,
    #[serde(default)]
    pub show_only_icons: bool,
    #[serde(default)]
    pub hidden_tools: Vec<String>,
    #[serde(default = "ttrue")]
    pub settings_load_windows_size_at_startup: bool,
    #[serde(default = "ttrue")]
    pub settings_load_tabs_sizes_at_startup: bool,
    #[serde(default = "ttrue")]
    pub fill_column_widths: bool,
    #[serde(default)]
    pub column_sizes_fixed: BTreeMap<String, Vec<f32>>,
    #[serde(default)]
    pub column_sizes_fill: BTreeMap<String, Vec<f32>>,
    /// Columns that keep their pixel width in fill mode (middle click on the header toggles it)
    #[serde(default)]
    pub column_locked: BTreeMap<String, Vec<bool>>,
    #[serde(default = "default_manual_application_scale")]
    pub manual_application_scale: f32,
    #[serde(default = "default_use_manual_application_scale")]
    pub use_manual_application_scale: bool,
    #[serde(default = "ttrue")]
    pub play_audio_on_scan_completion: bool,
    #[serde(default)]
    pub show_notification_on_scan_completion: bool,

    // Select popup visibility - global (not per-preset)
    #[serde(default)]
    pub select_show_oldest: bool,
    #[serde(default)]
    pub select_show_newest: bool,
    #[serde(default)]
    pub select_show_smallest_size: bool,
    #[serde(default)]
    pub select_show_biggest_size: bool,
    #[serde(default)]
    pub select_show_smallest_resolution: bool,
    #[serde(default)]
    pub select_show_biggest_resolution: bool,
    #[serde(default)]
    pub select_show_shortest_path: bool,
    #[serde(default)]
    pub select_show_longest_path: bool,
    #[serde(default = "ttrue")]
    pub select_show_except_oldest: bool,
    #[serde(default = "ttrue")]
    pub select_show_except_newest: bool,
    #[serde(default = "ttrue")]
    pub select_show_except_smallest_size: bool,
    #[serde(default = "ttrue")]
    pub select_show_except_biggest_size: bool,
    #[serde(default = "ttrue")]
    pub select_show_except_smallest_resolution: bool,
    #[serde(default = "ttrue")]
    pub select_show_except_biggest_resolution: bool,
    #[serde(default = "ttrue")]
    pub select_show_except_shortest_path: bool,
    #[serde(default = "ttrue")]
    pub select_show_except_longest_path: bool,
}

impl Default for BasicSettings {
    fn default() -> Self {
        serde_json::from_str("{}").expect("Cannot fail creating {} from string")
    }
}

fn detect_language() -> String {
    let lang_idx = find_the_closest_language_idx_to_system();
    LANGUAGE_LIST[lang_idx].short_name.to_string()
}

pub(super) fn default_included_paths() -> Vec<PathBuf> {
    let root = if cfg!(target_family = "unix") { "/" } else { "C:\\" };
    let path = home_dir()
        .or_else(|| env::current_dir().ok())
        .unwrap_or_else(|| PathBuf::from(root));
    vec![path]
}

pub(super) fn default_excluded_paths() -> Vec<PathBuf> {
    let mut excluded_paths = DEFAULT_EXCLUDED_DIRECTORIES
        .iter()
        .map(PathBuf::from)
        .collect::<Vec<_>>();
    excluded_paths.sort();
    excluded_paths
}
fn default_similar_videos_skip_forward_amount() -> u32 {
    DEFAULT_SKIP_FORWARD_AMOUNT
}
fn default_similar_videos_vid_hash_duration() -> u32 {
    DEFAULT_VID_HASH_DURATION
}
fn default_similar_videos_crop_detect() -> bool {
    DEFAULT_CROP_DETECT
}
fn deserialize_crop_detect_bool<'de, D: serde::Deserializer<'de>>(d: D) -> Result<bool, D::Error> {
    struct BoolOrLegacyStr;
    impl serde::de::Visitor<'_> for BoolOrLegacyStr {
        type Value = bool;
        fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
            write!(
                f,
                "bool or legacy crop-detect string (\"none\"/\"letterbox\"/\"motion\")"
            )
        }
        fn visit_bool<E: serde::de::Error>(self, v: bool) -> Result<bool, E> {
            Ok(v)
        }
        fn visit_str<E: serde::de::Error>(self, v: &str) -> Result<bool, E> {
            // Legacy values: "none" → false (no crop), anything else → true (crop enabled)
            Ok(v != "none")
        }
    }
    d.deserialize_any(BoolOrLegacyStr)
}
fn default_similar_videos_window_count() -> u32 {
    DEFAULT_WINDOW_COUNT
}
fn default_similar_videos_duration_tolerance_pct() -> f32 {
    DEFAULT_DURATION_TOLERANCE_PCT as f32
}
fn default_similar_videos_min_matching_windows() -> f32 {
    DEFAULT_MIN_MATCHING_WINDOWS as f32
}
fn default_similar_videos_subclip_min_match() -> f32 {
    DEFAULT_SUBCLIP_MIN_MATCH as f32
}
fn default_similar_videos_audio_similarity_percent() -> f32 {
    DEFAULT_AUDIO_SIMILARITY_PERCENT as f32
}
fn default_similar_videos_audio_length_ratio() -> f32 {
    DEFAULT_AUDIO_LENGTH_RATIO as f32
}
fn default_similar_videos_audio_min_duration_seconds() -> u32 {
    DEFAULT_AUDIO_MIN_DURATION_SECONDS
}
fn default_similar_videos_audio_maximum_difference() -> f32 {
    DEFAULT_AUDIO_MAXIMUM_DIFFERENCE as f32
}
fn default_similar_videos_thumbnail_percentage() -> u8 {
    DEFAULT_VIDEO_PERCENTAGE_FOR_THUMBNAIL
}
fn default_video_thumbnails_grid_tiles_per_side() -> u8 {
    2
}

fn default_duplicates_check_method() -> String {
    "hash".to_string()
}
fn default_maximum_difference_value() -> f32 {
    DEFAULT_MAXIMUM_DIFFERENCE_VALUE
}
fn default_minimal_fragment_duration_value() -> f32 {
    DEFAULT_MINIMAL_FRAGMENT_DURATION_VALUE
}
fn default_duplicates_hash_type() -> String {
    "blake3".to_string()
}
fn default_biggest_method() -> String {
    "biggest".to_string()
}
fn default_audio_check_type() -> String {
    "tags".to_string()
}
fn default_video_similarity() -> i32 {
    DEFAULT_VIDEO_SIMILARITY
}
fn default_biggest_files() -> i32 {
    DEFAULT_BIGGEST_FILES
}

pub(crate) fn default_image_similarity() -> i32 {
    DEFAULT_IMAGE_SIMILARITY
}
pub(super) fn default_excluded_items() -> String {
    DEFAULT_EXCLUDED_ITEMS.to_string()
}

fn default_bad_names_restricted_charset() -> Vec<char> {
    vec!['_', ' ', '.', ',', '-', '(', ')', '[', ']', '!', '\'', '"']
}

fn default_preset_names() -> Vec<String> {
    crate::settings::preset_list::default_preset_names()
}

pub(super) fn minimum_file_size() -> i32 {
    DEFAULT_MINIMUM_SIZE_KB
}
pub(super) fn maximum_file_size() -> i32 {
    DEFAULT_MAXIMUM_SIZE_KB
}
fn ttrue() -> bool {
    true
}
fn default_repair_max_size_mb() -> u32 {
    4096
}
fn default_repair_time_budget_seconds() -> u32 {
    20
}
fn minimal_hash_cache_size() -> i32 {
    DEFAULT_MINIMUM_CACHE_SIZE
}
fn minimal_prehash_cache_size() -> i32 {
    DEFAULT_MINIMUM_PREHASH_CACHE_SIZE
}

pub(crate) fn default_resize_algorithm() -> String {
    "lanczos3".to_string()
}
pub(crate) fn default_hash_type() -> String {
    "mean".to_string()
}
pub(crate) fn default_geometric_invariance() -> String {
    "off".to_string()
}
pub(crate) fn default_sub_hash_size() -> String {
    DEFAULT_HASH_SIZE.to_string()
}
pub(crate) fn default_window_width() -> u32 {
    DEFAULT_WINDOW_WIDTH
}
pub(crate) fn default_window_height() -> u32 {
    DEFAULT_WINDOW_HEIGHT
}
pub(crate) fn default_video_optimizer_mode() -> String {
    "transcode".to_string()
}
pub(crate) fn default_video_optimizer_crop_type() -> String {
    "blackbars".to_string()
}
pub(crate) fn default_video_optimizer_black_pixel_threshold() -> u8 {
    20
}
pub(crate) fn default_video_optimizer_black_bar_min_percentage() -> u8 {
    90
}
pub(crate) fn default_video_optimizer_max_samples() -> usize {
    60
}
pub(crate) fn default_video_optimizer_min_crop_size() -> u32 {
    20
}
pub(crate) fn default_video_optimizer_video_codec() -> String {
    "h265".to_string()
}
pub(crate) fn default_video_optimizer_excluded_codecs() -> String {
    "h265,hevc,av1,vp9".to_string()
}
pub(crate) fn default_video_optimizer_video_quality() -> u32 {
    23
}
pub(crate) fn default_video_optimizer_max_width() -> u32 {
    1920
}
pub(crate) fn default_video_optimizer_max_height() -> u32 {
    1920
}
pub(crate) fn default_video_optimizer_max_fps() -> u32 {
    60
}
pub(crate) fn default_video_optimizer_image_threshold() -> u8 {
    1
}
pub(crate) fn default_video_optimizer_noise_reduction() -> String {
    "none".to_string()
}
pub(crate) fn default_video_optimizer_noise_reduction_strength() -> u32 {
    5
}
pub(crate) fn default_manual_application_scale() -> f32 {
    1.0
}
pub(crate) fn default_use_manual_application_scale() -> bool {
    false
}
pub(crate) fn default_ignored_exif_tags() -> String {
    "Orientation".to_string()
}
pub(crate) fn default_temporary_files_extensions() -> String {
    DEFAULT_TEMP_EXTENSIONS_STR.to_string()
}
pub(crate) fn default_video_optimizer_hardware_encoder() -> String {
    "none".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SavedCustomSelectColumnState {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default)]
    pub filter_value: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SavedCustomSelectTabState {
    #[serde(default)]
    pub case_sensitive: bool,
    #[serde(default = "ttrue")]
    pub leave_one_in_group: bool,
    #[serde(default)]
    pub columns: Vec<SavedCustomSelectColumnState>,
}

impl Default for SavedCustomSelectTabState {
    fn default() -> Self {
        Self {
            case_sensitive: false,
            leave_one_in_group: true,
            columns: Vec::new(),
        }
    }
}
