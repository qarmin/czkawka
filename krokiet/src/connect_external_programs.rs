use std::{
    path::{Path, PathBuf, is_separator},
    process::Command,
    thread,
};

use czkawka_core::common::{consts::VIDEO_FILES_EXTENSIONS, image_extensions::IMAGE_EXTENSIONS};
use home::home_dir;
use log::{error, info, warn};
use rfd::FileDialog;
use slint::{ComponentHandle, Model, ModelRc, SharedString, VecModel};

use crate::{
    ActiveTab, Callabler, ExternalProgram, ExternalProgramFiles, GuiState, MainWindow, Settings, SingleMainListModel,
    connect_rfd::{hide_file_dialog_overlay, show_file_dialog_overlay},
    connect_row_selection::{get_highlighted_rows, get_number_of_highlighted_rows},
    external_program_changes::{OpenedFile, OpenedFiles},
    flk,
    settings::external_programs::set_external_programs_model,
};

pub(crate) fn connect_external_programs(app: &MainWindow) {
    connect_edit_programs(app);
    connect_browse_program(app);
    connect_open_in_program(app);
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
    app.global::<Callabler>().on_external_programs_changed(move || {
        update_configured_state(&a.upgrade().expect("Failed to upgrade app :("));
    });
}

fn connect_browse_program(app: &MainWindow) {
    let a = app.as_weak();
    app.global::<Callabler>().on_browse_external_program(move |idx| {
        let app = a.upgrade().expect("Failed to upgrade app :(");
        let current_path = program_path(&get_program(&app, idx as usize));

        show_file_dialog_overlay(&app);

        let weak = a.clone();
        thread::spawn(move || {
            let mut dialog = FileDialog::new();
            if let Some(folder) = current_path.parent().filter(|folder| folder.is_dir()) {
                dialog = dialog.set_directory(folder);
            }
            let picked = dialog.pick_file();

            hide_file_dialog_overlay(&weak);

            if let Some(picked) = picked {
                weak.upgrade_in_event_loop(move |app| set_program_path(&app, idx as usize, &picked))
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
                    .set_matching_external_programs(ModelRc::new(VecModel::from(menu_names(&programs))));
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

//
// State of the button
//

pub(crate) fn is_configured(program: &ExternalProgram) -> bool {
    !program_path(program).as_os_str().is_empty()
}

pub(crate) fn update_configured_state(app: &MainWindow) {
    let configured = app
        .global::<Settings>()
        .get_external_programs()
        .iter()
        .any(|program| is_configured(&program));
    app.global::<GuiState>().set_external_programs_configured(configured);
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
fn set_program_path(app: &MainWindow, idx: usize, path: &Path) {
    let programs = app.global::<Settings>().get_external_programs();
    let Some(mut program) = programs.row_data(idx) else {
        warn!("External program {idx} was removed before its path was chosen");
        return;
    };
    program.path = path.to_string_lossy().as_ref().into();
    programs.set_row_data(idx, program);
    update_configured_state(app);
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

// Same program can be added several times with different arguments, then only they tell the entries apart
fn menu_names(programs: &[ExternalProgram]) -> Vec<SharedString> {
    let names = programs.iter().map(program_name).collect::<Vec<_>>();
    names
        .iter()
        .zip(programs)
        .map(|(name, program)| {
            if names.iter().filter(|other| *other == name).count() > 1 {
                format!("{name} {}", program.arguments).trim_end().into()
            } else {
                name.into()
            }
        })
        .collect()
}

fn program_name(program: &ExternalProgram) -> String {
    let path = program_path(program);
    path.file_stem()
        .unwrap_or(path.as_os_str())
        .to_string_lossy()
        .to_string()
}

// "Copy as path" in Windows Explorer adds quotes
fn program_path(program: &ExternalProgram) -> PathBuf {
    PathBuf::from(expand_home(program.path.trim().trim_matches('"')))
}

// Usually a shell does it, but none is used here
fn expand_home(text: &str) -> String {
    match (text.strip_prefix('~'), home_dir()) {
        (Some(rest), Some(home)) if rest.starts_with(is_separator) => format!("{}{rest}", home.to_string_lossy()),
        _ => text.to_string(),
    }
}

//
// Starting
//

fn start_program(app: &MainWindow, program: &ExternalProgram, files: [OpenedFile; 2]) {
    let mut command = build_command(program, &files[0].path(), &files[1].path());
    let active_tab = app.global::<GuiState>().get_active_tab();
    let opened_files = OpenedFiles::new(active_tab, files, program_name(program));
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
                    program = program.path.to_string(),
                    reason = e.to_string()
                )
                .into(),
            );
        }
    }
}

fn build_command(program: &ExternalProgram, first: &Path, second: &Path) -> Command {
    let (first, second) = (first.to_string_lossy(), second.to_string_lossy());
    let arguments = split_arguments(&program.arguments);
    let uses_placeholders = arguments.iter().any(|a| a.contains("%1") || a.contains("%2"));

    let mut command = base_command(&program_path(program));
    command.args(
        arguments
            .iter()
            .map(|a| fill_placeholders(&expand_home(a), &first, &second)),
    );
    if !uses_placeholders {
        command.args([first.as_ref(), second.as_ref()]);
    }
    command
}

// Windows starts .bat and .cmd files itself, but refuses .ps1 files, and by default PowerShell does not run them either
fn base_command(path: &Path) -> Command {
    if !(cfg!(windows) && has_extension_from(path, &["ps1"])) {
        return Command::new(path);
    }
    let mut command = Command::new("powershell");
    command
        .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-File"])
        .arg(path);
    command
}

// Backslash is not an escape character, because it is common in Windows paths
fn split_arguments(arguments: &str) -> Vec<String> {
    let mut result = Vec::new();
    let mut current: Option<String> = None;
    let mut in_quotes = false;
    for c in arguments.chars() {
        if c == '"' {
            in_quotes = !in_quotes;
            current.get_or_insert_default();
        } else if c.is_whitespace() && !in_quotes {
            result.extend(current.take());
        } else {
            current.get_or_insert_default().push(c);
        }
    }
    result.extend(current);
    result
}

// Single pass, so a file name that contains %1 or %2 is not changed
fn fill_placeholders(argument: &str, first: &str, second: &str) -> String {
    let mut result = String::with_capacity(argument.len() + first.len() + second.len());
    let mut rest = argument;
    while let Some((before, after)) = rest.split_once('%') {
        result.push_str(before);
        if let Some(after) = after.strip_prefix('1') {
            result.push_str(first);
            rest = after;
        } else if let Some(after) = after.strip_prefix('2') {
            result.push_str(second);
            rest = after;
        } else {
            result.push('%');
            rest = after;
        }
    }
    result.push_str(rest);
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{common::create_model_from_model_vec, test_common::get_model_vec};

    fn program(path: &str, arguments: &str, files: ExternalProgramFiles) -> ExternalProgram {
        ExternalProgram {
            path: path.into(),
            arguments: arguments.into(),
            files,
        }
    }

    fn command_line(arguments: &str, first: &str, second: &str) -> Vec<String> {
        let program = program("tool", arguments, ExternalProgramFiles::Any);
        build_command(&program, Path::new(first), Path::new(second))
            .get_args()
            .map(|a| a.to_string_lossy().to_string())
            .collect()
    }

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
    fn files_are_added_at_the_end_without_placeholders() {
        assert_eq!(command_line("", "a b.png", "c.png"), ["a b.png", "c.png"]);
        assert_eq!(command_line("-m hstack", "a", "b"), ["-m", "hstack", "a", "b"]);
    }

    #[test]
    fn placeholders_choose_place_and_order() {
        assert_eq!(command_line("%2 --x %1", "a", "b"), ["b", "--x", "a"]);
        assert_eq!(command_line("--left=\"%1\"", "a b", "c"), ["--left=a b"]);
        assert_eq!(command_line("100% %1", "a", "b"), ["100%", "a"]);
    }

    #[test]
    fn placeholders_inside_file_names_are_kept() {
        assert_eq!(command_line("%1 %2", "x%2.png", "y%1.png"), ["x%2.png", "y%1.png"]);
    }

    #[test]
    fn arguments_are_split_on_whitespace_outside_quotes() {
        assert_eq!(
            split_arguments(r#"  /a "b c"  C:\dir\ "" d"e f"g "#),
            ["/a", "b c", r"C:\dir\", "", "de fg"]
        );
        assert!(split_arguments("  ").is_empty());
    }

    #[test]
    fn quotes_around_program_path_are_ignored() {
        let quoted = program(r#" "/opt/my tools/diff" "#, "", ExternalProgramFiles::Any);
        assert_eq!(program_path(&quoted), Path::new("/opt/my tools/diff"));
        assert!(is_configured(&quoted));
        assert!(!is_configured(&program("  ", "%1", ExternalProgramFiles::Any)));
        assert!(!is_configured(&program("\"\"", "", ExternalProgramFiles::Any)));
    }

    #[test]
    fn home_folder_is_expanded_only_at_the_start() {
        let home = home_dir().unwrap().to_string_lossy().to_string();
        let script = program("~/tools/swap.sh", "", ExternalProgramFiles::Any);
        assert_eq!(program_path(&script), PathBuf::from(format!("{home}/tools/swap.sh")));
        assert_eq!(
            command_line("~/swap.sh a~/b ~other/c ~ %1", "~/a", "b"),
            [format!("{home}/swap.sh").as_str(), "a~/b", "~other/c", "~", "~/a"]
        );
    }

    #[test]
    fn powershell_scripts_are_started_by_powershell_on_windows() {
        let script = program(r"C:\my tools\swap.PS1", "-x", ExternalProgramFiles::Any);
        let command = build_command(&script, Path::new("a b"), Path::new("c"));
        let args = command.get_args().collect::<Vec<_>>();
        if cfg!(windows) {
            assert_eq!(command.get_program(), "powershell");
            assert_eq!(
                args[args.len() - 5..],
                ["-File", r"C:\my tools\swap.PS1", "-x", "a b", "c"]
            );
        } else {
            assert_eq!(command.get_program(), r"C:\my tools\swap.PS1");
            assert_eq!(args, ["-x", "a b", "c"]);
        }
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
        let programs = [
            program("/bin/meld", "", ExternalProgramFiles::Any),
            program("/bin/meld", "--diff %1 %2", ExternalProgramFiles::Any),
            program("/bin/video-compare", "-m hstack", ExternalProgramFiles::Any),
        ];
        assert_eq!(menu_names(&programs), ["meld", "meld --diff %1 %2", "video-compare"]);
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
