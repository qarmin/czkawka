use std::{
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicI32, Ordering},
    },
    thread,
};

use crossbeam_channel::Receiver;
use czkawka_core::common::progress_data::ProgressData;
use slint::{ComponentHandle, Model, SharedString, Weak};

use crate::{ActiveTab, GuiState, MainWindow, ProgressToSend, TabScan, Translations};

const PERCENT_MAX: f32 = 100.0;
const NO_PROGRESS: i32 = -1;

/// Stop flags and ids of the scans, one running scan per tool at most.
#[derive(Clone, Default)]
pub(crate) struct ScanSessions {
    stop_flags: Arc<Mutex<Vec<(ActiveTab, Arc<AtomicBool>)>>>,
    last_scan_id: Arc<AtomicI32>,
}

impl ScanSessions {
    pub(crate) fn register(&self, tab: ActiveTab) -> (Arc<AtomicBool>, i32) {
        let flag = Arc::new(AtomicBool::new(false));
        let mut flags = self.stop_flags.lock().expect("Mutex poisoned");
        flags.retain(|(t, _)| *t != tab);
        flags.push((tab, Arc::clone(&flag)));
        (flag, self.last_scan_id.fetch_add(1, Ordering::Relaxed) + 1)
    }

    pub(crate) fn stop(&self, tab: ActiveTab) {
        let flags = self.stop_flags.lock().expect("Mutex poisoned");
        if let Some((_, flag)) = flags.iter().find(|(t, _)| *t == tab) {
            flag.store(true, Ordering::Relaxed);
        }
    }
}

fn idle_progress() -> ProgressToSend {
    ProgressToSend {
        all_progress: 0,
        current_progress: NO_PROGRESS,
        current_progress_size: NO_PROGRESS,
        step_name: SharedString::new(),
    }
}

pub(crate) fn init_tab_scans(app: &MainWindow) {
    let gui_state = app.global::<GuiState>();
    let rows = (0..gui_state.get_tools_model().row_count())
        .map(|_| TabScan {
            progress: idle_progress(),
            stage_indeterminate: true,
            ..TabScan::default()
        })
        .collect::<Vec<_>>();
    gui_state.set_tab_scans(slint::ModelRc::new(slint::VecModel::from(rows)));
}

fn row_of(gui_state: &GuiState, tab: ActiveTab) -> Option<usize> {
    gui_state.get_tools_model().iter().position(|tool| tool.1 == tab)
}

fn update_scan(app: &MainWindow, tab: ActiveTab, change: impl FnOnce(&mut TabScan)) {
    let gui_state = app.global::<GuiState>();
    let Some(row) = row_of(&gui_state, tab) else {
        return;
    };
    let model = gui_state.get_tab_scans();
    let mut scan = model.row_data(row).expect("tab_scans has a row for every tool");
    change(&mut scan);
    if gui_state.get_active_tab() == tab {
        gui_state.set_active_scan(scan.clone());
    }
    model.set_row_data(row, scan);
    gui_state.set_any_scan_running(model.iter().any(|scan| scan.running));
}

fn show_if_active(app: &MainWindow, tab: ActiveTab, summary: Option<&SharedString>, info_text: Option<&SharedString>) {
    let gui_state = app.global::<GuiState>();
    if gui_state.get_active_tab() != tab {
        return;
    }
    if let Some(summary) = summary {
        app.set_text_summary_text(summary.clone());
    }
    if let Some(info_text) = info_text {
        gui_state.set_info_text(info_text.clone());
    }
}

pub(crate) fn start_scan(app: &MainWindow, tab: ActiveTab, scan_id: i32) {
    let searching = app.global::<Translations>().get_searching_text();
    update_scan(app, tab, |scan| {
        *scan = TabScan {
            running: true,
            scan_id,
            progress: idle_progress(),
            stage_indeterminate: true,
            summary: searching.clone(),
            ..TabScan::default()
        };
    });
    show_if_active(app, tab, None, Some(&SharedString::new()));
}

pub(crate) fn finish_scan(app: &MainWindow, tab: ActiveTab, summary: SharedString) {
    let active_tab = app.global::<GuiState>().get_active_tab();
    update_scan(app, tab, |scan| {
        // Stage count stays 0 when the scan was rejected before it started, and nothing is finished after a stop
        scan.finished_unseen = scan.running && scan.stage_count > 0 && !scan.stop_requested && active_tab != tab;
        scan.running = false;
        scan.stop_requested = false;
        scan.summary = summary.clone();
    });
    show_if_active(app, tab, Some(&summary), None);
}

pub(crate) fn set_tab_info_text(app: &MainWindow, tab: ActiveTab, info_text: String) {
    let info_text = SharedString::from(info_text);
    update_scan(app, tab, |scan| scan.info_text = info_text.clone());
    show_if_active(app, tab, None, Some(&info_text));
}

pub(crate) fn mark_stop_requested(app: &MainWindow, tab: ActiveTab) {
    update_scan(app, tab, |scan| scan.stop_requested = true);
}

pub(crate) fn any_scan_running(app: &MainWindow) -> bool {
    app.global::<GuiState>().get_tab_scans().iter().any(|scan| scan.running)
}

/// Called after the active tab changed: shows the state remembered for the new tab.
pub(crate) fn refresh_active_scan(app: &MainWindow) {
    let gui_state = app.global::<GuiState>();
    let tab = gui_state.get_active_tab();
    let Some(row) = row_of(&gui_state, tab) else {
        gui_state.set_active_scan(TabScan {
            progress: idle_progress(),
            ..TabScan::default()
        });
        return;
    };
    update_scan(app, tab, |scan| scan.finished_unseen = false);
    let scan = gui_state
        .get_tab_scans()
        .row_data(row)
        .expect("tab_scans has a row for every tool");
    app.set_text_summary_text(scan.summary);
    gui_state.set_info_text(scan.info_text);
}

pub(crate) fn spawn_progress_forwarder(
    app: Weak<MainWindow>,
    tab: ActiveTab,
    scan_id: i32,
    receiver: Receiver<ProgressData>,
) {
    thread::Builder::new()
        .name("scan-progress".to_string())
        .spawn(move || {
            while let Ok(progress_data) = receiver.recv() {
                if progress_data.stage.is_special_non_tool_stage() {
                    continue;
                }
                let sent = app.upgrade_in_event_loop(move |app| apply_progress(&app, tab, scan_id, &progress_data));
                if sent.is_err() {
                    return; // Event loop is gone, so the app is closing
                }
            }
        })
        .expect("Cannot start thread - not much we can do here");
}

fn apply_progress(app: &MainWindow, tab: ActiveTab, scan_id: i32, progress_data: &ProgressData) {
    let stage = progress_data.stage;
    let display = progress_data.to_display();
    update_scan(app, tab, |scan| {
        if scan.scan_id != scan_id || !scan.running {
            return;
        }
        scan.stage_idx = i32::from(stage.current_stage_idx());
        scan.stage_count = i32::from(stage.max_stage_idx()) + 1;
        scan.stage_indeterminate = stage.is_indeterminate();
        scan.stage_fraction = progress_data.item_progress() as f32 / PERCENT_MAX;
        scan.progress = ProgressToSend {
            all_progress: display.all_progress,
            current_progress: display.current_progress.unwrap_or(NO_PROGRESS),
            current_progress_size: display.current_progress_size.unwrap_or(NO_PROGRESS),
            step_name: display.label.into(),
        };
    });
}
