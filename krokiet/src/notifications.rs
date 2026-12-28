//! Desktop notifications about finished scans, sent as Krokiet does (`krokiet/src/notification_manager.rs`): zelazo's own `Task::notify` works on Linux only.

use std::{sync::Mutex, thread::JoinHandle};

use crate::data::Tool;

static PENDING: Mutex<Vec<JoinHandle<()>>> = Mutex::new(Vec::new());

/// The titles Krokiet uses, which are not always the names of its tabs.
fn title(tool: Tool) -> &'static str {
    match tool {
        Tool::BigFiles => "Biggest Files",
        Tool::MusicDuplicates => "Similar Music",
        Tool::ExifRemover => "EXIF Remover",
        Tool::DiskUsage => "Disk usage",
        Tool::FileSearch => "File search",
        Tool::DuplicateFiles
        | Tool::EmptyFolders
        | Tool::EmptyFiles
        | Tool::TemporaryFiles
        | Tool::SimilarImages
        | Tool::SimilarVideos
        | Tool::InvalidSymlinks
        | Tool::BrokenFiles
        | Tool::BadExtensions
        | Tool::BadNames
        | Tool::VideoOptimizer => tool.name(),
    }
}

/// Sends from a thread of its own: the system may take its time, and on macOS sending from the main thread aborts winit.
pub fn scan_completed(tool: Tool, body: &str) {
    let body = body.to_owned();
    match std::thread::Builder::new()
        .name("scan_notification".to_owned())
        .spawn(move || send(title(tool), &body))
    {
        Ok(handle) => {
            let mut pending = PENDING.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            pending.retain(|handle| !handle.is_finished());
            pending.push(handle);
        }
        Err(error) => log::error!("Failed to spawn thread for desktop notification: {error}"),
    }
}

/// Lets notifications sent just before the exit (e.g. `--scan --exit`) reach the system instead of dying with the process.
pub fn wait_for_pending() {
    let pending = std::mem::take(&mut *PENDING.lock().unwrap_or_else(std::sync::PoisonError::into_inner));
    for handle in pending {
        if handle.join().is_err() {
            log::error!("Desktop notification thread panicked");
        }
    }
}

/// Without it `mac-notification-sys` looks the sender up with AppleScript, which opens a dialog and blocks.
#[cfg(target_os = "macos")]
pub fn set_macos_sender() {
    if let Err(error) = notify_rust::set_application("com.apple.Finder") {
        log::error!("Failed to set the application that sends desktop notifications: {error}");
    }
}

fn send(title: &str, body: &str) {
    #[cfg(target_os = "linux")]
    if notify_send(title, body) {
        return;
    }
    let mut notification = notify_rust::Notification::new();
    notification.summary(title).body(body);
    #[cfg(all(unix, not(target_os = "macos")))]
    notification.urgency(notify_rust::Urgency::Normal);
    match notification.show() {
        Ok(_) => log::info!("Desktop notification sent"),
        Err(error) => log::error!("Failed to send desktop notification: {error}"),
    }
}

#[cfg(target_os = "linux")]
fn notify_send(title: &str, body: &str) -> bool {
    match std::process::Command::new("notify-send")
        .args(["--app-name=krokiet", "--", title, body])
        .status()
    {
        Ok(status) if status.success() => {
            log::info!("Desktop notification sent via notify-send");
            true
        }
        Ok(status) => {
            log::error!("notify-send exited with non-zero status: {status}");
            false
        }
        Err(error) => {
            log::error!("Failed to execute notify-send: {error}");
            false
        }
    }
}
