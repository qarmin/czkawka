use std::sync::{Arc, Mutex};

use slint::ComponentHandle;

use super::ScanReport;
use crate::shared_models::SharedModels;
use crate::{ActiveTab, GuiState, MainWindow, Settings, flk};

pub(crate) fn confirm_delete(app: &MainWindow, models: &Mutex<SharedModels>, message: &mut String) -> Result<bool, String> {
    let gui = app.global::<GuiState>();
    if gui.get_active_tab() != ActiveTab::DuplicateFiles {
        return Ok(false);
    }

    if gui.get_remote_mode() {
        let report = deletion_report(app, models)?;
        message.push_str(&format!("\n\n{}", flk!("rust_remote_delete_target", host = report.config.host.as_str())));
        return Ok(true);
    }

    let models = models.lock().expect("Result state poisoned during local deletion confirmation");
    if let Some(report) = &models.remote_duplicate_report {
        message.push_str(&format!(
            "\n\n{}",
            flk!("rust_remote_delete_local_target", path = report.config.local_prefix.display().to_string())
        ));
    }
    Ok(false)
}

pub(crate) fn deletion_report(app: &MainWindow, models: &Mutex<SharedModels>) -> Result<Arc<ScanReport>, String> {
    let gui = app.global::<GuiState>();
    let state = models.lock().expect("Result state poisoned during remote deletion");
    state
        .remote_duplicate_report
        .as_ref()
        .filter(|report| gui.get_active_tab() == ActiveTab::DuplicateFiles && report.matches_settings(&app.global::<Settings>()))
        .cloned()
        .ok_or_else(|| flk!("rust_remote_delete_requires_scan"))
}
