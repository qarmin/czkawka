use std::{mem, thread};

use log::{error, info, warn};
use slint::{ComponentHandle, Model, ModelRc, SharedString, VecModel};

use crate::{
    ActiveTab, Callabler, ExternalProgram, ExternalProgramMenuItem, GuiState, MainWindow, Settings, ShortcutConflict,
    connect_rfd::{hide_file_dialog_overlay, show_file_dialog_overlay},
    connect_row_selection::get_number_of_highlighted_rows,
    external_program_changes::{OpenedFile, OpenedFiles},
    external_program_command::{build_command, has_program, is_too_long, program_name, replace_program, split_command},
    external_program_files::{MatchingProgram, can_open_rows, get_matching_programs},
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
        let mut programs = get_matching_programs(&app);

        match programs.as_mut_slice() {
            [] => {
                app.invoke_show_error_popup(flk!("rust_external_program_no_match").into());
                false
            }
            [(program, files)] => {
                start_program(&app, program, mem::take(files));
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
            let (program, files) = get_matching_programs(&app).swap_remove(menu_idx as usize);
            start_program(&app, &program, files);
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
            ShortcutConflict::OneRow => can_open_more_rows(&app),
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
    // Only some programs open more than two files
    refresh_available_state(app);
}

pub(crate) fn refresh_available_state(app: &MainWindow) {
    let active_tab = app.global::<GuiState>().get_active_tab();
    set_available_state(app, active_tab, get_number_of_highlighted_rows(active_tab));
}

pub(crate) fn set_available_state(app: &MainWindow, active_tab: ActiveTab, highlighted_rows: usize) {
    app.global::<GuiState>()
        .set_external_programs_available(can_open_rows(app, active_tab, highlighted_rows));
}

// Not with one row, because then the results open it
fn can_open_more_rows(app: &MainWindow) -> bool {
    let gui_state = app.global::<GuiState>();
    gui_state.get_external_programs_available()
        && !app.get_processing()
        && get_number_of_highlighted_rows(gui_state.get_active_tab()) > 1
        && !get_matching_programs(app).is_empty()
}

//
// Programs
//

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
    get_matching_programs(app)
        .iter()
        .position(|(program, _)| is_chosen(program))
        .map(|idx| idx as i32)
}

fn menu_items(programs: &[MatchingProgram]) -> Vec<ExternalProgramMenuItem> {
    let commands = programs
        .iter()
        .map(|(program, _)| program.command.as_str())
        .collect::<Vec<_>>();
    menu_names(&commands)
        .into_iter()
        .zip(programs)
        .map(|(name, (program, _))| ExternalProgramMenuItem {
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

fn start_program(app: &MainWindow, program: &ExternalProgram, files: Vec<OpenedFile>) {
    let paths = files.iter().map(OpenedFile::path).collect::<Vec<_>>();
    let mut command = build_command(&program.command, &paths);
    if is_too_long(&command) {
        app.invoke_show_error_popup(
            flk!(
                "rust_external_program_too_many_files",
                program = program_name(&program.command),
                count = files.len()
            )
            .into(),
        );
        return;
    }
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

    #[test]
    fn menu_shows_arguments_only_for_repeated_programs() {
        let commands = ["/bin/meld", "/bin/meld --diff %1 %2", "/bin/video-compare -m hstack"];
        assert_eq!(menu_names(&commands), ["meld", "meld --diff %1 %2", "video-compare"]);
    }
}
