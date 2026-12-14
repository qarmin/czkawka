use std::thread;

use czkawka_core::{
    common::{
        consts::DEFAULT_THREAD_SIZE,
        format_time,
        model::FileEntry,
        split_path,
        tool_data::CommonData,
        traits::{ResultEntry, Search},
    },
    tools::{
        big_file,
        big_file::{BigFile, BigFileParameters, SearchMode},
    },
};
use humansize::{BINARY, format_size};
use rayon::prelude::*;
use slint::{SharedString, Weak};

use crate::{
    ActiveTab, MainWindow,
    common::{MAX_INT_DATA_BIG_FILES, MAX_STR_DATA_BIG_FILES, split_u64_into_i32s},
    connect_scan::{
        MessagesData, PlainRow, RowContent, ScanData, finish_scan, flat_rows, get_dt_timestamp_string,
        get_text_messages, reset_selection_at_end, rows_into_model, set_common_settings, set_tab_info_text,
    },
    flk,
};

pub(crate) fn scan_big_files(a: Weak<MainWindow>, sd: ScanData) {
    thread::Builder::new()
        .stack_size(DEFAULT_THREAD_SIZE)
        .spawn(move || {
            let big_files_mode = sd.combo_box_items.biggest_files_method.value;
            let params = BigFileParameters::new(
                sd.custom_settings.biggest_files_sub_number_of_files as usize,
                big_files_mode,
            );
            let mut tool = BigFile::new(params);

            set_common_settings(&mut tool, &sd.custom_settings);
            tool.search(&sd.stop_flag, Some(&sd.progress_sender));

            let mut vector = tool.get_big_files().clone();
            let (critical, messages) = get_text_messages(&tool);

            if big_files_mode == SearchMode::BiggestFiles {
                vector.par_sort_unstable_by_key(|fe| u64::MAX - fe.size);
            } else {
                vector.par_sort_unstable_by_key(|fe| fe.size);
            }

            let info = tool.get_information();
            let stopped_search = tool.get_stopped_search();
            let files_size = tool.get_big_files().iter().map(|f| f.size).sum::<u64>();
            sd.shared_models.lock().expect("Mutex poisoned").shared_big_files_state = Some(tool);

            let messages_data = MessagesData { critical, messages };

            let rows = flat_rows(vector, prepare_data_model_big_files);
            a.upgrade_in_event_loop(move |app| {
                write_big_files_results(&app, rows, messages_data, info, sd, stopped_search, files_size);
            })
        })
        .expect("Cannot start thread - not much we can do here");
}
fn write_big_files_results(
    app: &MainWindow,
    rows: Vec<PlainRow>,
    messages_data: MessagesData,
    info: big_file::Info,
    sd: ScanData,
    stopped_search: bool,
    files_size: u64,
) {
    let scanning_time_str = format_time(info.scanning_time);
    let items_found = info.number_of_real_files;

    app.set_big_files_model(rows_into_model(rows));
    if let Some(critical) = messages_data.critical {
        finish_scan(app, ActiveTab::BigFiles, critical.into());
    } else {
        if !stopped_search && sd.basic_settings.play_audio_on_scan_completion {
            sd.audio_player.play_scan_completed();
        }
        let result_message = flk!(
            "rust_found_big_files",
            items_found = items_found,
            time = scanning_time_str,
            size = format_size(files_size, BINARY)
        );
        if !stopped_search && sd.basic_settings.show_notification_on_scan_completion {
            crate::notification_manager::send_scan_completed_notification("Biggest Files", &result_message);
        }
        finish_scan(app, ActiveTab::BigFiles, result_message.into());
    }
    set_tab_info_text(app, ActiveTab::BigFiles, messages_data.messages);
    reset_selection_at_end(app, ActiveTab::BigFiles);
}

fn prepare_data_model_big_files(fe: FileEntry) -> RowContent {
    let (directory, file) = split_path(&fe.path);
    let data_model_str_arr: [SharedString; MAX_STR_DATA_BIG_FILES] = [
        format_size(fe.size, BINARY).into(),
        file.into(),
        directory.into(),
        get_dt_timestamp_string(fe.modified_date).into(),
    ];
    let data_model_str = data_model_str_arr.to_vec();
    let modification_split = split_u64_into_i32s(fe.get_modified_date());
    let size_split = split_u64_into_i32s(fe.size);
    let data_model_int_arr: [i32; MAX_INT_DATA_BIG_FILES] =
        [modification_split.0, modification_split.1, size_split.0, size_split.1];
    let data_model_int = data_model_int_arr.to_vec();
    (data_model_str, data_model_int)
}
