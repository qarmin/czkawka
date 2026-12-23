//! Logging on Android: logcat plus the `cedinia.log` file of the app cache folder, which the log export copies.

use std::{
    fs::{File, OpenOptions},
    io::Write,
    sync::{Mutex, OnceLock},
    time::{SystemTime, UNIX_EPOCH},
};

use android_logger::{AndroidLogger, Config};
use czkawka_core::common::{config_cache_path::get_config_cache_path, logger::filtering_messages};
use log::{LevelFilter, Log, Metadata, Record};

use crate::log_filter;

const LOG_TAG: &str = "cedinia";
const LOG_FILE: &str = "cedinia.log";
const LEVEL: LevelFilter = log_filter::OWN_LEVEL;
const MAX_FILE_BYTES: u64 = 50 * 1024 * 1024;
static FILE: OnceLock<Mutex<File>> = OnceLock::new();

struct DualLogger {
    android: AndroidLogger,
}

impl Log for DualLogger {
    fn enabled(&self, metadata: &Metadata) -> bool {
        log_filter::wanted(metadata.target(), metadata.level())
    }

    fn log(&self, record: &Record) {
        if !self.enabled(record.metadata()) {
            return;
        }
        self.android.log(record);
        if !filtering_messages(record) {
            return;
        }
        if let Some(file) = FILE.get()
            && let Ok(mut file) = file.lock()
        {
            let since_epoch = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
            let _ = writeln!(
                file,
                "{}.{:03} {:<5} [{}] {}",
                since_epoch.as_secs(),
                since_epoch.subsec_millis(),
                record.level(),
                record.target(),
                record.args()
            );
        }
    }

    fn flush(&self) {
        self.android.flush();
        if let Some(file) = FILE.get()
            && let Ok(mut file) = file.lock()
        {
            let _ = file.flush();
        }
    }
}

pub fn init() {
    let android = AndroidLogger::new(Config::default().with_max_level(LEVEL).with_tag(LOG_TAG));
    if log::set_boxed_logger(Box::new(DualLogger { android })).is_ok() {
        log::set_max_level(LEVEL);
    }
    std::panic::set_hook(Box::new(|info| log::error!("PANIC: {info}")));
}

/// Needs the core cache folder, so it runs after the paths are set; lines logged before it go to logcat only.
pub fn attach_file() {
    let Some(paths) = get_config_cache_path() else {
        return;
    };
    let path = paths.cache_folder.join(LOG_FILE);
    let too_big = std::fs::metadata(&path).is_ok_and(|meta| meta.len() > MAX_FILE_BYTES);
    let mut options = OpenOptions::new();
    options.create(true);
    if too_big {
        options.write(true).truncate(true);
    } else {
        options.append(true);
    }
    match options.open(&path) {
        Ok(file) => {
            let _ = FILE.set(Mutex::new(file));
        }
        Err(error) => log::warn!("cannot open the log file {path:?}: {error}"),
    }
}
