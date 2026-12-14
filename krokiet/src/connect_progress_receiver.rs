use std::thread;

use crossbeam_channel::Receiver;
use czkawka_core::common::progress_data::ProgressData;
use slint::ComponentHandle;

use crate::{GuiState, MainWindow, ProgressToSend};

const PERCENT_MAX: f32 = 100.0;

struct StageProgress {
    idx: i32,
    count: i32,
    indeterminate: bool,
    fraction: f32,
}

pub(crate) fn connect_progress_gathering(app: &MainWindow, progress_receiver: Receiver<ProgressData>) {
    let a = app.as_weak();

    thread::spawn(move || {
        loop {
            let Ok(progress_data) = progress_receiver.recv() else {
                return; // Channel closed, so exit the thread since app closing
            };

            let stage = progress_data.stage;
            let stage_progress = (!stage.is_special_non_tool_stage()).then(|| StageProgress {
                idx: i32::from(stage.current_stage_idx()),
                count: i32::from(stage.max_stage_idx()) + 1,
                indeterminate: stage.is_indeterminate(),
                fraction: progress_data.item_progress() as f32 / PERCENT_MAX,
            });

            a.upgrade_in_event_loop(move |app| {
                if let Some(stage_progress) = stage_progress {
                    let gui_state = app.global::<GuiState>();
                    gui_state.set_scan_stage_idx(stage_progress.idx);
                    gui_state.set_scan_stage_count(stage_progress.count);
                    gui_state.set_scan_stage_indeterminate(stage_progress.indeterminate);
                    gui_state.set_scan_stage_fraction(stage_progress.fraction);
                }
                let display = progress_data.to_display();
                app.set_progress_datas(ProgressToSend {
                    all_progress: display.all_progress,
                    current_progress: display.current_progress.unwrap_or(-1),
                    current_progress_size: display.current_progress_size.unwrap_or(-1),
                    step_name: display.label.into(),
                });
            })
            .expect("Failed to spawn thread for progress gathering");
        }
    });
}
