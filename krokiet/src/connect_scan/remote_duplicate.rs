use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Instant;

use czkawka_core::common::model::CheckingMethod;
use czkawka_core::common::split_path_compare;
use czkawka_core::tools::duplicate::Info;
use slint::{ComponentHandle, Weak};

use super::duplicate::{prepare_data_model_duplicates, write_duplicate_results};
use super::{MessagesData, ScanData, grouped_rows};
use crate::{GuiState, MainWindow, ProgressToSend, flk, remote_duplicates};

pub(super) fn scan_remote_duplicates(weak: Weak<MainWindow>, data: ScanData) {
    data.stop_flag.store(false, Ordering::Relaxed);
    show_remote_progress(&weak, flk!("rust_remote_scan_starting"));
    std::thread::spawn(move || {
        let start = Instant::now();
        let result = remote_duplicates::scan(&data, &|line| show_remote_progress(&weak, line)).map(|(mut groups, report, messages)| {
            let group_count = groups.len();
            let mut duplicates = 0;
            let mut lost_space = 0u64;
            let count_size = data.combo_box_items.duplicates_check_method.value != CheckingMethod::Name;
            for (reference, entries) in &mut groups {
                entries.sort_unstable_by(|a, b| split_path_compare(&a.path, &b.path));
                let extra = if reference.is_some() { entries.len() } else { entries.len().saturating_sub(1) };
                duplicates += extra;
                if count_size && let Some(entry) = entries.first() {
                    lost_space = lost_space.saturating_add(entry.size.saturating_mul(extra as u64));
                }
            }
            groups.reverse();
            let rows = grouped_rows(groups, prepare_data_model_duplicates);
            (rows, report, messages, duplicates, group_count, lost_space)
        });

        if let Err(err) = weak.upgrade_in_event_loop(move |app| {
            if data.stop_flag.load(Ordering::Relaxed) {
                app.invoke_scan_ended(flk!("rust_remote_scan_cancelled").into());
                return;
            }
            match result {
                Ok((rows, report, messages, duplicates, groups, lost_space)) => {
                    let mut models = data.shared_models.lock().expect("Result state poisoned during a remote scan");
                    models.shared_duplication_state = None;
                    models.remote_duplicate_report = Some(Arc::new(report));
                    drop(models);
                    app.global::<GuiState>().set_has_remote_duplicate_results(true);
                    let info = Info {
                        scanning_time: start.elapsed(),
                        ..Info::default()
                    };
                    write_duplicate_results(&app, rows, MessagesData { critical: None, messages }, info, data, false, duplicates, groups, lost_space);
                }
                Err(err) => {
                    let message = flk!("rust_remote_scan_failed", reason = err.to_string());
                    app.global::<GuiState>().set_info_text(message.clone().into());
                    app.invoke_scan_ended(message.into());
                }
            }
        }) {
            log::debug!("Krokiet window closed before remote scan finished: {err}");
        }
    });
}

fn show_remote_progress(weak: &Weak<MainWindow>, line: String) {
    if let Err(err) = weak.upgrade_in_event_loop(move |app| {
        if app.get_scanning() {
            app.set_progress_datas(ProgressToSend {
                all_progress: -1,
                current_progress: -1,
                current_progress_size: -1,
                step_name: line.into(),
            });
        }
    }) {
        log::debug!("Krokiet window closed during progress update: {err}");
    }
}
