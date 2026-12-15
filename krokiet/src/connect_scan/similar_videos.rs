use std::thread;

use czkawka_core::{
    common::{
        consts::DEFAULT_THREAD_SIZE,
        split_path, split_path_compare,
        tool_data::CommonData,
        traits::{ResultEntry, Search},
    },
    tools::{
        similar_videos,
        similar_videos::{
            SimilarVideos, SimilarVideosParameters, VideosEntry,
            core::{format_bitrate_opt, format_duration_opt},
        },
    },
};
use humansize::{BINARY, format_size};
use rayon::prelude::*;
use slint::{SharedString, Weak};

use crate::{
    ActiveTab, MainWindow,
    common::{MAX_INT_DATA_SIMILAR_VIDEOS, MAX_STR_DATA_SIMILAR_VIDEOS, split_u64_into_i32s},
    connect_scan::{
        MessagesData, PlainRow, RowContent, ScanData, finish_scan, get_dt_timestamp_string, get_text_messages,
        grouped_rows, reset_selection_at_end, rows_into_model, set_common_settings, set_tab_info_text,
    },
    flk,
};

pub(crate) fn scan_similar_videos(a: Weak<MainWindow>, sd: ScanData) {
    thread::Builder::new()
        .stack_size(DEFAULT_THREAD_SIZE)
        .spawn(move || {
            let params = SimilarVideosParameters::new(
                sd.custom_settings.similar_videos_sub_similarity,
                sd.custom_settings.similar_videos_sub_ignore_same_size,
                sd.custom_settings.similar_videos_sub_ignore_same_resolution,
                sd.custom_settings.similar_videos_skip_forward_amount,
                sd.custom_settings.similar_videos_vid_hash_duration,
                sd.custom_settings.similar_videos_crop_detect,
                sd.custom_settings.similar_videos_window_count,
                sd.custom_settings.similar_videos_duration_tolerance_pct as f64,
                sd.custom_settings.similar_videos_min_matching_windows as f64,
                sd.custom_settings.similar_videos_subclip_min_match as f64,
                sd.custom_settings.video_thumbnails_generate,
                sd.custom_settings.video_thumbnails_percentage,
                sd.custom_settings.video_thumbnails_generate_grid,
                sd.custom_settings.video_thumbnails_grid_tiles_per_side,
                sd.custom_settings.similar_videos_audio_check_content,
                sd.custom_settings.similar_videos_audio_similarity_percent as f64,
                sd.custom_settings.similar_videos_audio_maximum_difference as f64,
                sd.custom_settings.similar_videos_audio_length_ratio as f64,
                sd.custom_settings.similar_videos_audio_min_duration_seconds,
            );
            let mut tool = SimilarVideos::new(params);
            set_common_settings(&mut tool, &sd.custom_settings);

            tool.search(&sd.stop_flag, Some(&sd.progress_sender));

            let (critical, messages) = get_text_messages(&tool);

            let mut vector: Vec<_> = if tool.get_use_reference() {
                tool.get_similar_videos_referenced()
                    .iter()
                    .cloned()
                    .map(|(original, others)| (Some(original), others))
                    .collect()
            } else {
                tool.get_similar_videos()
                    .iter()
                    .cloned()
                    .map(|items| (None, items))
                    .collect()
            };
            for (_first_entry, vec_fe) in &mut vector {
                vec_fe.par_sort_unstable_by(|a, b| match a.size.cmp(&b.size) {
                    std::cmp::Ordering::Equal => split_path_compare(a.path.as_path(), b.path.as_path()),
                    std::cmp::Ordering::Less => std::cmp::Ordering::Greater,
                    std::cmp::Ordering::Greater => std::cmp::Ordering::Less,
                });
            }
            vector.sort_by_key(|(_header, vc)| u64::MAX - vc.iter().map(|e| e.size).sum::<u64>()); // Also sorts by size, to show the biggest groups first

            let info = tool.get_information();
            let stopped_search = tool.get_stopped_search();
            let items_found = info.number_of_duplicates;
            let groups = info.number_of_groups;
            sd.shared_models
                .lock()
                .expect("Mutex poisoned")
                .shared_similar_videos_state = Some(tool);

            let messages_data = MessagesData { critical, messages };

            let rows = grouped_rows(vector, prepare_data_model_similar_videos);
            a.upgrade_in_event_loop(move |app| {
                write_similar_videos_results(&app, rows, messages_data, info, sd, stopped_search, items_found, groups);
            })
        })
        .expect("Cannot start thread - not much we can do here");
}
fn write_similar_videos_results(
    app: &MainWindow,
    rows: Vec<PlainRow>,
    messages_data: MessagesData,
    info: similar_videos::Info,
    sd: ScanData,
    stopped_search: bool,
    items_found: usize,
    groups: usize,
) {
    let scanning_time_str = crate::screenshots::scan_time(info.scanning_time);

    app.set_similar_videos_model(rows_into_model(rows));
    if let Some(critical) = messages_data.critical {
        finish_scan(app, ActiveTab::SimilarVideos, critical.into());
    } else {
        if !stopped_search && sd.basic_settings.play_audio_on_scan_completion {
            sd.audio_player.play_scan_completed();
        }
        let result_message = flk!(
            "rust_found_similar_videos",
            items_found = items_found,
            groups = groups,
            time = scanning_time_str
        );
        if !stopped_search && sd.basic_settings.show_notification_on_scan_completion {
            crate::notification_manager::send_scan_completed_notification("Similar Videos", &result_message);
        }
        finish_scan(app, ActiveTab::SimilarVideos, result_message.into());
    }
    set_tab_info_text(app, ActiveTab::SimilarVideos, messages_data.messages);
    reset_selection_at_end(app, ActiveTab::SimilarVideos);
}
fn prepare_data_model_similar_videos(fe: VideosEntry) -> RowContent {
    let (directory, file) = split_path(fe.get_path());
    let bitrate = format_bitrate_opt(fe.bitrate);
    let fps = fe.fps.map_or_default(|e| format!("{e:.2}"));
    let codec = fe.codec.clone().unwrap_or_default();
    let dimensions = if let (Some(w), Some(h)) = (fe.width, fe.height) {
        format!("{w}x{h}")
    } else {
        String::new()
    };
    let preview_path = fe
        .thumbnail_path
        .as_ref()
        .map_or_default(|e| e.to_string_lossy().to_string());
    let duration = format_duration_opt(fe.duration);
    let data_model_str_arr: [SharedString; MAX_STR_DATA_SIMILAR_VIDEOS] = [
        format_size(fe.size, BINARY).into(),
        file.into(),
        directory.into(),
        dimensions.into(),
        duration.into(),
        bitrate.into(),
        fps.into(),
        codec.into(),
        get_dt_timestamp_string(fe.get_modified_date()).into(),
        preview_path.into(),
    ];
    let data_model_str = data_model_str_arr.to_vec();
    let modification_split = split_u64_into_i32s(fe.get_modified_date());
    let size_split = split_u64_into_i32s(fe.size);
    let bitrate_split = split_u64_into_i32s(fe.bitrate.unwrap_or(0));
    let duration_i32 = fe.duration.map_or(0, |d| (d * 100.0) as i32);
    let fps_i32 = fe.fps.map_or(0, |f| (f * 100.0) as i32);
    let dimension = fe
        .width
        .and_then(|w| fe.height.map(|h| w as i32 * h as i32))
        .unwrap_or_default();
    let data_model_int_arr: [i32; MAX_INT_DATA_SIMILAR_VIDEOS] = [
        modification_split.0,
        modification_split.1,
        size_split.0,
        size_split.1,
        bitrate_split.0,
        bitrate_split.1,
        duration_i32,
        fps_i32,
        dimension,
    ];
    let data_model_int = data_model_int_arr.to_vec();
    (data_model_str, data_model_int)
}
