use std::{path::Path, thread};

use czkawka_core::common::{consts::VIDEO_FILES_EXTENSIONS, image_extensions::IMAGE_EXTENSIONS};
use log::{error, info, warn};
use slint::{ComponentHandle, Model, ModelRc, SharedString, VecModel};

use crate::{
    ActiveTab, Callabler, ExternalProgram, ExternalProgramFiles, ExternalProgramMenuItem, GuiState, MainWindow,
    Settings, ShortcutConflict, SingleMainListModel,
    connect_rfd::{hide_file_dialog_overlay, show_file_dialog_overlay},
    connect_row_selection::{get_highlighted_rows, get_number_of_highlighted_rows},
    external_program_changes::{OpenedFile, OpenedFiles},
    external_program_command::{build_command, has_program, program_name, replace_program, split_command},
    external_program_picker::{PickedProgram, pick_program},
    external_program_shortcuts::{DEFAULT_MENU_KEY, menu_key, pressed_shortcut, refresh_shortcuts},
    flk,
    settings::external_programs::set_external_programs_model,
};

pub(crate) fn connect_external_programs(app: &MainWindow) {
    connect_edit_programs(app);
    connect_browse_program(app);
    connect_open_in_program(app);
    connect_change_shortcuts(app);
    connect_use_shortcuts(app);
}

fn connect_edit_programs(app: &MainWindow) {
    let a = app.as_weak();
    app.global::<Callabler>().on_add_external_program(move || {
        let app = a.upgrade().expect("Failed to upgrade app :(");
        let mut programs = app
            .global::<Settings>()
            .get_external_programs()
            .iter()
            .collect::<Vec<_>>();
        programs.push(ExternalProgram::default());
        set_external_programs_model(&app, programs);
    });

    let a = app.as_weak();
    app.global::<Callabler>().on_remove_external_program(move |idx| {
        let app = a.upgrade().expect("Failed to upgrade app :(");
        let mut programs = app
            .global::<Settings>()
            .get_external_programs()
            .iter()
            .collect::<Vec<_>>();
        programs.remove(idx as usize);
        set_external_programs_model(&app, programs);
    });

    let a = app.as_weak();
    app.global::<Callabler>().on_move_external_program(move |from, to| {
        let app = a.upgrade().expect("Failed to upgrade app :(");
        let mut programs = app
            .global::<Settings>()
            .get_external_programs()
            .iter()
            .collect::<Vec<_>>();
        let program = programs.remove(from as usize);
        programs.insert(to as usize, program);
        set_external_programs_model(&app, programs);
    });

    let a = app.as_weak();
    app.global::<Callabler>().on_external_programs_changed(move || {
        update_configured_state(&a.upgrade().expect("Failed to upgrade app :("));
    });
}

fn connect_browse_program(app: &MainWindow) {
    let a = app.as_weak();
    app.global::<Callabler>().on_browse_external_program(move |idx| {
        let app = a.upgrade().expect("Failed to upgrade app :(");
        let (current_path, _) = split_command(&get_program(&app, idx as usize).command);

        show_file_dialog_overlay(&app);

        let weak = a.clone();
        thread::spawn(move || {
            let picked = pick_program(current_path.parent().filter(|folder| folder.is_dir()));

            hide_file_dialog_overlay(&weak);

            if let Some(picked) = picked {
                weak.upgrade_in_event_loop(move |app| set_picked_program(&app, idx as usize, &picked))
                    .expect("Failed to update external program");
            }
        });
    });
}

fn connect_open_in_program(app: &MainWindow) {
    let a = app.as_weak();
    app.global::<Callabler>().on_open_in_external_program(move || {
        let app = a.upgrade().expect("Failed to upgrade app :(");
        let Some(files) = get_files_to_open(&app) else {
            return false;
        };
        let programs = get_matching_programs(&app, &files);

        match programs.as_slice() {
            [] => {
                app.invoke_show_error_popup(flk!("rust_external_program_no_match").into());
                false
            }
            [program] => {
                start_program(&app, program, files);
                false
            }
            _ => {
                app.global::<GuiState>()
                    .set_matching_external_programs(ModelRc::new(VecModel::from(menu_items(&programs))));
                true
            }
        }
    });

    let a = app.as_weak();
    app.global::<Callabler>()
        .on_open_in_chosen_external_program(move |menu_idx| {
            let app = a.upgrade().expect("Failed to upgrade app :(");
            let Some(files) = get_files_to_open(&app) else {
                return;
            };
            let programs = get_matching_programs(&app, &files);
            start_program(&app, &programs[menu_idx as usize], files);
        });
}

fn connect_change_shortcuts(app: &MainWindow) {
    let a = app.as_weak();
    app.global::<Callabler>()
        .on_record_external_program_shortcut(move |idx| {
            let app = a.upgrade().expect("Failed to upgrade app :(");
            // Empty after a modifier, which is only the beginning of a shortcut
            let Some(shortcut) = pressed_shortcut(&app) else {
                return false;
            };
            set_program_shortcut(&app, idx as usize, &shortcut.to_string());
            true
        });

    let a = app.as_weak();
    app.global::<Callabler>()
        .on_reset_external_program_shortcut(move |idx| {
            let app = a.upgrade().expect("Failed to upgrade app :(");
            set_program_shortcut(&app, idx as usize, "");
        });

    let a = app.as_weak();
    app.global::<Callabler>().on_record_external_programs_menu_key(move || {
        let app = a.upgrade().expect("Failed to upgrade app :(");
        let Some(shortcut) = pressed_shortcut(&app) else {
            return false;
        };
        set_menu_key(&app, &shortcut.to_string());
        true
    });

    let a = app.as_weak();
    app.global::<Callabler>().on_reset_external_programs_menu_key(move || {
        set_menu_key(&a.upgrade().expect("Failed to upgrade app :("), DEFAULT_MENU_KEY);
    });
}

fn connect_use_shortcuts(app: &MainWindow) {
    let a = app.as_weak();
    app.global::<Callabler>().on_external_programs_key_pressed(move || {
        let app = a.upgrade().expect("Failed to upgrade app :(");
        let Some(shortcut) = pressed_shortcut(&app) else {
            return false;
        };
        let settings = app.global::<Settings>();
        // Other keys are left to the results
        let is_free = |conflict: ShortcutConflict| match conflict {
            ShortcutConflict::None => true,
            ShortcutConflict::OneRow => can_open_two_highlighted_rows(&app),
            ShortcutConflict::Full => false,
        };
        let chosen = if shortcut == menu_key(&app) && is_free(settings.get_external_programs_menu_key_conflict()) {
            Some(-1)
        } else if settings.get_external_programs_direct_shortcuts() {
            find_program_by_shortcut(&app, |program| is_free(program.shortcut_conflict))
        } else {
            None
        };
        app.global::<GuiState>()
            .set_external_program_of_key(chosen.unwrap_or(-1));
        chosen.is_some()
    });

    let a = app.as_weak();
    app.global::<Callabler>().on_external_program_of_pressed_key(move || {
        find_program_by_shortcut(&a.upgrade().expect("Failed to upgrade app :("), |_| true).unwrap_or(-1)
    });
}

//
// State of the button
//

pub(crate) fn is_configured(program: &ExternalProgram) -> bool {
    has_program(&program.command)
}

pub(crate) fn update_configured_state(app: &MainWindow) {
    let configured = app
        .global::<Settings>()
        .get_external_programs()
        .iter()
        .any(|program| is_configured(&program));
    app.global::<GuiState>().set_external_programs_configured(configured);
    refresh_shortcuts(app);
}

pub(crate) fn refresh_available_state(app: &MainWindow) {
    let active_tab = app.global::<GuiState>().get_active_tab();
    set_available_state(app, active_tab, get_number_of_highlighted_rows(active_tab));
}

// Runs on every click, so it must not depend on the size of the list
pub(crate) fn set_available_state(app: &MainWindow, active_tab: ActiveTab, highlighted_rows: usize) {
    let available = match highlighted_rows {
        1 => has_reference_files(&active_tab.get_tool_model(app)),
        2 => active_tab.get_is_header_mode(),
        _ => false,
    };
    app.global::<GuiState>().set_external_programs_available(available);
}

// Not with one row and its reference file, because then the results open that row
fn can_open_two_highlighted_rows(app: &MainWindow) -> bool {
    let gui_state = app.global::<GuiState>();
    gui_state.get_external_programs_available()
        && !app.get_processing()
        && get_number_of_highlighted_rows(gui_state.get_active_tab()) == 2
        && get_files_to_open(app).is_some_and(|files| !get_matching_programs(app, &files).is_empty())
}

// Either every group has a reference file or none has it, so the first header is enough
fn has_reference_files(model: &ModelRc<SingleMainListModel>) -> bool {
    model.row_data(0).is_some_and(|row| row.filled_header_row)
}

//
// Files and programs
//

fn get_files_to_open(app: &MainWindow) -> Option<[OpenedFile; 2]> {
    let active_tab = app.global::<GuiState>().get_active_tab();
    let model = active_tab.get_tool_model(app);
    let (first, second) = find_rows_to_open(&model, &get_highlighted_rows(active_tab, &model))?;
    let file = |idx: usize| OpenedFile::from_row(&get_row(&model, idx), active_tab);
    Some([file(first), file(second)])
}

fn find_rows_to_open(model: &ModelRc<SingleMainListModel>, highlighted_rows: &[usize]) -> Option<(usize, usize)> {
    match *highlighted_rows {
        [first, second] => Some((first, second)),
        [row] => find_reference_row(model, row).map(|reference| (reference, row)),
        _ => None,
    }
}

fn find_reference_row(model: &ModelRc<SingleMainListModel>, row_idx: usize) -> Option<usize> {
    (0..row_idx)
        .rev()
        .map(|idx| (idx, get_row(model, idx)))
        .find(|(_, row)| row.header_row)
        .and_then(|(idx, row)| row.filled_header_row.then_some(idx))
}

fn get_row(model: &ModelRc<SingleMainListModel>, idx: usize) -> SingleMainListModel {
    model
        .row_data(idx)
        .unwrap_or_else(|| panic!("Row idx={idx} out of bounds (row_count={})", model.row_count()))
}

fn get_program(app: &MainWindow, idx: usize) -> ExternalProgram {
    let programs = app.global::<Settings>().get_external_programs();
    programs.row_data(idx).unwrap_or_else(|| {
        panic!(
            "External program idx={idx} out of bounds (row_count={})",
            programs.row_count()
        )
    })
}

// The popup can be used while the file dialog is open, so the row may no longer exist
fn set_picked_program(app: &MainWindow, idx: usize, picked: &PickedProgram) {
    let programs = app.global::<Settings>().get_external_programs();
    let Some(mut program) = programs.row_data(idx) else {
        warn!("External program {idx} was removed before its program was chosen");
        return;
    };
    program.command = replace_program(&program.command, &picked.path, &picked.arguments).into();
    programs.set_row_data(idx, program);
    update_configured_state(app);
}

fn set_program_shortcut(app: &MainWindow, idx: usize, shortcut: &str) {
    let mut program = get_program(app, idx);
    program.shortcut = shortcut.into();
    app.global::<Settings>()
        .get_external_programs()
        .set_row_data(idx, program);
    refresh_shortcuts(app);
}

fn set_menu_key(app: &MainWindow, shortcut: &str) {
    app.global::<Settings>().set_external_programs_menu_key(shortcut.into());
    refresh_shortcuts(app);
}

// Index in the list of programs that match the highlighted files
fn find_program_by_shortcut(app: &MainWindow, is_allowed: impl Fn(&ExternalProgram) -> bool) -> Option<i32> {
    let shortcut = pressed_shortcut(app)?.to_string();
    let is_chosen = |program: &ExternalProgram| program.active_shortcut == shortcut.as_str() && is_allowed(program);
    // Every key of the results gets here, and only programs are cheap to check
    if !app
        .global::<Settings>()
        .get_external_programs()
        .iter()
        .any(|p| is_chosen(&p))
    {
        return None;
    }
    get_matching_programs(app, &get_files_to_open(app)?)
        .iter()
        .position(is_chosen)
        .map(|idx| idx as i32)
}

fn get_matching_programs(app: &MainWindow, files: &[OpenedFile; 2]) -> Vec<ExternalProgram> {
    app.global::<Settings>()
        .get_external_programs()
        .iter()
        .filter(|program| is_configured(program) && files.iter().all(|file| opens(program.files, &file.path())))
        .collect()
}

fn opens(files: ExternalProgramFiles, path: &Path) -> bool {
    match files {
        ExternalProgramFiles::Any => true,
        ExternalProgramFiles::Images => has_extension_from(path, IMAGE_EXTENSIONS),
        ExternalProgramFiles::Videos => has_extension_from(path, VIDEO_FILES_EXTENSIONS),
    }
}

fn has_extension_from(path: &Path, extensions: &[&str]) -> bool {
    path.extension()
        .is_some_and(|extension| extensions.iter().any(|allowed| extension.eq_ignore_ascii_case(allowed)))
}

fn menu_items(programs: &[ExternalProgram]) -> Vec<ExternalProgramMenuItem> {
    let commands = programs
        .iter()
        .map(|program| program.command.as_str())
        .collect::<Vec<_>>();
    menu_names(&commands)
        .into_iter()
        .zip(programs)
        .map(|(name, program)| ExternalProgramMenuItem {
            name,
            shortcut: program.shortcut_label.clone(),
        })
        .collect()
}

// Same program can be added several times with different arguments, then only they tell the entries apart
fn menu_names(commands: &[&str]) -> Vec<SharedString> {
    let names = commands.iter().map(|command| program_name(command)).collect::<Vec<_>>();
    names
        .iter()
        .zip(commands)
        .map(|(name, command)| {
            if names.iter().filter(|other| *other == name).count() > 1 {
                format!("{name} {}", split_command(command).1).trim_end().into()
            } else {
                name.into()
            }
        })
        .collect()
}

//
// Starting
//

fn start_program(app: &MainWindow, program: &ExternalProgram, files: [OpenedFile; 2]) {
    let mut command = build_command(&program.command, &files[0].path(), &files[1].path());
    let active_tab = app.global::<GuiState>().get_active_tab();
    let opened_files = OpenedFiles::new(active_tab, files, program_name(&program.command));
    match command.spawn() {
        Ok(child) => {
            info!("Started external program: {command:?}");
            opened_files.update_results_when_closed(app, child);
        }
        Err(e) => {
            error!("Failed to start external program {command:?}: {e}");
            app.invoke_show_error_popup(
                flk!(
                    "rust_external_program_failed",
                    program = program.command.to_string(),
                    reason = e.to_string()
                )
                .into(),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{common::create_model_from_model_vec, test_common::get_model_vec};

    // Two groups: 0 header, 1-2 files, 3 header, 4-5 files
    fn grouped_model(with_reference: bool) -> ModelRc<SingleMainListModel> {
        let mut rows = get_model_vec(6);
        for header in [0, 3] {
            rows[header].header_row = true;
            rows[header].filled_header_row = with_reference;
        }
        create_model_from_model_vec(&rows)
    }

    #[test]
    fn programs_open_only_their_file_type() {
        for (files, image, video, text) in [
            (ExternalProgramFiles::Any, true, true, true),
            (ExternalProgramFiles::Images, true, false, false),
            (ExternalProgramFiles::Videos, false, true, false),
        ] {
            assert_eq!(opens(files, Path::new("a.JPG")), image, "{files:?}");
            assert_eq!(opens(files, Path::new("a.mkv")), video, "{files:?}");
            assert_eq!(opens(files, Path::new("a.txt")), text, "{files:?}");
            assert_eq!(
                opens(files, Path::new("mkv")),
                files == ExternalProgramFiles::Any,
                "{files:?}"
            );
        }
    }

    #[test]
    fn menu_shows_arguments_only_for_repeated_programs() {
        let commands = ["/bin/meld", "/bin/meld --diff %1 %2", "/bin/video-compare -m hstack"];
        assert_eq!(menu_names(&commands), ["meld", "meld --diff %1 %2", "video-compare"]);
    }

    #[test]
    fn two_highlighted_rows_are_opened_even_with_reference() {
        for with_reference in [false, true] {
            let model = grouped_model(with_reference);
            assert_eq!(find_rows_to_open(&model, &[1, 2]), Some((1, 2)));
            assert_eq!(find_rows_to_open(&model, &[2, 4]), Some((2, 4)));
        }
    }

    #[test]
    fn one_highlighted_row_is_opened_with_reference_of_its_group() {
        let model = grouped_model(true);
        assert!(has_reference_files(&model));
        assert_eq!(find_rows_to_open(&model, &[2]), Some((0, 2)));
        assert_eq!(find_rows_to_open(&model, &[5]), Some((3, 5)));
    }

    #[test]
    fn other_numbers_of_rows_are_not_opened() {
        let model = grouped_model(false);
        assert!(!has_reference_files(&model));
        assert_eq!(find_rows_to_open(&model, &[1]), None);
        assert_eq!(find_rows_to_open(&model, &[]), None);
        assert_eq!(find_rows_to_open(&grouped_model(true), &[1, 2, 4]), None);
    }
}
