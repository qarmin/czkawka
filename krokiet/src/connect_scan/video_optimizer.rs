use std::thread;

use czkawka_core::{
    common::{consts::DEFAULT_THREAD_SIZE, split_path, tool_data::CommonData, traits::Search},
    tools::{
        similar_videos::core::{format_bitrate_opt, format_duration_opt},
        video_optimizer,
        video_optimizer::{
            VideoCropEntry, VideoCropParams, VideoOptimizer, VideoOptimizerMode, VideoOptimizerParameters,
            VideoTranscodeEntry, VideoTranscodeParams,
        },
    },
};
use humansize::{BINARY, format_size};
use log::error;
use rayon::prelude::*;
use slint::{SharedString, Weak};

use crate::{
    ActiveTab, MainWindow,
    common::{MAX_INT_DATA_VIDEO_OPTIMIZER, MAX_STR_DATA_VIDEO_OPTIMIZER, split_u64_into_i32s},
    connect_scan::{
        MessagesData, PlainRow, RowContent, ScanData, finish_scan, flat_rows, get_dt_timestamp_string,
        get_text_messages, reset_selection_at_end, rows_into_model, set_common_settings, set_tab_info_text,
    },
    flk,
};

pub(crate) fn scan_video_optimizer(a: Weak<MainWindow>, sd: ScanData) {
    thread::Builder::new()
        .stack_size(DEFAULT_THREAD_SIZE)
        .spawn(move || {
            let video_optimizer_mode = sd.combo_box_items.video_optimizer_mode.value;
            let params = if video_optimizer_mode == VideoOptimizerMode::VideoCrop {
                let crop_detect = sd.combo_box_items.video_optimizer_crop_type.value;
                let params = VideoCropParams::with_custom_params(
                    crop_detect,
                    sd.custom_settings.video_optimizer_black_pixel_threshold,
                    sd.custom_settings.video_optimizer_black_bar_min_percentage,
                    sd.custom_settings.video_optimizer_max_samples,
                    sd.custom_settings.video_optimizer_min_crop_size,
                    sd.custom_settings.video_thumbnails_generate,
                    sd.custom_settings.video_thumbnails_percentage,
                    sd.custom_settings.video_thumbnails_generate_grid,
                    sd.custom_settings.video_thumbnails_grid_tiles_per_side,
                );
                VideoOptimizerParameters::VideoCrop(params)
            } else {
                let excluded_codecs: Vec<String> = sd
                    .custom_settings
                    .video_optimizer_excluded_codecs
                    .split(',')
                    .map(|s| s.trim().to_lowercase())
                    .filter(|s| !s.is_empty())
                    .collect();
                let params = VideoTranscodeParams::new(
                    excluded_codecs,
                    sd.custom_settings.video_thumbnails_generate,
                    sd.custom_settings.video_thumbnails_percentage,
                    sd.custom_settings.video_thumbnails_generate_grid,
                    sd.custom_settings.video_thumbnails_grid_tiles_per_side,
                );
                VideoOptimizerParameters::VideoTranscode(params)
            };

            let is_crop_mode = matches!(params, VideoOptimizerParameters::VideoCrop(_));

            let mut tool = VideoOptimizer::new(params);
            set_common_settings(&mut tool, &sd.custom_settings);

            tool.search(&sd.stop_flag, Some(&sd.progress_sender));

            let (critical, messages) = get_text_messages(&tool);

            let info = tool.get_information();
            let stopped_search = tool.get_stopped_search();

            if is_crop_mode {
                let video_crop_entries = tool.get_video_crop_entries().clone();
                sd.shared_models
                    .lock()
                    .expect("Mutex poisoned")
                    .shared_video_optimizer_state = Some(tool);

                let messages_data = MessagesData { critical, messages };

                let rows = video_crop_rows(video_crop_entries);
                a.upgrade_in_event_loop(move |app| {
                    write_video_optimizer_crop_results(&app, rows, messages_data, info, sd, stopped_search);
                })
            } else {
                let video_transcode_entries = tool.get_video_transcode_entries().clone();
                sd.shared_models
                    .lock()
                    .expect("Mutex poisoned")
                    .shared_video_optimizer_state = Some(tool);

                let messages_data = MessagesData { critical, messages };

                let rows = flat_rows(video_transcode_entries, prepare_data_model_video_optimizer_transcode);
                a.upgrade_in_event_loop(move |app| {
                    write_video_optimizer_transcode_results(&app, rows, messages_data, info, sd, stopped_search);
                })
            }
        })
        .expect("Cannot start thread - not much we can do here");
}

fn write_video_optimizer_transcode_results(
    app: &MainWindow,
    rows: Vec<PlainRow>,
    messages_data: MessagesData,
    info: video_optimizer::Info,
    sd: ScanData,
    stopped_search: bool,
) {
    let scanning_time_str = crate::screenshots::scan_time(info.scanning_time);
    let items_found = info.number_of_videos_to_transcode;

    app.set_video_optimizer_model(rows_into_model(rows));
    if let Some(critical) = messages_data.critical {
        finish_scan(app, ActiveTab::VideoOptimizer, critical.into());
    } else {
        if !stopped_search && sd.basic_settings.play_audio_on_scan_completion {
            sd.audio_player.play_scan_completed();
        }
        let result_message = flk!(
            "rust_found_video_optimizer",
            items_found = items_found,
            time = scanning_time_str
        );
        if !stopped_search && sd.basic_settings.show_notification_on_scan_completion {
            crate::notification_manager::send_scan_completed_notification("Video Optimizer", &result_message);
        }
        finish_scan(app, ActiveTab::VideoOptimizer, result_message.into());
    }
    set_tab_info_text(app, ActiveTab::VideoOptimizer, messages_data.messages);
    reset_selection_at_end(app, ActiveTab::VideoOptimizer);
}

fn write_video_optimizer_crop_results(
    app: &MainWindow,
    rows: Vec<PlainRow>,
    messages_data: MessagesData,
    info: video_optimizer::Info,
    sd: ScanData,
    stopped_search: bool,
) {
    let scanning_time_str = crate::screenshots::scan_time(info.scanning_time);
    let items_found = info.number_of_videos_to_crop;

    app.set_video_optimizer_model(rows_into_model(rows));
    if let Some(critical) = messages_data.critical {
        finish_scan(app, ActiveTab::VideoOptimizer, critical.into());
    } else {
        if !stopped_search && sd.basic_settings.play_audio_on_scan_completion {
            sd.audio_player.play_scan_completed();
        }
        let result_message = flk!(
            "rust_found_video_optimizer",
            items_found = items_found,
            time = scanning_time_str
        );
        if !stopped_search && sd.basic_settings.show_notification_on_scan_completion {
            crate::notification_manager::send_scan_completed_notification("Video Optimizer", &result_message);
        }
        finish_scan(app, ActiveTab::VideoOptimizer, result_message.into());
    }
    set_tab_info_text(app, ActiveTab::VideoOptimizer, messages_data.messages);
    reset_selection_at_end(app, ActiveTab::VideoOptimizer);
}

fn video_crop_rows(entries: Vec<VideoCropEntry>) -> Vec<PlainRow> {
    entries
        .into_par_iter()
        .filter_map(prepare_data_model_video_optimizer_crop)
        .map(PlainRow::item)
        .collect()
}

fn prepare_data_model_video_optimizer_transcode(fe: VideoTranscodeEntry) -> RowContent {
    let (directory, file) = split_path(&fe.path);
    let data_model_str_arr: [SharedString; MAX_STR_DATA_VIDEO_OPTIMIZER] = [
        format_size(fe.size, BINARY).into(),
        file.into(),
        directory.into(),
        fe.codec.into(),
        format!("{}x{}", fe.width, fe.height).into(),
        "-".into(),
        format_duration_opt(Some(fe.duration)).into(),
        format_bitrate_opt(fe.bitrate).into(),
        get_dt_timestamp_string(fe.modified_date).into(),
        fe.thumbnail_path
            .as_ref()
            .map_or_default(|e| e.to_string_lossy().to_string())
            .into(),
    ];
    let data_model_str = data_model_str_arr.to_vec();
    let modification_split = split_u64_into_i32s(fe.modified_date);
    let size_split = split_u64_into_i32s(fe.size);
    let bitrate_split = split_u64_into_i32s(fe.bitrate.unwrap_or(0));
    let duration_centiseconds = (fe.duration * 100.0) as i32;
    let dimension = fe.width as i32 * fe.height as i32; // Video dimension, limited to 16K vs 16K, so no overflow
    let data_model_int_arr: [i32; MAX_INT_DATA_VIDEO_OPTIMIZER] = [
        modification_split.0,
        modification_split.1,
        size_split.0,
        size_split.1,
        dimension,
        0,
        fe.width as i32,
        fe.height as i32,
        0,
        0,
        0,
        0,
        duration_centiseconds,
        bitrate_split.0,
        bitrate_split.1,
    ];
    let data_model_int = data_model_int_arr.to_vec();
    (data_model_str, data_model_int)
}

fn prepare_data_model_video_optimizer_crop(fe: VideoCropEntry) -> Option<RowContent> {
    let (directory, file) = split_path(&fe.path);
    let (left, top, right, bottom) = fe.new_image_dimensions;

    let (_width, _height, pixels_diff, dim_string) = if left > right || top > bottom {
        error!(
            "ERROR: Invalid rectangle coordinates in cache for file \"{}\": left={}, top={}, right={}, bottom={}. Skipping dimensions display.",
            fe.path.to_string_lossy(),
            left,
            top,
            right,
            bottom
        );
        return None;
    } else {
        let new_width = (right - left) as i32;
        let new_height = (bottom - top) as i32;
        let pixels_diff = fe.width * fe.height - new_width as u32 * new_height as u32;
        (
            new_width,
            new_height,
            pixels_diff,
            format!(
                "{}x{} ({}x{})",
                new_width,
                new_height,
                fe.width as i32 - new_width,
                fe.height as i32 - new_height
            ),
        )
    };

    let data_model_str_arr: [SharedString; MAX_STR_DATA_VIDEO_OPTIMIZER] = [
        format_size(fe.size, BINARY).into(),
        file.into(),
        directory.into(),
        fe.codec.into(),
        format!("{}x{}", fe.width, fe.height).into(),
        dim_string.into(),
        format_duration_opt(Some(fe.duration)).into(),
        format_bitrate_opt(fe.bitrate).into(),
        get_dt_timestamp_string(fe.modified_date).into(),
        fe.thumbnail_path
            .as_ref()
            .map_or_default(|e| e.to_string_lossy().to_string())
            .into(),
    ];
    let data_model_str = data_model_str_arr.to_vec();
    let modification_split = split_u64_into_i32s(fe.modified_date);
    let size_split = split_u64_into_i32s(fe.size);
    let bitrate_split = split_u64_into_i32s(fe.bitrate.unwrap_or(0));
    let duration_centiseconds = (fe.duration * 100.0) as i32;
    let dimension = fe.width as i32 * fe.height as i32;
    let data_model_int_arr: [i32; MAX_INT_DATA_VIDEO_OPTIMIZER] = [
        modification_split.0,
        modification_split.1,
        size_split.0,
        size_split.1,
        dimension,
        pixels_diff as i32,
        fe.width as i32,
        fe.height as i32,
        left as i32,
        top as i32,
        right as i32,
        bottom as i32,
        duration_centiseconds,
        bitrate_split.0,
        bitrate_split.1,
    ];
    let data_model_int = data_model_int_arr.to_vec();
    Some((data_model_str, data_model_int))
}
