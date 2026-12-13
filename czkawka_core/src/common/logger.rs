use std::{env, path::PathBuf};

use handsome_logger::{
    ActiveOutputs, CombinedLogger, ConfigBuilder, FormatText, Naming, RotationConfig, RotationType, TimeFormat,
};
use log::{LevelFilter, Record, info, warn};

use crate::{
    CZKAWKA_VERSION,
    common::{config_cache_path::get_config_cache_path, get_all_available_threads},
};

const MAX_LOG_FILE_BYTES: u64 = 100 * 1024 * 1024;
const MAX_ROTATED_LOG_FILES: usize = 3;

fn env_flag_enabled(name: &str) -> bool {
    [Ok("1"), Ok("true")].contains(&env::var(name).as_deref())
}

fn log_file_path(app_name: &str) -> Option<PathBuf> {
    if env_flag_enabled("DISABLE_FILE_LOGGING") {
        return None;
    }
    Some(get_config_cache_path()?.cache_folder.join(format!("{app_name}.log")))
}

pub fn setup_logger(disabled_terminal_printing: bool, app_name: &str, filtering_messages_func: fn(&Record) -> bool) {
    log_panics::init();

    let terminal_log_level = if disabled_terminal_printing && !env_flag_enabled("ENABLE_TERMINAL_LOGS_IN_CLI") {
        LevelFilter::Off
    } else {
        LevelFilter::Info
    };

    let term_config = ConfigBuilder::default()
        .set_level(terminal_log_level)
        .set_message_filtering(Some(filtering_messages_func))
        .build();
    let file_config = ConfigBuilder::default()
        .set_level(LevelFilter::Debug)
        .set_message_filtering(Some(filtering_messages_func))
        .set_time_format(TimeFormat::DateTimeWithMicro, None)
        .set_format_text(FormatText::DefaultWithThreadFile.get(), None)
        .build();

    let mut builder = CombinedLogger::builder()
        .terminal(term_config)
        .fallback_to_terminal(true);
    let log_path = log_file_path(app_name);
    if let Some(path) = &log_path {
        let rotation = RotationConfig::new(RotationType::Size {
            max_bytes: MAX_LOG_FILE_BYTES,
        })
        .naming(Naming::Timestamp)
        .max_files(MAX_ROTATED_LOG_FILES);
        builder = builder.file(file_config, path, rotation);
    }

    match (builder.init(), log_path) {
        (Ok(ActiveOutputs::TerminalAndFile), Some(path)) => {
            info!("Logging to file \"{}\" and terminal", path.to_string_lossy());
        }
        (Ok(_), _) => info!("Logging to terminal only, file logging is disabled"),
        (Err(e), _) => warn!("Failed to initialize logger: {e}"),
    }
}

pub fn filtering_messages(record: &Record) -> bool {
    if let Some(module_path) = record.module_path() {
        // Printing not supported modules
        // if !["krokiet", "czkawka", "log_panics", "smithay_client_toolkit", "sctk_adwaita"]
        //     .iter()
        //     .any(|t| module_path.starts_with(t))
        // {
        //     println!("{:?}", module_path);
        //     return true;
        // } else {
        //     return false;
        // }

        ["krokiet", "czkawka", "log_panics", "cedinia"]
            .iter()
            .any(|t| module_path.starts_with(t))
    } else {
        true
    }
}

#[allow(clippy::allow_attributes)]
#[allow(unfulfilled_lint_expectations)] // Happens only on release build
#[expect(clippy::vec_init_then_push)]
#[expect(unused_mut)]
pub fn format_version_string(app: &str) -> String {
    let rust_version = env!("RUST_VERSION_INTERNAL");
    let debug_release = if cfg!(debug_assertions) { "debug" } else { "release" };

    let processors = get_all_available_threads();

    let info = os_info::get();

    let mut features: Vec<&str> = Vec::new();

    let mut app_cpu_version = "Baseline";
    let mut os_cpu_version = "Baseline";
    if cfg!(target_feature = "sse2") {
        app_cpu_version = "x86-64-v1 (SSE2)";
    }
    #[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
    if is_x86_feature_detected!("sse2") {
        os_cpu_version = "x86-64-v1 (SSE2)";
    }

    if cfg!(target_feature = "popcnt") {
        app_cpu_version = "x86-64-v2 (SSE4.2 + POPCNT)";
    }
    #[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
    if is_x86_feature_detected!("popcnt") {
        os_cpu_version = "x86-64-v2 (SSE4.2 + POPCNT)";
    }

    if cfg!(target_feature = "avx2") {
        app_cpu_version = "x86-64-v3 (AVX2)";
    }
    #[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
    if is_x86_feature_detected!("avx2") {
        os_cpu_version = "x86-64-v3 (AVX2)";
    }

    if cfg!(target_feature = "avx512f") {
        app_cpu_version = "x86-64-v4 (AVX-512)";
    }
    #[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
    if is_x86_feature_detected!("avx512f") {
        os_cpu_version = "x86-64-v4 (AVX-512)";
    }

    let musl_or_glibc = if cfg!(target_os = "linux") {
        let libc_versions_str = match glibc_musl_version::get_os_libc_versions() {
            Ok(libc_versions) => {
                let libc_versions_str = libc_versions.to_string();
                match option_env!("CZKAWKA_LIBC_VERSIONS") {
                    Some(env) if env == libc_versions_str => format!(" [build + runtime ({libc_versions_str})]"),
                    Some(env) => format!(" [build ({env}), runtime ({libc_versions_str})]"),
                    None => format!(" [build (unknown), runtime ({libc_versions_str})]"),
                }
            }
            Err(e) => {
                warn!("Cannot get libc version: {e}");
                String::new()
            }
        };
        format!(
            ", libc {}{libc_versions_str}",
            option_env!("CZKAWKA_LIBC").unwrap_or("unknown(cross-compilation?)")
        )
    } else {
        String::new()
    };

    let git_commit = env!("CZKAWKA_GIT_COMMIT_SHORT");
    let official_build = if env!("CZKAWKA_OFFICIAL_BUILD") == "1" {
        "O"
    } else {
        "U"
    };
    let git_date = env!("CZKAWKA_GIT_COMMIT_DATE");

    format!(
        "{app} version: {CZKAWKA_VERSION}({git_commit} {official_build} {git_date}), {debug_release} mode, rust {rust_version}, os {} {} ({} {}), {processors} cpu/threads, features({}): [{}], app cpu version: {app_cpu_version}, os cpu version: {os_cpu_version}{musl_or_glibc}",
        info.os_type(),
        info.version(),
        env::consts::ARCH,
        info.bitness(),
        features.len(),
        features.join(", "),
    )
}

pub fn print_version_mode(app: &str) {
    info!("{}", format_version_string(app));
    if cfg!(debug_assertions) {
        warn!("You are running debug version of app which is a lot of slower than release version.");
    }
    if option_env!("USING_CRANELIFT").is_some() {
        warn!(
            "You are running app with cranelift which is intended only for fast compilation, not runtime performance."
        );
    }
    if cfg!(panic = "abort") {
        warn!(
            "You are running app compiled with panic='abort', which may cause panics when processing untrusted data."
        );
    }
}
