use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

use slint::ComponentHandle;

use crate::{
    MainWindow,
    connect_scan::{ScanSessions, mark_stop_requested},
};

pub(crate) fn connect_stop_button(app: &MainWindow, sessions: ScanSessions, processing_stop_flag: Arc<AtomicBool>) {
    let a = app.as_weak();
    app.on_scan_stopping(move |tab| {
        sessions.stop(tab);
        mark_stop_requested(&a.upgrade().expect("Failed to upgrade app :("), tab);
    });
    app.on_processing_stopping(move || {
        processing_stop_flag.store(true, Ordering::Relaxed);
    });
}
