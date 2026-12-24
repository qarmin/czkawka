use std::thread;

use czkawka_core::{
    common::{
        consts::DEFAULT_THREAD_SIZE,
        split_path, split_path_compare,
        tool_data::CommonData,
        traits::{ResultEntry, Search},
    },
    tools::{
        invalid_symlinks,
        invalid_symlinks::{InvalidSymlinks, SymlinksFileEntry},
    },
};
use rayon::prelude::*;
use slint::{SharedString, Weak};

use crate::{
    ActiveTab, MainWindow,
    common::{MAX_INT_DATA_INVALID_SYMLINKS, MAX_STR_DATA_INVALID_SYMLINKS, split_u64_into_i32s},
    connect_scan::{
        MessagesData, PlainRow, RowContent, ScanData, finish_scan, flat_rows, get_dt_timestamp_string,
        get_text_messages, reset_selection_at_end, rows_into_model, set_common_settings, set_tab_info_text,
    },
    flk,
};

pub(crate) fn scan_invalid_symlinks(a: Weak<MainWindow>, sd: ScanData) {
    thread::Builder::new()
        .stack_size(DEFAULT_THREAD_SIZE)
        .spawn(move || {
            let mut tool = InvalidSymlinks::new();
            set_common_settings(&mut tool, &sd.custom_settings);

            tool.search(&sd.stop_flag, Some(&sd.progress_sender));

            let mut vector = tool.get_invalid_symlinks().clone();
            let (critical, messages) = get_text_messages(&tool);

            vector.par_sort_unstable_by(|a, b| split_path_compare(a.path.as_path(), b.path.as_path()));

            let info = tool.get_information();
            let stopped_search = tool.get_stopped_search();
            sd.shared_models
                .lock()
                .expect("Mutex poisoned")
                .shared_same_invalid_symlinks = Some(tool);

            let messages_data = MessagesData { critical, messages };

            let rows = flat_rows(vector, prepare_data_model_invalid_symlinks);
            a.upgrade_in_event_loop(move |app| {
                write_invalid_symlinks_results(&app, rows, messages_data, info, sd, stopped_search);
            })
        })
        .expect("Cannot start thread - not much we can do here");
}
fn write_invalid_symlinks_results(
    app: &MainWindow,
    rows: Vec<PlainRow>,
    messages_data: MessagesData,
    info: invalid_symlinks::Info,
    sd: ScanData,
    stopped_search: bool,
) {
    let scanning_time_str = crate::screenshots::scan_time(info.scanning_time);
    let items_found = info.number_of_invalid_symlinks;

    app.set_invalid_symlinks_model(rows_into_model(rows));
    if let Some(critical) = messages_data.critical {
        finish_scan(app, ActiveTab::InvalidSymlinks, critical.into());
    } else {
        if !stopped_search && sd.basic_settings.play_audio_on_scan_completion {
            sd.audio_player.play_scan_completed();
        }
        let result_message = flk!(
            "rust_found_invalid_symlinks",
            items_found = items_found,
            time = scanning_time_str
        );
        if !stopped_search && sd.basic_settings.show_notification_on_scan_completion {
            crate::notification_manager::send_scan_completed_notification("Invalid Symlinks", &result_message);
        }
        finish_scan(app, ActiveTab::InvalidSymlinks, result_message.into());
    }
    set_tab_info_text(app, ActiveTab::InvalidSymlinks, messages_data.messages);
    reset_selection_at_end(app, ActiveTab::InvalidSymlinks);
}

fn prepare_data_model_invalid_symlinks(fe: SymlinksFileEntry) -> RowContent {
    let (directory, file) = split_path(fe.get_path());
    let data_model_str_arr: [SharedString; MAX_STR_DATA_INVALID_SYMLINKS] = [
        file.into(),
        directory.into(),
        fe.symlink_info.destination_path.to_string_lossy().to_string().into(),
        fe.symlink_info.type_of_error.to_string().into(),
        get_dt_timestamp_string(fe.get_modified_date()).into(),
    ];
    let data_model_str = data_model_str_arr.to_vec();
    let modification_split = split_u64_into_i32s(fe.get_modified_date());
    let data_model_int_arr: [i32; MAX_INT_DATA_INVALID_SYMLINKS] = modification_split.into();
    let data_model_int = data_model_int_arr.to_vec();
    (data_model_str, data_model_int)
}
