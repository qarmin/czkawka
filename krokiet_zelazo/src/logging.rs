//! The application log, as Krokiet's: the terminal at info level and a rotating file at debug level in the cache
//! folder, with the lines of zelazo's startup report (system, graphics, drawing) among them.

use czkawka_core::common::{
    ffmpeg_utils::{check_if_ffprobe_ffmpeg_exists, get_available_hw_accelerations, get_working_hardware_encoders},
    logger::{print_version_mode, setup_logger},
};
use log::{Record, info};

const APP_NAME: &str = "krokiet_zelazo";
const FEATURES: &[(&str, bool)] = &[("mock", cfg!(feature = "mock"))];
/// Module prefixes that are logged: the application, the core and zelazo (its crates are named `zelazo_*`).
const OWN_MODULES: &[&str] = &["krokiet", "czkawka", "zelazo", "log_panics"];

fn own_message(record: &Record) -> bool {
    record
        .module_path()
        .is_none_or(|module| OWN_MODULES.iter().any(|prefix| module.starts_with(prefix)))
}

/// Starts the logger of the real application and writes what is worth knowing about the run to it. Called once, before
/// the window exists, so that zelazo's startup report lands in the same log.
pub fn init() {
    crate::backend::init_paths(None);
    setup_logger(false, APP_NAME, own_message);
    crate::backend::log_paths_report();
    print_version_mode("Krokiet (zelazo)");
    let features: Vec<&str> = FEATURES.iter().filter(|(_, on)| *on).map(|(name, _)| *name).collect();
    info!(
        "Krokiet (zelazo) features({}): [{}]",
        features.len(),
        features.join(", ")
    );
    log_ffmpeg_in_background();
}

/// What ffmpeg can do on this machine, as Krokiet logs it; probing the encoders takes a while, so it runs on its own thread.
pub fn log_ffmpeg_in_background() {
    std::thread::spawn(|| {
        let accelerations = get_available_hw_accelerations();
        info!(
            "Available HW accelerations({}): [{}]",
            accelerations.len(),
            accelerations.join(", ")
        );
        if !check_if_ffprobe_ffmpeg_exists() {
            return;
        }
        let working: Vec<String> = get_working_hardware_encoders()
            .iter()
            .map(|encoder| encoder.as_display_name().to_owned())
            .collect();
        info!("Working HW encoders({}): [{}]", working.len(), working.join(", "));
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn passes(module: &str) -> bool {
        own_message(&Record::builder().module_path(Some(module)).build())
    }

    #[test]
    fn only_the_application_the_core_and_zelazo_are_logged() {
        assert!(passes("krokiet_zelazo::real_scan"));
        assert!(passes("czkawka_core::common::logger"));
        assert!(passes("zelazo_shell::startup"));
        assert!(!passes("wgpu_core::device"));
        assert!(!passes("winit::platform_impl"));
    }
}
