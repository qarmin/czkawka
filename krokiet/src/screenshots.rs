//! Screenshot mode for comparing Krokiet with its ports: with `KROKIET_SCREENSHOTS=<dir>` the application visits every
//! tool, tool settings window and popup in a fixed order, saves each state as `<dir>/<name>.png` (the window itself, no
//! display grabbing) and quits. The names are shared with `krokiet_zelazo`, see `krokiet_zelazo/docs/COMPARISON.md`.

use std::{
    path::PathBuf,
    time::{Duration, Instant},
};

use log::{error, info};
use slint::{ComponentHandle, PhysicalSize, Timer, TimerMode};

use crate::{
    ActiveTab, Callabler, GuiState, MainWindow, Translations,
    connect_scan::any_scan_running,
    flk,
    screenshots_gallery::{self, Gallery},
};

const TICK: Duration = Duration::from_millis(100);
/// The real confirmation appends the note about volumes without a trash; the screenshot mode opens the popup directly.
const TRASH_POPUP: &str = "trash";
const SETTLE: Duration = Duration::from_millis(700);
const MINIMUM_SCAN: Duration = Duration::from_millis(500);
const WINDOW_SIZE: (u32, u32) = (1100, 900);
pub const ENV_DIR: &str = "KROKIET_SCREENSHOTS";
/// What every scan reports as its duration in screenshot mode, so two runs of one backend show the same text.
const FIXED_SCAN_TIME: &str = "20ms";
/// Keeps only the screens whose name starts with this prefix, for a quick look at one of them.
const ENV_ONLY: &str = "KROKIET_SCREENSHOTS_ONLY";

const TOOLS: [(ActiveTab, &str); 16] = [
    (ActiveTab::DuplicateFiles, "duplicate_files"),
    (ActiveTab::EmptyFolders, "empty_folders"),
    (ActiveTab::BigFiles, "big_files"),
    (ActiveTab::EmptyFiles, "empty_files"),
    (ActiveTab::TemporaryFiles, "temporary_files"),
    (ActiveTab::SimilarImages, "similar_images"),
    (ActiveTab::SimilarVideos, "similar_videos"),
    (ActiveTab::SimilarMusic, "music_duplicates"),
    (ActiveTab::InvalidSymlinks, "invalid_symlinks"),
    (ActiveTab::BrokenFiles, "broken_files"),
    (ActiveTab::BadExtensions, "bad_extensions"),
    (ActiveTab::BadNames, "bad_names"),
    (ActiveTab::ExifRemover, "exif_remover"),
    (ActiveTab::VideoOptimizer, "video_optimizer"),
    (ActiveTab::DiskUsage, "disk_usage"),
    (ActiveTab::FileSearch, "file_search"),
];

/// A popup of the main window: the name of its screenshot, the argument of `shot_open` and the tool it is shown over.
const POPUPS: [(&str, &str, ActiveTab); 24] = [
    ("settings", "settings", ActiveTab::DuplicateFiles),
    ("settings_search", "settings_search", ActiveTab::DuplicateFiles),
    ("scope", "scope", ActiveTab::DuplicateFiles),
    ("scope_disk_usage", "scope", ActiveTab::DiskUsage),
    ("scope_empty_folders", "scope", ActiveTab::EmptyFolders),
    ("folder_set_name", "folder_set_name", ActiveTab::DuplicateFiles),
    ("help", "help", ActiveTab::DuplicateFiles),
    ("other_apps", "other_apps", ActiveTab::DuplicateFiles),
    ("clean_cache", "clean_cache", ActiveTab::DuplicateFiles),
    ("new_directory", "new_directory", ActiveTab::DuplicateFiles),
    ("select", "select", ActiveTab::DuplicateFiles),
    ("sort", "sort", ActiveTab::DuplicateFiles),
    ("custom_select", "custom_select", ActiveTab::DuplicateFiles),
    ("delete", "delete", ActiveTab::DuplicateFiles),
    ("trash", "trash", ActiveTab::DuplicateFiles),
    ("move", "move", ActiveTab::DuplicateFiles),
    ("save", "save", ActiveTab::DuplicateFiles),
    ("hardlink", "hardlink", ActiveTab::DuplicateFiles),
    ("softlink", "softlink", ActiveTab::DuplicateFiles),
    ("rename_bad_extensions", "rename_extension", ActiveTab::BadExtensions),
    ("rename_bad_names", "rename_bad_name", ActiveTab::BadNames),
    ("clean_exif", "clean", ActiveTab::ExifRemover),
    ("optimize", "reencode", ActiveTab::VideoOptimizer),
    ("crop_video", "crop", ActiveTab::VideoOptimizer),
];

#[derive(Clone, Copy)]
enum Action {
    ScanTool(ActiveTab),
    ToolSettings(ActiveTab),
    Popup(&'static str, ActiveTab),
    About,
    LeftPanelCollapsed,
    Gallery(usize),
    Compare(i32, usize),
}

/// The compare view: the screenshot name, the mode (`ImageCompareOverlay.shot_mode`) and how many groups forward from the first it opens.
const COMPARES: [(&str, i32, usize); 8] = [
    ("plain", 0, 0),
    ("info", 1, 0),
    ("diff", 2, 0),
    ("split", 3, 0),
    ("transparent", 4, 0),
    ("diff_other_resolution", 2, 1),
    ("info_other_resolution", 1, 1),
    ("split_third_group", 3, 2),
];

struct Step {
    name: String,
    action: Action,
}

fn steps() -> Vec<Step> {
    let mut steps = Vec::new();
    for (tab, key) in TOOLS {
        steps.push(Step {
            name: format!("tool__{key}"),
            action: Action::ScanTool(tab),
        });
        steps.push(Step {
            name: format!("tool_settings__{key}"),
            action: Action::ToolSettings(tab),
        });
    }
    for (name, mode, groups_forward) in COMPARES {
        steps.push(Step {
            name: format!("compare__{name}"),
            action: Action::Compare(mode, groups_forward),
        });
    }
    for (name, open, tab) in POPUPS {
        steps.push(Step {
            name: format!("popup__{name}"),
            action: Action::Popup(open, tab),
        });
    }
    steps.push(Step {
        name: "screen__about".to_owned(),
        action: Action::About,
    });
    steps.push(Step {
        name: "screen__left_panel_collapsed".to_owned(),
        action: Action::LeftPanelCollapsed,
    });
    for page in 0..screenshots_gallery::PAGES {
        steps.push(Step {
            name: format!("screen__widget_gallery_{page}"),
            action: Action::Gallery(page),
        });
    }
    steps
}

fn select_tab(app: &MainWindow, tab: ActiveTab) {
    app.global::<GuiState>().set_active_tab(tab);
    app.global::<Callabler>().invoke_tab_changed();
}

fn run(app: &MainWindow, action: Action) -> Option<Gallery> {
    app.global::<GuiState>().set_compare_visible(false);
    app.invoke_shot_close();
    Gallery::end(app);
    app.global::<GuiState>().set_left_panel_collapsed(false);
    match action {
        Action::ScanTool(tab) => {
            select_tab(app, tab);
            app.invoke_scan_starting(tab);
        }
        Action::ToolSettings(tab) => {
            select_tab(app, tab);
            app.invoke_shot_open("tool_settings".into());
        }
        Action::Popup(open, tab) => {
            select_tab(app, tab);
            if open == TRASH_POPUP {
                let text = format!(
                    "{}\n\n{}",
                    flk!("rust_trash_confirmation"),
                    flk!("rust_trash_confirmation_unsupported_volumes")
                );
                app.global::<Translations>().set_trash_confirmation_text(text.into());
            }
            app.invoke_shot_open(open.into());
        }
        Action::About => select_tab(app, ActiveTab::About),
        Action::LeftPanelCollapsed => {
            select_tab(app, ActiveTab::DuplicateFiles);
            app.global::<GuiState>().set_left_panel_collapsed(true);
        }
        Action::Gallery(page) => return Some(Gallery::begin(app, page)),
        Action::Compare(mode, _) => {
            select_tab(app, ActiveTab::SimilarImages);
            app.set_shot_compare_mode(mode);
            app.invoke_scan_starting(ActiveTab::SimilarImages);
        }
    }
    None
}

fn save(app: &MainWindow, directory: &std::path::Path, name: &str) {
    let result = app
        .window()
        .take_snapshot()
        .map_err(|error| error.to_string())
        .and_then(|buffer| {
            let path = directory.join(format!("{name}.png"));
            image::save_buffer(
                &path,
                buffer.as_bytes(),
                buffer.width(),
                buffer.height(),
                image::ColorType::Rgba8,
            )
            .map_err(|error| format!("{}: {error}", path.display()))
        });
    match result {
        Ok(()) => info!("screenshot {name}"),
        Err(error) => error!("screenshot {name} failed: {error}"),
    }
}

/// Starts the visit when `KROKIET_SCREENSHOTS` is set; the returned timer has to live as long as the application.
pub fn start(app: &MainWindow) -> Option<Timer> {
    let directory = PathBuf::from(std::env::var_os(ENV_DIR)?);
    if let Err(error) = std::fs::create_dir_all(&directory) {
        error!("cannot create {}: {error}", directory.display());
        return None;
    }
    app.window().set_size(PhysicalSize::new(WINDOW_SIZE.0, WINDOW_SIZE.1));
    let weak = app.as_weak();
    let mut steps = steps();
    if let Ok(prefix) = std::env::var(ENV_ONLY) {
        steps.retain(|step| step.name.starts_with(&prefix));
    }
    let mut at = 0;
    let mut started: Option<Instant> = None;
    let mut compare_opened = false;
    let mut forward_done = 0;
    let mut gallery: Option<Gallery> = None;
    let timer = Timer::default();
    timer.start(TimerMode::Repeated, TICK, move || {
        let Some(app) = weak.upgrade() else { return };
        let Some(step) = steps.get(at) else {
            slint::quit_event_loop().expect("event loop runs while the timer fires");
            return;
        };
        let Some(since) = started else {
            gallery = run(&app, step.action);
            started = Some(Instant::now());
            return;
        };
        if let Some(page) = gallery.as_mut() {
            if page.poll(&app, &directory, &step.name) {
                gallery = None;
                at += 1;
                started = None;
            }
            return;
        }
        let scanning = matches!(step.action, Action::ScanTool(_));
        if let (Action::Compare(..), false) = (step.action, compare_opened) {
            if since.elapsed() >= MINIMUM_SCAN && !any_scan_running(&app) && since.elapsed() >= SETTLE {
                app.global::<Callabler>().invoke_compare_open();
                forward_done = 0;
                compare_opened = true;
                started = Some(Instant::now());
            }
            return;
        }
        if let Action::Compare(_, groups_forward) = step.action
            && forward_done < groups_forward
            && since.elapsed() >= SETTLE
        {
            app.global::<Callabler>().invoke_compare_next_group();
            forward_done += 1;
            started = Some(Instant::now());
            return;
        }
        let ready = if scanning {
            since.elapsed() >= MINIMUM_SCAN && !any_scan_running(&app) && since.elapsed() >= SETTLE
        } else {
            since.elapsed() >= SETTLE
        };
        if ready {
            save(&app, &directory, &step.name);
            at += 1;
            started = None;
            compare_opened = false;
        }
    });
    Some(timer)
}

pub fn scan_time(duration: Duration) -> String {
    if std::env::var_os(ENV_DIR).is_some() {
        FIXED_SCAN_TIME.to_owned()
    } else {
        czkawka_core::common::format_time(duration)
    }
}
