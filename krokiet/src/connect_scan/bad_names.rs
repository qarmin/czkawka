use std::thread;

use czkawka_core::{
    common::{
        consts::DEFAULT_THREAD_SIZE,
        split_path, split_path_compare,
        tool_data::CommonData,
        traits::{ResultEntry, Search},
    },
    tools::{
        bad_names,
        bad_names::{BadNameEntry, BadNames, BadNamesParameters},
    },
};
use rayon::prelude::*;
use slint::{SharedString, Weak};

use crate::{
    ActiveTab, MainWindow,
    common::{MAX_INT_DATA_BAD_NAMES, MAX_STR_DATA_BAD_NAMES, split_u64_into_i32s},
    connect_scan::{
        MessagesData, PlainRow, RowContent, ScanData, finish_scan, flat_rows, get_text_messages,
        reset_selection_at_end, rows_into_model, set_common_settings, set_tab_info_text,
    },
    flk,
};

pub(crate) fn scan_bad_names(a: Weak<MainWindow>, sd: ScanData) {
    thread::Builder::new()
        .stack_size(DEFAULT_THREAD_SIZE)
        .spawn(move || {
            let checked_issues = czkawka_core::tools::bad_names::NameIssues {
                uppercase_extension: sd.custom_settings.bad_names_sub_uppercase_extension,
                emoji_used: sd.custom_settings.bad_names_sub_emoji_used,
                space_at_start_or_end: sd.custom_settings.bad_names_sub_space_at_start_end,
                non_ascii_graphical: sd.custom_settings.bad_names_sub_non_ascii,
                restricted_charset_allowed: if sd.custom_settings.bad_names_sub_restricted_charset_enabled {
                    Some(sd.custom_settings.bad_names_sub_restricted_charset.clone())
                } else {
                    None
                },
                remove_duplicated_non_alphanumeric: sd.custom_settings.bad_names_sub_remove_duplicated,
            };
            let params = BadNamesParameters::new(checked_issues);
            let mut tool = BadNames::new(params);
            set_common_settings(&mut tool, &sd.custom_settings);
            tool.search(&sd.stop_flag, Some(&sd.progress_sender));

            let mut vector = tool.get_bad_names_files().clone();
            let (critical, messages) = get_text_messages(&tool);

            vector.par_sort_unstable_by(|a, b| split_path_compare(a.path.as_path(), b.path.as_path()));

            let info = tool.get_information();
            let stopped_search = tool.get_stopped_search();
            sd.shared_models.lock().expect("Mutex poisoned").shared_bad_names_state = Some(tool);

            let messages_data = MessagesData { critical, messages };

            let rows = flat_rows(vector, prepare_data_model_bad_names);
            a.upgrade_in_event_loop(move |app| {
                write_bad_names_results(&app, rows, messages_data, info, sd, stopped_search);
            })
        })
        .expect("Cannot start thread - not much we can do here");
}
fn write_bad_names_results(
    app: &MainWindow,
    rows: Vec<PlainRow>,
    messages_data: MessagesData,
    info: bad_names::Info,
    sd: ScanData,
    stopped_search: bool,
) {
    let scanning_time_str = crate::screenshots::scan_time(info.scanning_time);
    let items_found = info.number_of_files_with_bad_names;

    app.set_bad_names_model(rows_into_model(rows));
    if let Some(critical) = messages_data.critical {
        finish_scan(app, ActiveTab::BadNames, critical.into());
    } else {
        if !stopped_search && sd.basic_settings.play_audio_on_scan_completion {
            sd.audio_player.play_scan_completed();
        }
        let result_message = flk!(
            "rust_found_bad_names",
            items_found = items_found,
            time = scanning_time_str
        );
        if !stopped_search && sd.basic_settings.show_notification_on_scan_completion {
            crate::notification_manager::send_scan_completed_notification("Bad Names", &result_message);
        }
        finish_scan(app, ActiveTab::BadNames, result_message.into());
    }
    set_tab_info_text(app, ActiveTab::BadNames, messages_data.messages);
    reset_selection_at_end(app, ActiveTab::BadNames);
}

fn prepare_data_model_bad_names(fe: BadNameEntry) -> RowContent {
    let modification_split = split_u64_into_i32s(fe.get_modified_date());
    let (directory, file) = split_path(&fe.path);
    let data_model_str_arr: [SharedString; MAX_STR_DATA_BAD_NAMES] =
        [file.into(), fe.new_name.into(), directory.into()];
    let data_model_str = data_model_str_arr.to_vec();
    let size_split = split_u64_into_i32s(fe.size);
    let data_model_int_arr: [i32; MAX_INT_DATA_BAD_NAMES] =
        [modification_split.0, modification_split.1, size_split.0, size_split.1];
    let data_model_int = data_model_int_arr.to_vec();
    (data_model_str, data_model_int)
}
