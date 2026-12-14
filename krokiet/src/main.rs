// Remove console window in Windows OS
#![windows_subsystem = "windows"]
#![allow(clippy::allow_attributes)]
#![allow(clippy::indexing_slicing)]

use std::{
    process,
    rc::Rc,
    sync::{Arc, atomic::AtomicBool},
    time::Duration,
};

use crossbeam_channel::{Receiver, Sender, unbounded};
use czkawka_core::{
    common::{
        basic_gui_cli::process_cli_args,
        config_cache_path::{print_infos_and_warnings, set_config_cache_path},
        ffmpeg_utils::{check_if_ffprobe_ffmpeg_exists, get_working_hardware_encoders},
        logger::{filtering_messages, print_version_mode, setup_logger},
        progress_data::ProgressData,
    },
    tools::video_optimizer::HardwareEncoder,
};
use file_actions::{
    connect_clean_exif::connect_clean,
    connect_delete::{connect_delete_button, connect_trash_button},
    connect_hardlink::connect_hardlink,
    connect_move::connect_move,
    connect_optimize_video::connect_optimize_video,
    connect_rename::connect_rename,
    connect_symlink::connect_symlink,
};
use log::{error, info};
use slint::{Timer, TimerMode, VecModel};

// TODO - at start this should be used, to be sure that rust models are in sync with slint models
// currently I need to do this manually - https://github.com/slint-ui/slint/issues/7632
// use crate::set_initial_gui_info::set_initial_gui_infos;
use crate::settings::{
    connect_changing_settings_preset, create_default_settings_files, load_initial_settings_from_file,
    save_all_settings_to_file, set_initial_settings_to_gui,
};
use crate::{
    clear_outdated_video_thumbnails::clear_outdated_video_thumbnails,
    common::{check_if_all_included_dirs_are_referenced, check_if_there_are_any_included_folders},
    connect_build_info::{apply_build_info, connect_build_info, start_build_info_background_probes},
    connect_clean_cache::connect_clean_cache,
    connect_column_drag::connect_column_drag,
    connect_compare::connect_compare,
    connect_directories_changes::connect_add_remove_directories,
    connect_open::connect_open_items,
    connect_progress_receiver::connect_progress_gathering,
    connect_row_selection::connect_row_selections,
    connect_save::connect_save,
    connect_scan::{ScanSessions, any_scan_running, connect_scan_button, init_tab_scans},
    connect_select::connect_select,
    connect_show_confirmation::connect_show_confirmation,
    connect_show_preview::connect_show_preview,
    connect_sort::{connect_sort, connect_sort_column},
    connect_stop::connect_stop_button,
    connect_tab_changed::connect_tab_changed,
    connect_translation::connect_translations,
    create_calculate_task_size::create_calculate_task_size,
    disk_usage::connect_disk_usage,
    help::connect_help,
    save_on_exit::SaveOnExit,
    set_initial_gui_info::set_initial_gui_infos,
    set_initial_scroll_list_data_indexes::set_initial_scroll_list_data_indexes,
    shared_models::SharedModels,
    tools_visibility::connect_tools_visibility,
};

mod audio_player;
mod clear_outdated_video_thumbnails;
mod common;
mod connect_build_info;
mod connect_clean_cache;
mod connect_column_drag;
mod connect_compare;
mod connect_directories_changes;
mod connect_open;
mod connect_progress_receiver;
mod connect_rfd;
mod connect_row_selection;
mod connect_save;
mod connect_scan;
mod connect_select;
mod connect_show_confirmation;
mod connect_show_preview;
mod connect_sort;
mod connect_stop;
mod connect_tab_changed;
mod connect_translation;
mod create_calculate_task_size;
mod disk_usage;
mod file_actions;
mod gpu_info;
mod help;
mod localizer_krokiet;
#[cfg(target_os = "macos")]
mod macos_path;
mod model_operations;
mod notification_manager;
mod renderer_selection;
mod save_on_exit;
mod set_initial_gui_info;
mod set_initial_scroll_list_data_indexes;
mod settings;
mod shared_models;
mod simpler_model;
#[cfg(test)]
mod test_common;
mod tools_visibility;
#[cfg(test)]
mod ui_tests;

// Slint's generated code triggers many clippy lints (unwrap_used, indexing_slicing, ...)
// that we enforce ourselves but cannot influence in third-party generated code.
#[allow(
    clippy::all,
    clippy::pedantic,
    clippy::nursery,
    clippy::restriction,
    clippy::cargo,
    unused_qualifications
)]
mod ui {
    slint::include_modules!();
}
pub use ui::*;

fn main() {
    #[cfg(target_os = "macos")]
    macos_path::add_homebrew_to_path();
    #[cfg(target_os = "macos")]
    notification_manager::set_macos_notification_sender();
    renderer_selection::apply_preferred_renderer();
    let config_cache_path_set_result = set_config_cache_path("Czkawka", "Krokiet");
    let cli_args = process_cli_args("Krokiet", "krokiet_gui", std::env::args().skip(1).collect());

    let (base_settings, custom_settings, preset_to_load) = load_initial_settings_from_file(cli_args.as_ref());
    if base_settings.use_manual_application_scale {
        // SAFETY:
        // set_var is safe when using on single threaded context
        unsafe {
            std::env::set_var(
                "SLINT_SCALE_FACTOR",
                format!("{:.2}", base_settings.manual_application_scale),
            );
        }
    }

    setup_logger(false, "krokiet", filtering_messages);
    print_version_mode("Krokiet");
    print_infos_and_warnings(
        config_cache_path_set_result.infos,
        config_cache_path_set_result.warnings,
    );
    print_krokiet_features();
    gpu_info::log_session_info();

    create_default_settings_files();

    let save_on_exit = SaveOnExit::default();
    #[cfg(target_os = "macos")]
    if let Err(e) = save_on_exit::install_quit_hook(&save_on_exit) {
        error!("Error during selecting Slint backend: {e}");
        if let Some(exit_code) = renderer_selection::restart_with_next_renderer() {
            process::exit(exit_code);
        }
        show_critical_error(e.to_string());
        return;
    }

    let app = match MainWindow::new() {
        Ok(app) => app,
        Err(e) => {
            error!("Error during creating main window: {e}");
            if let Some(exit_code) = renderer_selection::restart_with_next_renderer() {
                process::exit(exit_code);
            }
            show_critical_error(e.to_string());
            return;
        }
    };

    configure_system_cjk_fallbacks();
    gpu_info::log_graphics_info_on_renderer_setup(app.window());

    #[cfg(feature = "audio")]
    app.global::<GuiState>().set_audio_feature_enabled(true);

    app.global::<GuiState>().set_notifications_feature_enabled(true);

    let (progress_sender, progress_receiver): (Sender<ProgressData>, Receiver<ProgressData>) = unbounded();
    let stop_flag: Arc<AtomicBool> = Arc::default();

    zeroing_all_models(&app);
    init_tab_scans(&app);

    let shared_models = SharedModels::new_shared();

    // Create audio player for scan completion notifications
    let audio_player = Arc::new(crate::audio_player::AudioPlayer::new());

    set_initial_gui_infos(&app);

    set_initial_scroll_list_data_indexes(&app);

    let original_preset_idx = base_settings.default_preset;
    let cli_tool = cli_args.as_ref().and_then(|c| c.tool);
    let cli_start_scan = cli_args.as_ref().is_some_and(|c| c.start_scan);
    let cli_exit_after_scan = cli_args.as_ref().is_some_and(|c| c.exit_after_scan);
    let explicit_cli_preset_used = cli_args.as_ref().is_some_and(|c| c.preset.is_some());
    set_initial_settings_to_gui(&app, &base_settings, &custom_settings, cli_args, preset_to_load);

    if let Some(tool) = cli_tool {
        app.global::<GuiState>().set_active_tab(ActiveTab::from_tool_type(tool));
        app.global::<Callabler>().invoke_tab_changed();
    }

    if cli_start_scan
        && (!check_if_there_are_any_included_folders(&app) || check_if_all_included_dirs_are_referenced(&app))
    {
        error!(
            "Cannot start the requested scan: no included folders are configured, or all included folders are marked as referenced."
        );
        process::exit(1);
    }

    update_available_hardware_encoders(&app);
    apply_build_info(&app);
    connect_build_info(&app);
    start_build_info_background_probes(&app);

    connect_delete_button(&app, progress_sender.clone(), stop_flag.clone());
    connect_trash_button(&app, progress_sender.clone(), stop_flag.clone());
    let scan_sessions = ScanSessions::default();
    connect_scan_button(
        &app,
        scan_sessions.clone(),
        Arc::clone(&shared_models),
        Arc::clone(&audio_player),
    );
    connect_disk_usage(&app, Arc::clone(&shared_models));
    connect_stop_button(&app, scan_sessions, stop_flag.clone());
    connect_open_items(&app);
    connect_progress_gathering(&app, progress_receiver);
    connect_add_remove_directories(&app);
    connect_show_preview(&app, Arc::clone(&shared_models));
    connect_compare(&app, Arc::clone(&shared_models));
    connect_translations(&app);
    connect_tools_visibility(&app);
    connect_help(&app);
    connect_changing_settings_preset(&app);
    connect_select(&app, &shared_models);
    connect_move(&app, progress_sender.clone(), stop_flag.clone());
    connect_rename(&app, progress_sender.clone(), stop_flag.clone());
    connect_optimize_video(&app, progress_sender.clone(), stop_flag.clone());
    connect_clean(&app, progress_sender.clone(), stop_flag.clone());
    connect_hardlink(&app, progress_sender.clone(), stop_flag.clone());
    connect_symlink(&app, progress_sender, stop_flag);
    connect_save(&app, Arc::clone(&shared_models));
    connect_row_selections(&app);
    connect_sort(&app);
    connect_sort_column(&app);
    connect_column_drag(&app);
    let (task_sender, task_receiver) = std::sync::mpsc::channel();
    connect_tab_changed(&app, task_sender.clone());
    create_calculate_task_size(task_receiver);
    connect_clean_cache(&app, task_sender);
    connect_show_confirmation(&app, Arc::clone(&shared_models));

    clear_outdated_video_thumbnails(&app);

    // Popups gather their size, after starting/closing popup at least once
    // This is simpler solution, than setting sizes of popups manually for each language
    app.invoke_initialize_popup_sizes();

    let _exit_after_scan_timer = cli_exit_after_scan.then(|| {
        let weak = app.as_weak();
        let timer = Timer::default();
        timer.start(TimerMode::Repeated, Duration::from_millis(200), move || {
            let Some(app) = weak.upgrade() else { return };
            if !any_scan_running(&app) {
                slint::quit_event_loop().expect("event loop must be running while this timer fires");
            }
        });
        timer
    });

    if cli_start_scan {
        let active_tab = app.global::<GuiState>().get_active_tab();
        app.invoke_scan_starting(active_tab);
    }

    let app_weak = app.as_weak();
    save_on_exit.set(move || {
        let app = app_weak
            .upgrade()
            .expect("MainWindow dropped before settings were saved");
        save_all_settings_to_file(&app, original_preset_idx, explicit_cli_preset_used);
    });

    match app.run() {
        Ok(()) => save_on_exit.run(),
        Err(e) => {
            error!("Error during running the application: {e}");
            show_critical_error(e.to_string());
        }
    }
    notification_manager::wait_for_pending_notifications();
}

fn configure_system_cjk_fallbacks() {
    let mut collection = slint::fontique_010::shared_collection();
    let han_script = fontique::Script::from_str_unchecked("Hani");
    let simplified_key = fontique::FallbackKey::from((han_script, "zh-CN"));
    let traditional_key = fontique::FallbackKey::from((han_script, "zh-TW"));

    for (label, key, candidates) in [
        (
            "zh-CN",
            simplified_key,
            ["Microsoft YaHei UI", "Microsoft YaHei", "DengXian", "Noto Sans CJK SC", "Noto Sans SC", "SimSun"],
        ),
        (
            "zh-TW",
            traditional_key,
            ["Microsoft JhengHei UI", "Microsoft JhengHei", "Noto Sans CJK TC", "Noto Sans TC", "PingFang TC", "MingLiU"],
        ),
    ] {
        let mut family_ids: Vec<_> = candidates.iter().filter_map(|name| collection.family_by_name(name).map(|family| family.id())).collect();
        if family_ids.is_empty() {
            family_ids = collection.fallback_families(key).collect();
        }
        let family_names: Vec<_> = family_ids.iter().filter_map(|family_id| collection.family_name(*family_id).map(str::to_owned)).collect();

        if family_ids.is_empty() {
            info!("No system font with {label} Han support was detected");
        } else {
            collection.set_fallbacks(key, family_ids.into_iter());
            info!("Using system {label} Han font fallback: {}", family_names.join(", "));
        }
    }

    let default_key = fontique::FallbackKey::new(han_script, None);
    let default_families: Vec<_> = collection.fallback_families(simplified_key).collect();
    if default_families.is_empty() {
        info!("No default system Han font fallback was detected");
    } else {
        collection.set_fallbacks(default_key, default_families.into_iter());
    }
}

pub fn show_critical_error(error: String) {
    rfd::MessageDialog::new()
        .set_title(flk!("rust_init_error_title"))
        .set_description(&flk!("rust_init_error_message", error_message = error))
        .show();
}

pub(crate) fn zeroing_all_models(app: &MainWindow) {
    app.set_empty_folder_model(Rc::new(VecModel::default()).into());
    app.set_empty_files_model(Rc::new(VecModel::default()).into());
    app.set_similar_images_model(Rc::new(VecModel::default()).into());
    app.set_duplicate_files_model(Rc::new(VecModel::default()).into());
    app.set_similar_music_model(Rc::new(VecModel::default()).into());
    app.set_big_files_model(Rc::new(VecModel::default()).into());
    app.set_bad_extensions_model(Rc::new(VecModel::default()).into());
    app.set_bad_names_model(Rc::new(VecModel::default()).into());
    app.set_broken_files_model(Rc::new(VecModel::default()).into());
    app.set_similar_videos_model(Rc::new(VecModel::default()).into());
    app.set_invalid_symlinks_model(Rc::new(VecModel::default()).into());
    app.set_temporary_files_model(Rc::new(VecModel::default()).into());
    app.set_video_optimizer_model(Rc::new(VecModel::default()).into());
}

#[allow(clippy::allow_attributes)]
#[allow(unfulfilled_lint_expectations)] // Happens only on release build
#[expect(clippy::vec_init_then_push)]
#[expect(unused_mut)]
pub(crate) fn print_available_hw_accelerations() {
    let hw_accels = czkawka_core::common::ffmpeg_utils::get_available_hw_accelerations();
    info!(
        "Available HW accelerations({}): [{}]",
        hw_accels.len(),
        hw_accels.join(", ")
    );
}

/// Probe which hardware encoders actually work on this machine and restrict the combo-box
/// model to those. Runs in a background thread with per-encoder timeouts so driver issues
/// or device initialization problems cannot stall the event loop. If ffmpeg is absent the
/// default hardcoded list is kept.
fn update_available_hardware_encoders(app: &MainWindow) {
    let settings = app.global::<Settings>();
    let current_value = settings.get_video_optimizer_sub_hardware_encoder_value().to_string();

    let app_weak = app.as_weak();
    std::thread::spawn(move || {
        print_available_hw_accelerations();
        if !check_if_ffprobe_ffmpeg_exists() {
            return;
        }
        let working = get_working_hardware_encoders();
        info!(
            "Working HW encoders({}): [{}]",
            working.len(),
            working
                .iter()
                .map(|e| e.as_display_name())
                .collect::<Vec<_>>()
                .join(", ")
        );

        let _ = slint::invoke_from_event_loop(move || {
            let Some(app) = app_weak.upgrade() else { return };
            let settings = app.global::<Settings>();
            let current_encoder = current_value
                .to_lowercase()
                .parse::<HardwareEncoder>()
                .unwrap_or_default();

            let all_encoders: Vec<HardwareEncoder> = std::iter::once(HardwareEncoder::None).chain(working).collect();
            let new_index = all_encoders.iter().position(|&e| e == current_encoder).unwrap_or(0) as i32;
            let config: Vec<slint::SharedString> = all_encoders
                .iter()
                .map(|e| slint::SharedString::from(e.as_display_name()))
                .collect();

            settings.set_video_optimizer_sub_hardware_encoder_config(Rc::new(VecModel::from(config)).into());
            settings.set_video_optimizer_sub_hardware_encoder_index(new_index);
        });
    });
}

#[allow(clippy::allow_attributes, clippy::vec_init_then_push, unused_mut)]
pub(crate) fn print_krokiet_features() {
    let mut features: Vec<&str> = Vec::new();

    #[cfg(feature = "audio")]
    features.push("audio");
    #[cfg(feature = "software")]
    features.push("software");
    #[cfg(feature = "femtovg")]
    features.push("femtovg");
    #[cfg(feature = "winit_femtovg")]
    features.push("winit_femtovg");
    #[cfg(feature = "winit_software")]
    features.push("winit_software");
    #[cfg(feature = "femtovg_wgpu")]
    features.push("femtovg_wgpu");
    #[cfg(feature = "vello")]
    features.push("vello");

    info!("Krokiet features({}): [{}]", features.len(), features.join(", "));
}
