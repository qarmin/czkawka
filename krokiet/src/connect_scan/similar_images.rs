use std::thread;

use czkawka_core::{
    common::{
        consts::DEFAULT_THREAD_SIZE,
        split_path,
        tool_data::CommonData,
        traits::{ResultEntry, Search},
    },
    tools::{
        similar_images,
        similar_images::{ImagesEntry, SimilarImages, SimilarImagesParameters, core::get_string_from_similarity},
    },
};
use humansize::{BINARY, format_size};
use rayon::prelude::*;
use slint::{SharedString, Weak};

use crate::{
    ActiveTab, MainWindow,
    common::{MAX_INT_DATA_SIMILAR_IMAGES, MAX_STR_DATA_SIMILAR_IMAGES, split_u64_into_i32s},
    connect_scan::{
        MessagesData, PlainRow, RowContent, ScanData, finish_scan, get_dt_timestamp_string, get_text_messages,
        grouped_rows, reset_selection_at_end, rows_into_model, set_common_settings, set_tab_info_text,
    },
    flk,
};

pub(crate) fn scan_similar_images(a: Weak<MainWindow>, sd: ScanData) {
    thread::Builder::new()
        .stack_size(DEFAULT_THREAD_SIZE)
        .spawn(move || {
            let hash_alg = sd.combo_box_items.image_hash_alg.value;
            let resize_algorithm = sd.combo_box_items.resize_algorithm.value;
            let geometric_invariance = sd.combo_box_items.image_geometric_invariance.value;
            let hash_size = sd
                .custom_settings
                .similar_images_sub_hash_size
                .parse()
                .unwrap_or_else(|_| {
                    panic!(
                        "Cannot parse hash size {}",
                        sd.custom_settings.similar_images_sub_hash_size
                    )
                });

            let params = SimilarImagesParameters::new(
                sd.custom_settings.similar_images_sub_similarity as u32,
                hash_size,
                hash_alg,
                resize_algorithm,
                sd.custom_settings.similar_images_sub_ignore_same_size,
                sd.custom_settings.similar_images_sub_ignore_same_resolution,
                geometric_invariance,
            );
            let mut tool = SimilarImages::new(params);

            set_common_settings(&mut tool, &sd.custom_settings);

            tool.search(&sd.stop_flag, Some(&sd.progress_sender));

            let (critical, messages) = get_text_messages(&tool);

            let mut vector: Vec<_> = if tool.get_use_reference() {
                tool.get_similar_images_referenced()
                    .iter()
                    .cloned()
                    .map(|(original, others)| (Some(original), others))
                    .collect()
            } else {
                tool.get_similar_images()
                    .iter()
                    .cloned()
                    .map(|items| (None, items))
                    .collect()
            };

            for (_first_entry, vec_fe) in &mut vector {
                vec_fe.par_sort_unstable_by_key(|e| (e.difference, u64::MAX - e.size));
            }
            vector.sort_by_key(|(_header, vc)| u64::MAX - vc.iter().map(|e| e.size).sum::<u64>()); // Also sorts by size, to show the biggest groups first

            let info = tool.get_information();
            let stopped_search = tool.get_stopped_search();
            let items_found = info.number_of_duplicates;
            let groups = info.number_of_groups;
            sd.shared_models
                .lock()
                .expect("Mutex poisoned")
                .shared_similar_images_state = Some(tool);

            let messages_data = MessagesData { critical, messages };

            let rows = grouped_rows(vector, |fe| prepare_data_model_similar_images(fe, hash_size));
            a.upgrade_in_event_loop(move |app| {
                write_similar_images_results(
                    &app,
                    rows,
                    messages_data,
                    info,
                    sd,
                    stopped_search,
                    hash_size,
                    items_found,
                    groups,
                );
            })
        })
        .expect("Cannot start thread - not much we can do here");
}
fn write_similar_images_results(
    app: &MainWindow,
    rows: Vec<PlainRow>,
    messages_data: MessagesData,
    info: similar_images::Info,
    sd: ScanData,
    stopped_search: bool,
    _hash_size: u8,
    items_found: usize,
    groups: usize,
) {
    let scanning_time_str = crate::screenshots::scan_time(info.scanning_time);

    app.set_similar_images_model(rows_into_model(rows));
    if let Some(critical) = messages_data.critical {
        finish_scan(app, ActiveTab::SimilarImages, critical.into());
    } else {
        if !stopped_search && sd.basic_settings.play_audio_on_scan_completion {
            sd.audio_player.play_scan_completed();
        }
        let result_message = flk!(
            "rust_found_similar_images",
            items_found = items_found,
            groups = groups,
            time = scanning_time_str
        );
        if !stopped_search && sd.basic_settings.show_notification_on_scan_completion {
            crate::notification_manager::send_scan_completed_notification("Similar Images", &result_message);
        }
        finish_scan(app, ActiveTab::SimilarImages, result_message.into());
    }
    set_tab_info_text(app, ActiveTab::SimilarImages, messages_data.messages);
    reset_selection_at_end(app, ActiveTab::SimilarImages);
}
fn prepare_data_model_similar_images(fe: ImagesEntry, hash_size: u8) -> RowContent {
    let (directory, file) = split_path(fe.get_path());
    let data_model_str_arr: [SharedString; MAX_STR_DATA_SIMILAR_IMAGES] = [
        get_string_from_similarity(fe.difference, hash_size).into(),
        format_size(fe.size, BINARY).into(),
        format!("{}x{}", fe.width, fe.height).into(),
        file.into(),
        directory.into(),
        get_dt_timestamp_string(fe.get_modified_date()).into(),
    ];
    let data_model_str = data_model_str_arr.to_vec();
    let modification_split = split_u64_into_i32s(fe.get_modified_date());
    let size_split = split_u64_into_i32s(fe.size);
    let data_model_int_arr: [i32; MAX_INT_DATA_SIMILAR_IMAGES] = [
        modification_split.0,
        modification_split.1,
        size_split.0,
        size_split.1,
        fe.width as i32,
        fe.height as i32,
        (fe.width as u64 * fe.height as u64) as i32, // Limited to 2000MP, but using u64, because in cache it can exceed i32
        fe.difference as i32,
    ];
    let data_model_int = data_model_int_arr.to_vec();
    (data_model_str, data_model_int)
}
