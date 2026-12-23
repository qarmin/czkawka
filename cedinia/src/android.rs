//! The Android entry point: the activity of the APK calls `android_main`.

use std::time::{Duration, Instant};

use zelazo::{
    android::{self, AndroidApp},
    shell::{FrameRecord, Renderer, Shell, SlowFrame, WindowOptions, run_app_in},
};

use crate::{Cedinia, android_log, backend, bundled_font, look};

const CACHE_DIR: &str = "cache";
const CONFIG_DIR: &str = "config";

/// The cache and the configuration of `czkawka_core` live in the private directory of the app: Android has no home directory.
fn init_core_paths() {
    match android::activity::files_dir() {
        Ok(base) => backend::init_paths(Some((base.join(CACHE_DIR), base.join(CONFIG_DIR)))),
        Err(error) => log::warn!("no private directory of the app, scans run without a cache: {error}"),
    }
}

/// Debug builds log how the frames go: one line per period, and every frame that takes longer than a refresh or two.
const FRAME_SUMMARY_EVERY: Duration = Duration::from_secs(5);
const SLOW_FRAME: Duration = Duration::from_millis(24);

fn report_slow_frame(record: &FrameRecord, took: Duration) {
    log::warn!(
        "slow frame {:.1} ms: view {} layout {} scene {} raster {} paint {} present {} gpu {:?} us, uploaded {} B",
        took.as_secs_f64() * 1000.0,
        record.stages.view_us,
        record.stages.layout_us,
        record.stages.scene_us,
        record.stages.raster_us,
        record.paint_us,
        record.present_us,
        record.gpu_us,
        record.uploaded_bytes,
    );
}

#[expect(
    clippy::no_mangle_with_rust_abi,
    reason = "android-activity looks up android_main with the Rust ABI"
)]
#[unsafe(no_mangle)]
fn android_main(app: AndroidApp) {
    let started = Instant::now();
    android_log::init();
    log::info!("startup: android_main entered");
    // zelazo::android::run cannot set the theme and the assets of the harness, so the shell is opened here.
    let result = Shell::for_android(app).and_then(|shell| {
        // The shell has set up the Android bridge, so the private directory is known only from here on.
        log::info!("startup: shell opened after {} ms", started.elapsed().as_millis());
        init_core_paths();
        android_log::attach_file();
        let emulator = android::device::is_emulator().unwrap_or(false);
        let options = bundled_font::apply(WindowOptions {
            renderer: if emulator { Renderer::Cpu } else { Renderer::Auto },
            frame_summary: cfg!(feature = "frame-log").then_some(FRAME_SUMMARY_EVERY),
            slow_frame: cfg!(feature = "frame-log").then_some(SlowFrame {
                threshold: SLOW_FRAME,
                report: report_slow_frame,
            }),
            ..WindowOptions::default()
        });
        log::info!(
            "startup: window options ready after {} ms",
            started.elapsed().as_millis()
        );
        let app = Cedinia::persistent();
        log::info!("startup: app state loaded after {} ms", started.elapsed().as_millis());
        let dark = app.prefs.dark;
        run_app_in(shell, app, options, move |harness| {
            log::info!("startup: harness built after {} ms", started.elapsed().as_millis());
            zelazo::protocol::Server::new(harness.theme(look::theme(dark)).assets(look::assets()))
        })
    });
    if let Err(error) = &result {
        log::error!("cedinia: {error}");
    }
    log::info!("android_main returns after {} ms", started.elapsed().as_millis());
    // winit cannot make a second event loop in a process, and Android reuses the process for the next launch.
    std::process::exit(i32::from(result.is_err()));
}

pub(crate) fn files_access() -> Option<bool> {
    android::permissions::has_all_files_access().ok()
}

/// Whether the system lets the app show notifications.
pub(crate) fn notifications_enabled() -> Option<bool> {
    android::notifications::are_enabled().ok()
}

/// Asks for the permission, or opens the settings page of the app when the dialog has nothing to ask.
pub(crate) fn enable_notifications() {
    match android::notifications::ask_permission() {
        Ok(Some(_)) => {}
        Ok(None) => {
            if let Err(error) = android::notifications::open_settings() {
                log::warn!("notification settings: {error}");
            }
        }
        Err(error) => log::warn!("notification permission: {error}"),
    }
}

pub(crate) fn request_files_access() {
    if let Err(error) = android::permissions::request_all_files_access() {
        log::warn!("all files access: {error}");
    }
}
