#![allow(clippy::needless_pass_by_value)]

mod bad_extensions;
mod bad_names;
mod big_files;
mod broken_files;
mod disk_usage;
mod duplicate;
mod empty_files;
mod empty_folders;
mod exif_remover;
mod file_search;
mod invalid_symlinks;
mod rows;
mod same_music;
mod similar_images;
mod similar_videos;
mod tab_state;
mod temporary_files;
mod video_optimizer;

use std::sync::{Arc, Mutex, atomic::AtomicBool};

use chrono::{Local, TimeZone, Utc};
use crossbeam_channel::{Sender, unbounded};
use czkawka_core::{
    common::{progress_data::ProgressData, tool_data::CommonData},
    helpers::messages::MessageLimit,
    tools::disk_usage::ContentDetection,
};
use slint::ComponentHandle;

pub(crate) use crate::connect_scan::{
    rows::{PlainRow, RowContent, flat_rows, grouped_rows, rows_into_model},
    tab_state::{
        ScanSessions, any_scan_running, finish_scan, init_tab_scans, mark_stop_requested, refresh_active_scan,
        set_tab_info_text,
    },
};
use crate::{
    ActiveTab, DiskUsageState, FileSearchState, MainWindow,
    audio_player::AudioPlayer,
    common::{check_if_all_included_dirs_are_referenced, check_if_there_are_any_included_folders},
    connect_row_selection::{checker::set_number_of_enabled_items, reset_selection},
    connect_scan::{
        bad_extensions::scan_bad_extensions,
        bad_names::scan_bad_names,
        big_files::scan_big_files,
        broken_files::scan_broken_files,
        disk_usage::scan_disk_usage,
        duplicate::scan_duplicates,
        empty_files::scan_empty_files,
        empty_folders::scan_empty_folders,
        exif_remover::scan_exif_remover,
        file_search::scan_file_search,
        invalid_symlinks::scan_invalid_symlinks,
        same_music::scan_similar_music,
        similar_images::scan_similar_images,
        similar_videos::scan_similar_videos,
        tab_state::{spawn_progress_forwarder, start_scan},
        temporary_files::scan_temporary_files,
        video_optimizer::scan_video_optimizer,
    },
    flk,
    settings::{
        collect_base_settings, collect_combo_box_settings, collect_settings,
        model::{BasicSettings, ComboBoxItems, SettingsCustom},
    },
    shared_models::SharedModels,
};

pub struct ScanData {
    pub progress_sender: Sender<ProgressData>,
    pub stop_flag: Arc<AtomicBool>,
    pub custom_settings: SettingsCustom,
    pub basic_settings: BasicSettings,
    pub combo_box_items: ComboBoxItems,
    pub shared_models: Arc<Mutex<SharedModels>>,
    pub audio_player: Arc<AudioPlayer>,
    pub disk_usage_content_detection: ContentDetection,
    pub disk_usage_ignore_excluded_items: bool,
    pub disk_usage_ignore_excluded_directories: bool,
    pub file_search_content_detection: ContentDetection,
    pub file_search_ignore_excluded_items: bool,
    pub file_search_ignore_excluded_directories: bool,
}

pub struct MessagesData {
    pub critical: Option<String>,
    pub messages: String,
}

pub(crate) fn connect_scan_button(
    app: &MainWindow,
    sessions: ScanSessions,
    shared_models: Arc<Mutex<SharedModels>>,
    audio_player: Arc<AudioPlayer>,
) {
    let a = app.as_weak();
    app.on_scan_starting(move |active_tab| {
        let app = a.upgrade().expect("Failed to upgrade app :(");

        if !check_if_there_are_any_included_folders(&app) {
            finish_scan(&app, active_tab, flk!("rust_no_included_paths").into());
            return;
        }

        if check_if_all_included_dirs_are_referenced(&app) {
            finish_scan(&app, active_tab, flk!("rust_all_paths_referenced").into());
            return;
        }

        let custom_settings = collect_settings(&app);
        let combo_box_items = collect_combo_box_settings(&app);

        if active_tab == ActiveTab::SimilarMusic && same_music::no_tags_selected(&custom_settings, &combo_box_items) {
            finish_scan(&app, active_tab, flk!("rust_no_music_tags_selected").into());
            return;
        }

        let (progress_sender, progress_receiver) = unbounded();
        let (stop_flag, scan_id) = sessions.register(active_tab);
        start_scan(&app, active_tab, scan_id);
        spawn_progress_forwarder(app.as_weak(), active_tab, scan_id, progress_receiver);

        let basic_settings = collect_base_settings(&app);

        let cloned_model = Arc::clone(&shared_models);

        let a = app.as_weak();
        let audio_player_clone = Arc::clone(&audio_player);

        let scan_data = ScanData {
            progress_sender,
            stop_flag,
            custom_settings,
            basic_settings,
            combo_box_items,
            shared_models: cloned_model,
            audio_player: audio_player_clone,
            disk_usage_content_detection: content_detection_from_index(
                app.global::<DiskUsageState>().get_content_detection_index(),
            ),
            disk_usage_ignore_excluded_items: app.global::<DiskUsageState>().get_ignore_excluded_items(),
            disk_usage_ignore_excluded_directories: app.global::<DiskUsageState>().get_ignore_excluded_directories(),
            file_search_content_detection: content_detection_from_index(
                app.global::<FileSearchState>().get_content_detection_index(),
            ),
            file_search_ignore_excluded_items: app.global::<FileSearchState>().get_ignore_excluded_items(),
            file_search_ignore_excluded_directories: app.global::<FileSearchState>().get_ignore_excluded_directories(),
        };

        match active_tab {
            ActiveTab::DuplicateFiles => scan_duplicates(a, scan_data),
            ActiveTab::EmptyFolders => scan_empty_folders(a, scan_data),
            ActiveTab::BigFiles => scan_big_files(a, scan_data),
            ActiveTab::EmptyFiles => scan_empty_files(a, scan_data),
            ActiveTab::SimilarImages => scan_similar_images(a, scan_data),
            ActiveTab::SimilarVideos => scan_similar_videos(a, scan_data),
            ActiveTab::SimilarMusic => scan_similar_music(a, scan_data),
            ActiveTab::InvalidSymlinks => scan_invalid_symlinks(a, scan_data),
            ActiveTab::BadExtensions => scan_bad_extensions(a, scan_data),
            ActiveTab::BadNames => scan_bad_names(a, scan_data),
            ActiveTab::BrokenFiles => scan_broken_files(a, scan_data),
            ActiveTab::TemporaryFiles => scan_temporary_files(a, scan_data),
            ActiveTab::ExifRemover => scan_exif_remover(a, scan_data),
            ActiveTab::VideoOptimizer => scan_video_optimizer(a, scan_data),
            ActiveTab::DiskUsage => scan_disk_usage(a, scan_data),
            ActiveTab::FileSearch => scan_file_search(a, scan_data),
            ActiveTab::Settings | ActiveTab::About => panic!("Button should be disabled"),
        }
    });
}

/// A stopped File Search or Disk Usage scan lists only what was read so far, so its sizes and counts are not exact.
fn warn_if_incomplete(summary: String, stopped_search: bool) -> String {
    if stopped_search {
        flk!("rust_scan_stopped_incomplete", summary = summary)
    } else {
        summary
    }
}

fn get_dt_timestamp_string(timestamp: u64) -> String {
    let dt_local = Utc
        .timestamp_opt(timestamp as i64, 0)
        .single()
        .unwrap_or_default()
        .with_timezone(&Local);
    dt_local.format("%Y-%m-%d %H:%M:%S").to_string()
}

////////////////////////////////////////// Common

fn reset_selection_at_end(app: &MainWindow, active_tab: ActiveTab) {
    reset_selection(app, active_tab, true);
    set_number_of_enabled_items(app, active_tab, 0);
}

fn get_text_messages<T>(component: &T) -> (Option<String>, String)
where
    T: CommonData,
{
    let text_messages = component.get_text_messages();
    (
        text_messages.critical.clone(),
        text_messages.create_messages_text(MessageLimit::NoLimit),
    )
}

fn set_common_settings<T>(component: &mut T, custom_settings: &SettingsCustom)
where
    T: CommonData,
{
    component.set_included_paths(custom_settings.included_paths.clone());
    component.set_reference_paths(custom_settings.included_paths_referenced.clone());
    component.set_excluded_paths(custom_settings.excluded_paths.clone());
    component.set_recursive_search(custom_settings.recursive_search);
    component.set_minimal_file_size(custom_settings.minimum_file_size as u64 * 1024);
    component.set_maximal_file_size(custom_settings.maximum_file_size as u64 * 1024);
    component.set_allowed_extensions(
        custom_settings
            .allowed_extensions
            .split(',')
            .map(str::to_string)
            .collect(),
    );
    component.set_excluded_extensions(
        custom_settings
            .excluded_extensions
            .split(',')
            .map(str::to_string)
            .collect(),
    );
    component.set_excluded_items(custom_settings.excluded_items.split(',').map(str::to_string).collect());
    component.set_exclude_other_filesystems(custom_settings.ignore_other_file_systems);
    component.set_use_cache(custom_settings.use_cache);
    component.set_save_also_as_json(custom_settings.save_also_as_json);
    component.set_delete_outdated_cache(custom_settings.delete_outdated_cache_entries);
    component.set_hide_hard_links(custom_settings.hide_hard_links);
}

fn content_detection_from_index(index: i32) -> ContentDetection {
    match index {
        0 => ContentDetection::ExtensionOnly,
        2 => ContentDetection::AllFiles,
        _ => ContentDetection::LargeFiles,
    }
}
