use std::thread;

use czkawka_core::{
    common::{
        consts::DEFAULT_THREAD_SIZE,
        format_time,
        model::FileEntry,
        split_path, split_path_compare,
        tool_data::CommonData,
        traits::{ResultEntry, Search},
    },
    tools::{
        empty_files,
        empty_files::{EmptyFiles, EmptyFilesParameters},
    },
};
use humansize::{BINARY, format_size};
use rayon::prelude::*;
use slint::{SharedString, Weak};

use crate::{
    ActiveTab, MainWindow,
    common::{MAX_INT_DATA_EMPTY_FILES, MAX_STR_DATA_EMPTY_FILES, split_u64_into_i32s},
    connect_scan::{
        MessagesData, PlainRow, RowContent, ScanData, finish_scan, flat_rows, get_dt_timestamp_string,
        get_text_messages, reset_selection_at_end, rows_into_model, set_common_settings, set_tab_info_text,
    },
    flk,
};

pub(crate) fn scan_empty_files(a: Weak<MainWindow>, sd: ScanData) {
    thread::Builder::new()
        .stack_size(DEFAULT_THREAD_SIZE)
        .spawn(move || {
            let params = EmptyFilesParameters {
                search_zero_byte_content_files: sd.custom_settings.empty_files_sub_zero_byte_content
                    || sd.custom_settings.empty_files_sub_non_printable_content,
                search_non_printable_content_files: sd.custom_settings.empty_files_sub_non_printable_content,
            };
            let mut tool = EmptyFiles::new(params);
            set_common_settings(&mut tool, &sd.custom_settings);
            tool.search(&sd.stop_flag, Some(&sd.progress_sender));

            let mut vector = tool.get_empty_files().clone();
            let (critical, messages) = get_text_messages(&tool);

            vector.par_sort_unstable_by(|a, b| split_path_compare(a.path.as_path(), b.path.as_path()));

            let info = tool.get_information();
            let stopped_search = tool.get_stopped_search();
            sd.shared_models
                .lock()
                .expect("Mutex poisoned")
                .shared_empty_files_state = Some(tool);

            let messages_data = MessagesData { critical, messages };

            let rows = flat_rows(vector, prepare_data_model_empty_files);
            a.upgrade_in_event_loop(move |app| {
                write_empty_files_results(&app, rows, messages_data, info, sd, stopped_search);
            })
        })
        .expect("Cannot start thread - not much we can do here");
}
fn write_empty_files_results(
    app: &MainWindow,
    rows: Vec<PlainRow>,
    messages_data: MessagesData,
    info: empty_files::Info,
    sd: ScanData,
    stopped_search: bool,
) {
    let scanning_time_str = format_time(info.scanning_time);
    let items_found = info.number_of_empty_files;

    app.set_empty_files_model(rows_into_model(rows));
    if let Some(critical) = messages_data.critical {
        finish_scan(app, ActiveTab::EmptyFiles, critical.into());
    } else {
        if !stopped_search && sd.basic_settings.play_audio_on_scan_completion {
            sd.audio_player.play_scan_completed();
        }
        let result_message = flk!(
            "rust_found_empty_files",
            items_found = items_found,
            time = scanning_time_str
        );
        if !stopped_search && sd.basic_settings.show_notification_on_scan_completion {
            crate::notification_manager::send_scan_completed_notification("Empty Files", &result_message);
        }
        finish_scan(app, ActiveTab::EmptyFiles, result_message.into());
    }
    set_tab_info_text(app, ActiveTab::EmptyFiles, messages_data.messages);
    reset_selection_at_end(app, ActiveTab::EmptyFiles);
}

fn prepare_data_model_empty_files(fe: FileEntry) -> RowContent {
    let (directory, file) = split_path(fe.get_path());
    let data_model_str_arr: [SharedString; MAX_STR_DATA_EMPTY_FILES] = [
        format_size(fe.size, BINARY).into(),
        file.into(),
        directory.into(),
        get_dt_timestamp_string(fe.get_modified_date()).into(),
    ];
    let data_model_str = data_model_str_arr.to_vec();
    let modification_split = split_u64_into_i32s(fe.get_modified_date());
    let size_split = split_u64_into_i32s(fe.size);
    let data_model_int_arr: [i32; MAX_INT_DATA_EMPTY_FILES] =
        [modification_split.0, modification_split.1, size_split.0, size_split.1];
    let data_model_int = data_model_int_arr.to_vec();
    (data_model_str, data_model_int)
}
