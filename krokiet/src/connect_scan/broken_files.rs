use std::{thread, time::Duration};

use czkawka_core::{
    common::{
        consts::DEFAULT_THREAD_SIZE,
        split_path, split_path_compare,
        tool_data::CommonData,
        traits::{ResultEntry, Search},
    },
    file_fixer::RepairAction,
    tools::{
        broken_files,
        broken_files::{BrokenEntry, BrokenFiles, BrokenFilesParameters, CheckedTypes},
        file_repair::{AssessParameters, RepairPreset, Repairability},
    },
};
use humansize::{BINARY, format_size};
use rayon::prelude::*;
use slint::{SharedString, Weak};

use crate::{
    ActiveTab, MainWindow,
    common::{MAX_INT_DATA_BROKEN_FILES, MAX_STR_DATA_BROKEN_FILES, split_u64_into_i32s},
    connect_scan::{
        MessagesData, PlainRow, RowContent, ScanData, finish_scan, flat_rows, get_dt_timestamp_string,
        get_text_messages, reset_selection_at_end, rows_into_model, set_common_settings, set_tab_info_text,
    },
    flk,
};

pub(crate) fn scan_broken_files(a: Weak<MainWindow>, sd: ScanData) {
    thread::Builder::new()
        .stack_size(DEFAULT_THREAD_SIZE)
        .spawn(move || {
            let mut checked_types: CheckedTypes = CheckedTypes::NONE;
            if sd.custom_settings.broken_files_sub_audio {
                checked_types |= CheckedTypes::AUDIO;
            }
            if sd.custom_settings.broken_files_sub_pdf {
                checked_types |= CheckedTypes::PDF;
            }
            if sd.custom_settings.broken_files_sub_image {
                checked_types |= CheckedTypes::IMAGE;
            }
            if sd.custom_settings.broken_files_sub_archive {
                checked_types |= CheckedTypes::ARCHIVE;
            }
            if sd.custom_settings.broken_files_sub_video_ffprobe {
                checked_types |= CheckedTypes::VIDEO_FFPROBE;
            }
            if sd.custom_settings.broken_files_sub_video_ffmpeg {
                checked_types |= CheckedTypes::VIDEO_FFMPEG;
            }
            if sd.custom_settings.broken_files_sub_font {
                checked_types |= CheckedTypes::FONT;
            }
            if sd.custom_settings.broken_files_sub_markup {
                checked_types |= CheckedTypes::MARKUP;
            }

            if checked_types == CheckedTypes::NONE {
                a.upgrade_in_event_loop(move |app| {
                    finish_scan(&app, ActiveTab::BrokenFiles, flk!("rust_no_file_type_selected").into());
                })
                .expect("Cannot upgrade in event loop :(");
                return Ok(());
            }

            let mut params = BrokenFilesParameters::new(checked_types);
            if sd.custom_settings.broken_files_check_repairable {
                params = params.with_repair_assessment(AssessParameters {
                    max_file_size: u64::from(sd.custom_settings.broken_files_repair_max_size_mb) * 1024 * 1024,
                    time_budget: Duration::from_secs(u64::from(
                        sd.custom_settings.broken_files_repair_time_budget_seconds,
                    )),
                });
                params = params.with_only_repairable(sd.custom_settings.broken_files_only_repairable);
            }
            let mut tool = BrokenFiles::new(params);
            set_common_settings(&mut tool, &sd.custom_settings);

            tool.search(&sd.stop_flag, Some(&sd.progress_sender));

            let mut vector = tool.get_broken_files().clone();
            let (critical, messages) = get_text_messages(&tool);

            vector.par_sort_unstable_by(|a, b| split_path_compare(a.path.as_path(), b.path.as_path()));

            let info = tool.get_information();
            let stopped_search = tool.get_stopped_search();
            let size = tool.get_broken_files().iter().map(|e| e.size).sum::<u64>();
            sd.shared_models
                .lock()
                .expect("Mutex poisoned")
                .shared_broken_files_state = Some(tool);

            let messages_data = MessagesData { critical, messages };

            let rows = flat_rows(vector, prepare_data_model_broken_files);
            a.upgrade_in_event_loop(move |app| {
                write_broken_files_results(&app, rows, messages_data, info, sd, stopped_search, size);
            })
        })
        .expect("Cannot start thread - not much we can do here");
}
fn repair_action_text(action: RepairAction) -> String {
    match action {
        RepairAction::FixHeader => flk!("repair_action_fix_header"),
        RepairAction::FixSizes => flk!("repair_action_fix_sizes"),
        RepairAction::AddEnding => flk!("repair_action_add_ending"),
        RepairAction::CutDamagedEnd => flk!("repair_action_cut_damaged_end"),
        RepairAction::RebuildMoov => flk!("repair_action_rebuild_moov"),
        RepairAction::RebuildIndex => flk!("repair_action_rebuild_index"),
        RepairAction::Remux => flk!("repair_action_remux"),
        RepairAction::SkipDamage => flk!("repair_action_skip_damage"),
        RepairAction::CarveStream => flk!("repair_action_carve_stream"),
        RepairAction::Other => flk!("repair_action_other"),
    }
}

fn repair_preset_text(preset: RepairPreset) -> String {
    match preset {
        RepairPreset::Safe => flk!("repairable_safe"),
        RepairPreset::Balanced => flk!("repairable_balanced"),
        RepairPreset::Aggressive => flk!("repairable_aggressive"),
    }
}

/// What the repair would do and how permissive it has to be, e.g. "Rebuild moov (Balanced)".
pub(crate) fn repairability_text(repairability: Option<Repairability>) -> String {
    match repairability {
        Some(Repairability::Repairable(preset, action)) => {
            format!("{} ({})", repair_action_text(action), repair_preset_text(preset))
        }
        Some(Repairability::TimedOut) => flk!("repairable_timed_out"),
        Some(Repairability::TooLarge) => flk!("repairable_too_large"),
        Some(Repairability::NotRepairable) | None => String::new(),
    }
}

fn write_broken_files_results(
    app: &MainWindow,
    rows: Vec<PlainRow>,
    messages_data: MessagesData,
    info: broken_files::Info,
    sd: ScanData,
    stopped_search: bool,
    size: u64,
) {
    let scanning_time_str = crate::screenshots::scan_time(info.scanning_time);
    let items_found = info.number_of_broken_files;

    app.set_broken_files_model(rows_into_model(rows));
    if let Some(critical) = messages_data.critical {
        finish_scan(app, ActiveTab::BrokenFiles, critical.into());
    } else {
        if !stopped_search && sd.basic_settings.play_audio_on_scan_completion {
            sd.audio_player.play_scan_completed();
        }
        let result_message = flk!(
            "rust_found_broken_files",
            items_found = items_found,
            time = scanning_time_str,
            size = format_size(size, BINARY)
        );
        if !stopped_search && sd.basic_settings.show_notification_on_scan_completion {
            crate::notification_manager::send_scan_completed_notification("Broken Files", &result_message);
        }
        finish_scan(app, ActiveTab::BrokenFiles, result_message.into());
    }
    set_tab_info_text(app, ActiveTab::BrokenFiles, messages_data.messages);
    reset_selection_at_end(app, ActiveTab::BrokenFiles);
}

fn prepare_data_model_broken_files(fe: BrokenEntry) -> RowContent {
    let modification_split = split_u64_into_i32s(fe.get_modified_date());
    let (directory, file) = split_path(&fe.path);
    let data_model_str_arr: [SharedString; MAX_STR_DATA_BROKEN_FILES] = [
        file.into(),
        directory.into(),
        fe.get_error_string().into(),
        format_size(fe.size, BINARY).into(),
        repairability_text(fe.repairability).into(),
        get_dt_timestamp_string(fe.modified_date).into(),
    ];
    let data_model_str = data_model_str_arr.to_vec();
    let size_split = split_u64_into_i32s(fe.size);
    let data_model_int_arr: [i32; MAX_INT_DATA_BROKEN_FILES] =
        [modification_split.0, modification_split.1, size_split.0, size_split.1];
    let data_model_int = data_model_int_arr.to_vec();
    (data_model_str, data_model_int)
}
