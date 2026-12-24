use std::thread;

use czkawka_core::{
    common::{
        consts::DEFAULT_THREAD_SIZE,
        split_path,
        tool_data::CommonData,
        traits::{ResultEntry, Search},
    },
    tools::{
        exif_remover,
        exif_remover::{ExifEntry, ExifRemover, ExifRemoverParameters},
    },
};
use humansize::{BINARY, format_size};
use rayon::prelude::*;
use slint::{SharedString, Weak};

use crate::{
    ActiveTab, MainWindow,
    common::{MAX_INT_DATA_EXIF_REMOVER, MAX_STR_DATA_EXIF_REMOVER, split_u64_into_i32s},
    connect_scan::{
        MessagesData, PlainRow, RowContent, ScanData, finish_scan, flat_rows, get_dt_timestamp_string,
        get_text_messages, reset_selection_at_end, rows_into_model, set_common_settings, set_tab_info_text,
    },
    flk,
};

pub(crate) fn scan_exif_remover(a: Weak<MainWindow>, sd: ScanData) {
    thread::Builder::new()
        .stack_size(DEFAULT_THREAD_SIZE)
        .spawn(move || {
            // Parse ignored tags from comma-separated string, trimming whitespace
            let ignored_tags: Vec<String> = sd
                .custom_settings
                .ignored_exif_tags
                .split(',')
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect();

            let params = ExifRemoverParameters::new(ignored_tags);
            let mut tool = ExifRemover::new(params);
            set_common_settings(&mut tool, &sd.custom_settings);
            tool.search(&sd.stop_flag, Some(&sd.progress_sender));

            let mut vector = tool.get_exif_files().clone();
            let (critical, messages) = get_text_messages(&tool);

            vector.par_sort_unstable_by(|a, b| b.exif_tags.len().cmp(&a.exif_tags.len()));

            let info = tool.get_information();
            let stopped_search = tool.get_stopped_search();
            sd.shared_models
                .lock()
                .expect("Mutex poisoned")
                .shared_exif_remover_state = Some(tool);

            let messages_data = MessagesData { critical, messages };

            let rows = flat_rows(vector, prepare_data_model_exif_remover);
            a.upgrade_in_event_loop(move |app| {
                write_exif_remover_results(&app, rows, messages_data, info, sd, stopped_search);
            })
        })
        .expect("Cannot start thread - not much we can do here");
}
fn write_exif_remover_results(
    app: &MainWindow,
    rows: Vec<PlainRow>,
    messages_data: MessagesData,
    info: exif_remover::Info,
    sd: ScanData,
    stopped_search: bool,
) {
    let scanning_time_str = crate::screenshots::scan_time(info.scanning_time);
    let items_found = info.number_of_files_with_exif;

    app.set_exif_remover_model(rows_into_model(rows));
    if let Some(critical) = messages_data.critical {
        finish_scan(app, ActiveTab::ExifRemover, critical.into());
    } else {
        if !stopped_search && sd.basic_settings.play_audio_on_scan_completion {
            sd.audio_player.play_scan_completed();
        }
        let result_message = flk!(
            "rust_found_exif_files",
            items_found = items_found,
            time = scanning_time_str
        );
        if !stopped_search && sd.basic_settings.show_notification_on_scan_completion {
            crate::notification_manager::send_scan_completed_notification("EXIF Remover", &result_message);
        }
        finish_scan(app, ActiveTab::ExifRemover, result_message.into());
    }
    set_tab_info_text(app, ActiveTab::ExifRemover, messages_data.messages);
    reset_selection_at_end(app, ActiveTab::ExifRemover);
}

fn prepare_data_model_exif_remover(fe: ExifEntry) -> RowContent {
    let (directory, file) = split_path(&fe.path);
    let size_str = format_size(fe.size, BINARY);
    let exif_tags = format!(
        "{} ({})",
        fe.exif_tags.len(),
        fe.exif_tags
            .iter()
            .map(|item_tag| item_tag.name.clone())
            .collect::<Vec<String>>()
            .join(", ")
    );
    let exif_groups_name = fe
        .exif_tags
        .iter()
        .map(|item_tag| item_tag.group.clone())
        .collect::<Vec<String>>()
        .join(",");
    let exif_tag_u16 = fe
        .exif_tags
        .iter()
        .map(|item_tag| item_tag.code.to_string())
        .collect::<Vec<String>>()
        .join(",");
    let data_model_str_arr: [SharedString; MAX_STR_DATA_EXIF_REMOVER] = [
        size_str.into(),
        file.into(),
        directory.into(),
        exif_tags.into(),
        get_dt_timestamp_string(fe.get_modified_date()).into(),
        exif_groups_name.into(),
        exif_tag_u16.into(),
    ];
    let data_model_str = data_model_str_arr.to_vec();
    let modification_split = split_u64_into_i32s(fe.get_modified_date());
    let size_split = split_u64_into_i32s(fe.size);
    let data_model_int_arr: [i32; MAX_INT_DATA_EXIF_REMOVER] = [
        modification_split.0,
        modification_split.1,
        size_split.0,
        size_split.1,
        fe.exif_tags.len() as i32,
    ];
    let data_model_int = data_model_int_arr.to_vec();
    (data_model_str, data_model_int)
}
