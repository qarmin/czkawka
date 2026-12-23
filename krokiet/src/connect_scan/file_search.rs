use std::thread;

use czkawka_core::{
    common::{consts::DEFAULT_THREAD_SIZE, tool_data::CommonData, traits::Search},
    tools::file_search::{FileSearch, FileSearchParameters, Info},
};
use humansize::{BINARY, format_size};
use slint::Weak;

use crate::{
    ActiveTab, MainWindow,
    connect_scan::{
        MessagesData, ScanData, finish_scan, get_text_messages, set_common_settings, set_tab_info_text,
        warn_if_incomplete,
    },
    file_search::show_results,
    flk,
};

pub(crate) fn scan_file_search(a: Weak<MainWindow>, sd: ScanData) {
    thread::Builder::new()
        .stack_size(DEFAULT_THREAD_SIZE)
        .spawn(move || {
            let params = FileSearchParameters {
                ignore_excluded_items: sd.file_search_ignore_excluded_items,
                ignore_excluded_directories: sd.file_search_ignore_excluded_directories,
                ..FileSearchParameters::new(sd.file_search_content_detection)
            };
            let mut tool = FileSearch::new(params);

            set_common_settings(&mut tool, &sd.custom_settings);
            tool.search(&sd.stop_flag, Some(&sd.progress_sender));

            let (critical, messages) = get_text_messages(&tool);
            let info = tool.get_information();
            let stopped_search = tool.get_stopped_search();
            let table = tool.take_table();
            let messages_data = MessagesData { critical, messages };

            a.upgrade_in_event_loop(move |app| {
                show_results(&app, table);
                write_file_search_results(&app, messages_data, &info, &sd, stopped_search);
            })
        })
        .expect("Cannot start thread - not much we can do here");
}

fn write_file_search_results(
    app: &MainWindow,
    messages_data: MessagesData,
    info: &Info,
    sd: &ScanData,
    stopped_search: bool,
) {
    if let Some(critical) = messages_data.critical {
        finish_scan(app, ActiveTab::FileSearch, critical.into());
    } else {
        if !stopped_search && sd.basic_settings.play_audio_on_scan_completion {
            sd.audio_player.play_scan_completed();
        }
        let result_message = flk!(
            "rust_found_file_search",
            items_found = info.number_of_files,
            time = crate::screenshots::scan_time(info.scanning_time),
            size = format_size(info.total_size, BINARY)
        );
        if !stopped_search && sd.basic_settings.show_notification_on_scan_completion {
            crate::notification_manager::send_scan_completed_notification("File search", &result_message);
        }
        finish_scan(
            app,
            ActiveTab::FileSearch,
            warn_if_incomplete(result_message, stopped_search).into(),
        );
    }
    set_tab_info_text(app, ActiveTab::FileSearch, messages_data.messages);
}
