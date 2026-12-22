use std::collections::BTreeMap;

use slint::{Model, ModelRc, VecModel};

use crate::Settings;

pub(crate) type ColumnMap = BTreeMap<String, Vec<f32>>;
pub(crate) type LockMap = BTreeMap<String, Vec<bool>>;

const MIN_COLUMN_SIZE_PX: f32 = 30.0;
const MAX_COLUMN_SIZE_PX: f32 = 2500.0;

const SEL_PX: f32 = 35.0;
const PATH_PX: f32 = 350.0;
const NAME_PX: f32 = 100.0;
const MOD_PX: f32 = 160.0;
const SIZE_PX: f32 = 95.0;
const SMALL_PX: f32 = 80.0;
const ICON_PX: f32 = 50.0;

fn locked_to_model(defaults: &[f32], locked_by_default: &[usize], saved: Option<&Vec<bool>>) -> ModelRc<bool> {
    let values = (0..defaults.len())
        .map(|idx| {
            saved
                .and_then(|values| values.get(idx))
                .copied()
                .unwrap_or_else(|| locked_by_default.contains(&idx))
        })
        .collect::<Vec<_>>();
    ModelRc::new(VecModel::from(values))
}

fn to_model(defaults: &[f32], saved: Option<&Vec<f32>>) -> ModelRc<f32> {
    let values = defaults
        .iter()
        .enumerate()
        .map(|(idx, default)| {
            saved
                .and_then(|values| values.get(idx))
                .copied()
                .unwrap_or(*default)
                .clamp(MIN_COLUMN_SIZE_PX, MAX_COLUMN_SIZE_PX)
        })
        .collect::<Vec<_>>();
    ModelRc::new(VecModel::from(values))
}

macro_rules! column_tables {
    ($(($id:literal, $defaults:expr, $locked:expr, $get_locked:ident, $set_locked:ident, $get_fixed:ident, $set_fixed:ident, $get_fill:ident, $set_fill:ident)),+ $(,)?) => {
        pub(crate) const COLUMN_TABLES_NUMBER: usize = [$($id),+].len();

        /// Fixed widths (px) and fill-window weights are two independent sets, so switching the mode never loses either of them.
        pub(crate) fn set_column_sizes_to_gui(settings: &Settings, fixed: &ColumnMap, fill: &ColumnMap, locked: &LockMap) {
            $(
                settings.$set_fixed(to_model(&$defaults, fixed.get($id)));
                settings.$set_fill(to_model(&$defaults, fill.get($id)));
                settings.$set_locked(locked_to_model(&$defaults, $locked, locked.get($id)));
            )+
        }

        pub(crate) fn collect_column_sizes(settings: &Settings) -> (ColumnMap, ColumnMap, LockMap) {
            let mut fixed = ColumnMap::new();
            let mut fill = ColumnMap::new();
            let mut locked = LockMap::new();
            $(
                fixed.insert($id.to_string(), settings.$get_fixed().iter().collect());
                fill.insert($id.to_string(), settings.$get_fill().iter().collect());
                locked.insert($id.to_string(), settings.$get_locked().iter().collect());
            )+
            (fixed, fill, locked)
        }
    };
}

column_tables!(
    (
        "duplicates",
        [SEL_PX, SIZE_PX, NAME_PX, PATH_PX, MOD_PX],
        &[1, 4],
        get_duplicates_column_locked,
        set_duplicates_column_locked,
        get_duplicates_column_size,
        set_duplicates_column_size,
        get_duplicates_column_weights,
        set_duplicates_column_weights
    ),
    (
        "empty_folders",
        [SEL_PX, NAME_PX, PATH_PX, MOD_PX],
        &[3],
        get_empty_folders_column_locked,
        set_empty_folders_column_locked,
        get_empty_folders_column_size,
        set_empty_folders_column_size,
        get_empty_folders_column_weights,
        set_empty_folders_column_weights
    ),
    (
        "empty_files",
        [SEL_PX, SIZE_PX, NAME_PX, PATH_PX, MOD_PX],
        &[1, 4],
        get_empty_files_column_locked,
        set_empty_files_column_locked,
        get_empty_files_column_size,
        set_empty_files_column_size,
        get_empty_files_column_weights,
        set_empty_files_column_weights
    ),
    (
        "temporary_files",
        [SEL_PX, SIZE_PX, NAME_PX, PATH_PX, MOD_PX],
        &[1, 4],
        get_temporary_files_column_locked,
        set_temporary_files_column_locked,
        get_temporary_files_column_size,
        set_temporary_files_column_size,
        get_temporary_files_column_weights,
        set_temporary_files_column_weights
    ),
    (
        "big_files",
        [SEL_PX, SIZE_PX, NAME_PX, PATH_PX, MOD_PX],
        &[1, 4],
        get_big_files_column_locked,
        set_big_files_column_locked,
        get_big_files_column_size,
        set_big_files_column_size,
        get_big_files_column_weights,
        set_big_files_column_weights
    ),
    (
        "similar_images",
        [SEL_PX, SMALL_PX, SMALL_PX, SMALL_PX, NAME_PX, PATH_PX, MOD_PX],
        &[6],
        get_similar_images_column_locked,
        set_similar_images_column_locked,
        get_similar_images_column_size,
        set_similar_images_column_size,
        get_similar_images_column_weights,
        set_similar_images_column_weights
    ),
    (
        "similar_videos",
        [
            SEL_PX, SIZE_PX, NAME_PX, PATH_PX, SMALL_PX, SMALL_PX, SMALL_PX, SMALL_PX, SMALL_PX, MOD_PX
        ],
        &[1, 9],
        get_similar_videos_column_locked,
        set_similar_videos_column_locked,
        get_similar_videos_column_size,
        set_similar_videos_column_size,
        get_similar_videos_column_weights,
        set_similar_videos_column_weights
    ),
    (
        "similar_music",
        [
            SEL_PX, SIZE_PX, NAME_PX, SMALL_PX, SMALL_PX, SMALL_PX, SMALL_PX, SMALL_PX, SMALL_PX, PATH_PX, MOD_PX
        ],
        &[1, 10],
        get_similar_music_column_locked,
        set_similar_music_column_locked,
        get_similar_music_column_size,
        set_similar_music_column_size,
        get_similar_music_column_weights,
        set_similar_music_column_weights
    ),
    (
        "invalid_symlink",
        [SEL_PX, NAME_PX, PATH_PX, PATH_PX, MOD_PX],
        &[4],
        get_invalid_symlink_column_locked,
        set_invalid_symlink_column_locked,
        get_invalid_symlink_column_size,
        set_invalid_symlink_column_size,
        get_invalid_symlink_column_weights,
        set_invalid_symlink_column_weights
    ),
    (
        "broken_files",
        [SEL_PX, NAME_PX, PATH_PX, 200.0, SIZE_PX, 100.0, MOD_PX],
        &[4, 5, 6],
        get_broken_files_column_locked,
        set_broken_files_column_locked,
        get_broken_files_column_size,
        set_broken_files_column_size,
        get_broken_files_column_weights,
        set_broken_files_column_weights
    ),
    (
        "bad_extensions",
        [SEL_PX, NAME_PX, PATH_PX, 40.0, 200.0],
        &[],
        get_bad_extensions_column_locked,
        set_bad_extensions_column_locked,
        get_bad_extensions_column_size,
        set_bad_extensions_column_size,
        get_bad_extensions_column_weights,
        set_bad_extensions_column_weights
    ),
    (
        "exif_remover",
        [SEL_PX, SIZE_PX, NAME_PX, PATH_PX, 300.0, MOD_PX],
        &[1, 5],
        get_exif_remover_column_locked,
        set_exif_remover_column_locked,
        get_exif_remover_column_size,
        set_exif_remover_column_size,
        get_exif_remover_column_weights,
        set_exif_remover_column_weights
    ),
    (
        "video_optimizer",
        [
            SEL_PX, SIZE_PX, NAME_PX, PATH_PX, 100.0, 120.0, 160.0, 90.0, 100.0, MOD_PX
        ],
        &[1, 9],
        get_video_optimizer_column_locked,
        set_video_optimizer_column_locked,
        get_video_optimizer_column_size,
        set_video_optimizer_column_size,
        get_video_optimizer_column_weights,
        set_video_optimizer_column_weights
    ),
    (
        "bad_names",
        [SEL_PX, NAME_PX, 250.0, PATH_PX],
        &[],
        get_bad_names_column_locked,
        set_bad_names_column_locked,
        get_bad_names_column_size,
        set_bad_names_column_size,
        get_bad_names_column_weights,
        set_bad_names_column_weights
    ),
    (
        "file_search",
        [SEL_PX, ICON_PX, NAME_PX, PATH_PX, SIZE_PX, MOD_PX],
        &[1, 4, 5],
        get_file_search_column_locked,
        set_file_search_column_locked,
        get_file_search_column_size,
        set_file_search_column_size,
        get_file_search_column_weights,
        set_file_search_column_weights
    ),
);

// File Search has a table of its own, but is not one of the scan tools counted by TOOLS_NUMBER
const FILE_SEARCH_TABLES: usize = 1;
const _: () = assert!(COLUMN_TABLES_NUMBER == czkawka_core::TOOLS_NUMBER + FILE_SEARCH_TABLES);
