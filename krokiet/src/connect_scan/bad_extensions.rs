use std::thread;

use czkawka_core::{
    common::{
        consts::DEFAULT_THREAD_SIZE,
        split_path, split_path_compare,
        tool_data::CommonData,
        traits::{ResultEntry, Search},
    },
    tools::{
        bad_extensions,
        bad_extensions::{BadExtensions, BadExtensionsParameters, BadFileEntry},
    },
};
use rayon::prelude::*;
use slint::{SharedString, Weak};

use crate::{
    ActiveTab, MainWindow,
    common::{MAX_INT_DATA_BAD_EXTENSIONS, MAX_STR_DATA_BAD_EXTENSIONS, split_u64_into_i32s},
    connect_scan::{
        MessagesData, PlainRow, RowContent, ScanData, finish_scan, flat_rows, get_text_messages,
        reset_selection_at_end, rows_into_model, set_common_settings, set_tab_info_text,
    },
    flk,
};

pub(crate) fn scan_bad_extensions(a: Weak<MainWindow>, sd: ScanData) {
    thread::Builder::new()
        .stack_size(DEFAULT_THREAD_SIZE)
        .spawn(move || {
            let params = BadExtensionsParameters::new();
            let mut tool = BadExtensions::new(params);
            set_common_settings(&mut tool, &sd.custom_settings);
            tool.search(&sd.stop_flag, Some(&sd.progress_sender));

            let mut vector = tool.get_bad_extensions_files().clone();
            let (critical, messages) = get_text_messages(&tool);

            vector.par_sort_unstable_by(|a, b| split_path_compare(a.path.as_path(), b.path.as_path()));

            let info = tool.get_information();
            let stopped_search = tool.get_stopped_search();
            sd.shared_models
                .lock()
                .expect("Mutex poisoned")
                .shared_bad_extensions_state = Some(tool);

            let messages_data = MessagesData { critical, messages };

            let rows = flat_rows(vector, prepare_data_model_bad_extensions);
            a.upgrade_in_event_loop(move |app| {
                write_bad_extensions_results(&app, rows, messages_data, info, sd, stopped_search);
            })
        })
        .expect("Cannot start thread - not much we can do here");
}

fn write_bad_extensions_results(
    app: &MainWindow,
    rows: Vec<PlainRow>,
    messages_data: MessagesData,
    info: bad_extensions::Info,
    sd: ScanData,
    stopped_search: bool,
) {
    let scanning_time_str = crate::screenshots::scan_time(info.scanning_time);
    let items_found = info.number_of_files_with_bad_extension;

    app.set_bad_extensions_model(rows_into_model(rows));
    if let Some(critical) = messages_data.critical {
        finish_scan(app, ActiveTab::BadExtensions, critical.into());
    } else {
        if !stopped_search && sd.basic_settings.play_audio_on_scan_completion {
            sd.audio_player.play_scan_completed();
        }
        let result_message = flk!(
            "rust_found_bad_extensions",
            items_found = items_found,
            time = scanning_time_str
        );
        if !stopped_search && sd.basic_settings.show_notification_on_scan_completion {
            crate::notification_manager::send_scan_completed_notification("Bad Extensions", &result_message);
        }
        finish_scan(app, ActiveTab::BadExtensions, result_message.into());
    }
    set_tab_info_text(app, ActiveTab::BadExtensions, messages_data.messages);
    reset_selection_at_end(app, ActiveTab::BadExtensions);
}

fn prepare_data_model_bad_extensions(fe: BadFileEntry) -> RowContent {
    let modification_split = split_u64_into_i32s(fe.get_modified_date());
    let size_split = split_u64_into_i32s(fe.size);
    let (directory, file) = split_path(&fe.path);
    let data_model_str_arr: [SharedString; MAX_STR_DATA_BAD_EXTENSIONS] = [
        file.into(),
        directory.into(),
        fe.current_extension.into(),
        fe.proper_extensions_group.into(),
        fe.proper_extension.into(),
    ];
    let data_model_str = data_model_str_arr.to_vec();
    let data_model_int_arr: [i32; MAX_INT_DATA_BAD_EXTENSIONS] =
        [modification_split.0, modification_split.1, size_split.0, size_split.1];
    let data_model_int = data_model_int_arr.to_vec();
    (data_model_str, data_model_int)
}
