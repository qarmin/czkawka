// Keeps the results in step with an external program that moved, renamed, deleted or changed the files it was started with.
// Only these files are checked, so nothing has to be scanned again.

use std::{
    collections::{HashSet, VecDeque},
    fs, io, mem,
    path::{Path, PathBuf},
    process::Child,
    thread,
    time::{Duration, SystemTime},
};

use log::warn;
use slint::{ComponentHandle, Model, ModelRc, SharedString, Timer, VecModel};

use crate::{
    ActiveTab, Callabler, GuiState, LoadImagePreviewRequest, MainWindow, SingleMainListModel,
    connect_row_selection::{checker::set_number_of_enabled_items, reset_selection},
    flk,
    model_operations::remove_single_items_in_groups,
};

const RETRY_INTERVAL: Duration = Duration::from_millis(200);
const MAX_SHOWN_NAMES: usize = 5;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) struct OpenedFile {
    folder: SharedString,
    name: SharedString,
    // Modification date and size, so a row that a newer scan has already updated is left alone
    scanned: [Option<i32>; 4],
}

impl OpenedFile {
    pub(crate) fn from_row(row: &SingleMainListModel, active_tab: ActiveTab) -> Self {
        Self::try_from_row(row, active_tab).unwrap_or_else(|| panic!("Row has no path or name in tab {active_tab:?}"))
    }

    // Headers without a reference file have no texts
    fn try_from_row(row: &SingleMainListModel, active_tab: ActiveTab) -> Option<Self> {
        Some(Self {
            folder: row.val_str.row_data(active_tab.get_str_path_idx())?,
            name: row.val_str.row_data(active_tab.get_str_name_idx())?,
            scanned: scanned_info(row, active_tab),
        })
    }

    pub(crate) fn path(&self) -> PathBuf {
        Path::new(self.folder.as_str()).join(self.name.as_str())
    }
}

fn scanned_info(row: &SingleMainListModel, active_tab: ActiveTab) -> [Option<i32>; 4] {
    let (date_idx, size_idx) = (
        active_tab.get_int_modification_date_idx(),
        active_tab.get_int_size_idx(),
    );
    [date_idx, date_idx + 1, size_idx, size_idx + 1].map(|idx| row.val_int.row_data(idx))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FileState {
    Missing,
    // E.g. no permissions, so nothing is known about the file
    Unknown,
    Present { size: u64, modified: Option<SystemTime> },
}

fn read_states(files: &[OpenedFile]) -> Vec<FileState> {
    files.iter().map(|file| read_state(&file.path())).collect()
}

fn read_state(path: &Path) -> FileState {
    match fs::metadata(path) {
        Ok(metadata) => FileState::Present {
            size: metadata.len(),
            modified: metadata.modified().ok(),
        },
        Err(e) if e.kind() == io::ErrorKind::NotFound => FileState::Missing,
        Err(_) => FileState::Unknown,
    }
}

/// Indexes of opened files.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
struct Changes {
    swapped: Vec<[usize; 2]>,
    // They are not the scanned ones anymore
    gone: Vec<usize>,
}

fn find_changes(before: &[FileState], after: &[FileState]) -> Changes {
    let mut changes = Changes::default();
    if after.contains(&FileState::Unknown) {
        return changes;
    }
    let mut changed = (0..before.len())
        .filter(|&idx| before[idx] != after[idx])
        .collect::<VecDeque<_>>();
    while let Some(first) = changed.pop_front() {
        let is_swapped = |&second: &usize| after[first] == before[second] && after[second] == before[first];
        let second = [before[first], after[first]]
            .iter()
            .all(|state| *state != FileState::Missing)
            .then(|| changed.iter().position(is_swapped))
            .flatten()
            .and_then(|position| changed.remove(position));
        match second {
            Some(second) => changes.swapped.push([first, second]),
            None => changes.gone.push(first),
        }
    }
    changes
}

// Must be created before the program starts
pub(crate) struct OpenedFiles {
    active_tab: ActiveTab,
    files: Vec<OpenedFile>,
    before: Vec<FileState>,
    program_name: String,
}

impl OpenedFiles {
    pub(crate) fn new(active_tab: ActiveTab, files: Vec<OpenedFile>, program_name: String) -> Self {
        let before = read_states(&files);
        Self {
            active_tab,
            files,
            before,
            program_name,
        }
    }

    // Without waiting, a closed program would also stay as a zombie process on Unix until Krokiet exits
    pub(crate) fn update_results_when_closed(self, app: &MainWindow, mut child: Child) {
        let weak = app.as_weak();
        thread::spawn(move || {
            if let Err(e) = child.wait() {
                warn!("Failed to wait for external program: {e}");
                return;
            }
            let changes = self.current_changes();
            if changes != Changes::default() {
                // Fails only when Krokiet was closed before the program
                let _ = weak.upgrade_in_event_loop(move |app| self.update_results_when_possible(&app, changes));
            }
        });
    }

    fn current_changes(&self) -> Changes {
        find_changes(&self.before, &read_states(&self.files))
    }

    fn update_results_when_possible(self, app: &MainWindow, changes: Changes) {
        if !are_rows_in_use(app) {
            self.update_results(app, changes);
            return;
        }
        let weak = app.as_weak();
        Timer::single_shot(RETRY_INTERVAL, move || {
            if let Some(app) = weak.upgrade() {
                self.update_results_when_possible(&app, changes);
            }
        });
    }

    fn update_results(&self, app: &MainWindow, changes: Changes) {
        let model = self.active_tab.get_tool_model(app);
        let mut gone = changes.gone;
        let mut any_swapped = false;
        for pair in changes.swapped {
            if let Some(rows) = swap_files(&model, self.active_tab, pair.map(|idx| &self.files[idx])) {
                for (idx, row) in rows {
                    model.set_row_data(idx, row);
                }
                any_swapped = true;
            } else {
                gone.extend(pair);
            }
        }
        if any_swapped {
            reload_preview(app, self.active_tab);
        }
        if gone.is_empty() {
            return;
        }

        let gone_files = gone.into_iter().map(|idx| &self.files[idx]).collect::<Vec<_>>();
        let Some(rows) = remove_files(&model, self.active_tab, &gone_files) else {
            return;
        };
        let checked_rows = rows.iter().filter(|row| row.checked).count();
        self.active_tab.set_tool_model(app, ModelRc::new(VecModel::from(rows)));
        reset_selection(app, self.active_tab, true);
        set_number_of_enabled_items(app, self.active_tab, checked_rows as u64);

        let mut names = gone_files
            .iter()
            .take(MAX_SHOWN_NAMES)
            .map(|file| file.name.to_string())
            .collect::<Vec<_>>();
        if gone_files.len() > MAX_SHOWN_NAMES {
            names.push(format!("... (+{})", gone_files.len() - MAX_SHOWN_NAMES));
        }
        app.set_text_summary_text(
            flk!(
                "rust_external_program_files_changed",
                program = self.program_name.clone(),
                files = names.join(", ")
            )
            .into(),
        );
    }
}

// Processing works on a copy of the rows and replaces the list at its end. The others remember indexes of rows,
// so with rows removed under them, e.g. a different file than the chosen one would be renamed.
fn are_rows_in_use(app: &MainWindow) -> bool {
    let gui_state = app.global::<GuiState>();
    app.get_processing()
        || gui_state.get_row_menu_open()
        || gui_state.get_rename_popup_open()
        || gui_state.get_compare_visible()
}

// Preview of a swapped file has the same path as before, so it would not be loaded again
fn reload_preview(app: &MainWindow, active_tab: ActiveTab) {
    let gui_state = app.global::<GuiState>();
    if gui_state.get_active_tab() != active_tab || !gui_state.get_preview_visible() {
        return;
    }
    let path = gui_state.get_preview_image_path();
    gui_state.set_preview_image_path("".into());
    app.global::<Callabler>()
        .invoke_load_image_preview(LoadImagePreviewRequest {
            path,
            crop_left: -1,
            crop_top: -1,
            crop_right: -1,
            crop_bottom: -1,
            original_width: -1,
            original_height: -1,
        });
}

// Returns changed rows, or nothing when one of the files is not on the list anymore
fn swap_files(
    model: &ModelRc<SingleMainListModel>,
    active_tab: ActiveTab,
    files: [&OpenedFile; 2],
) -> Option<[(usize, SingleMainListModel); 2]> {
    let find = |file: &OpenedFile| {
        model
            .iter()
            .enumerate()
            .find(|(_, row)| OpenedFile::try_from_row(row, active_tab).as_ref() == Some(file))
    };
    let (mut first, mut second) = (find(files[0])?, find(files[1])?);

    // A row follows its file to the new place, so the file keeps its group and checkbox. A reference file is protected
    // by its place instead, so there the paths stay and everything else changes.
    let with_reference = first.1.header_row || second.1.header_row;
    let (mut first_texts, mut second_texts) = (
        first.1.val_str.iter().collect::<Vec<_>>(),
        second.1.val_str.iter().collect::<Vec<_>>(),
    );
    for idx in [active_tab.get_str_path_idx(), active_tab.get_str_name_idx()] {
        mem::swap(&mut first_texts[idx], &mut second_texts[idx]);
    }
    if with_reference {
        mem::swap(&mut first_texts, &mut second_texts);
        mem::swap(&mut first.1.val_int, &mut second.1.val_int);
    }
    first.1.val_str = ModelRc::new(VecModel::from(first_texts));
    second.1.val_str = ModelRc::new(VecModel::from(second_texts));
    Some([first, second])
}

// Returns remaining rows, or nothing when the files are not on the list anymore.
// Without its reference file, a group no longer shows which of its files can be deleted, so it is removed whole.
fn remove_files(
    model: &ModelRc<SingleMainListModel>,
    active_tab: ActiveTab,
    files: &[&OpenedFile],
) -> Option<Vec<SingleMainListModel>> {
    let files = files.iter().copied().collect::<HashSet<_>>();
    let mut reference_is_gone = false;
    let mut remaining = Vec::with_capacity(model.row_count());
    for mut row in model.iter() {
        let is_gone = OpenedFile::try_from_row(&row, active_tab).is_some_and(|file| files.contains(&file));
        if row.header_row {
            reference_is_gone = is_gone;
        }
        if !is_gone && !reference_is_gone {
            // Highlighted rows are reset together with replacing the list
            row.focused_row = false;
            remaining.push(row);
        }
    }
    (remaining.len() != model.row_count())
        .then(|| remove_single_items_in_groups(remaining, active_tab.get_is_header_mode()))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::{common::create_model_from_model_vec, test_common::get_main_list_model};

    const TAB: ActiveTab = ActiveTab::DuplicateFiles;

    // Size, name, path, modification date; the number tells the content of files apart
    fn file_row(name: &str, content: i32) -> SingleMainListModel {
        let mut row = get_main_list_model();
        row.val_str = create_model_from_model_vec::<SharedString>(&[
            format!("{content} B").into(),
            name.into(),
            "/dir".into(),
            format!("date {content}").into(),
        ]);
        row.val_int = create_model_from_model_vec(&[0, content, 0, content]);
        row
    }

    fn header(reference: Option<&SingleMainListModel>) -> SingleMainListModel {
        let mut row = reference.cloned().unwrap_or_else(get_main_list_model);
        row.header_row = true;
        row.filled_header_row = reference.is_some();
        row
    }

    // Groups: a, b, c and d, e; with reference files a and d are the headers
    pub(crate) fn groups(with_reference: bool) -> ModelRc<SingleMainListModel> {
        let (a, d) = (file_row("a", 1), file_row("d", 4));
        let mut rows = if with_reference {
            vec![header(Some(&a))]
        } else {
            vec![header(None), a]
        };
        rows.extend([file_row("b", 2), file_row("c", 3)]);
        if with_reference {
            rows.push(header(Some(&d)));
        } else {
            rows.extend([header(None), d]);
        }
        rows.push(file_row("e", 5));
        create_model_from_model_vec(&rows)
    }

    pub(crate) fn opened(name: &str, content: i32) -> OpenedFile {
        OpenedFile::from_row(&file_row(name, content), TAB)
    }

    fn gone(gone: Vec<usize>) -> Changes {
        Changes {
            swapped: Vec::new(),
            gone,
        }
    }

    pub(crate) fn update_as_after_program(app: &MainWindow, files: Vec<OpenedFile>) {
        let changes = gone((0..files.len()).collect());
        OpenedFiles::new(TAB, files, "program".to_string()).update_results_when_possible(app, changes);
    }

    // Name with the content of the file, "-" for a header without a file
    pub(crate) fn describe<'a>(rows: impl IntoIterator<Item = &'a SingleMainListModel>) -> Vec<String> {
        rows.into_iter()
            .map(|row| {
                let (Some(name), Some(size)) = (row.val_str.row_data(1), row.val_int.row_data(3)) else {
                    return "-".to_string();
                };
                assert_eq!(row.val_str.row_data(0).unwrap(), format!("{size} B"));
                assert_eq!(row.val_str.row_data(3).unwrap(), format!("date {size}"));
                format!("{name}{size}")
            })
            .collect()
    }

    fn after_swap(model: &ModelRc<SingleMainListModel>, files: [&OpenedFile; 2]) -> Vec<String> {
        for (idx, row) in swap_files(model, TAB, files).unwrap() {
            model.set_row_data(idx, row);
        }
        describe(&model.iter().collect::<Vec<_>>())
    }

    fn state(size: u64) -> FileState {
        FileState::Present { size, modified: None }
    }

    #[test]
    fn changes_are_recognized_from_states_of_files() {
        use FileState::{Missing, Unknown};
        let swapped = |swapped: &[[usize; 2]], gone: &[usize]| Changes {
            swapped: swapped.to_vec(),
            gone: gone.to_vec(),
        };
        let before = [state(1), state(2)];
        for (after, expected) in [
            (before, Changes::default()),
            ([state(2), state(1)], swapped(&[[0, 1]], &[])),
            ([Missing, state(2)], gone(vec![0])),
            ([state(1), state(3)], gone(vec![1])),
            ([state(2), Missing], gone(vec![0, 1])),
            ([Unknown, Missing], Changes::default()),
        ] {
            assert_eq!(find_changes(&before, &after), expected, "{after:?}");
        }
        assert_eq!(
            find_changes(&[Missing, state(2)], &[state(2), Missing]),
            gone(vec![0, 1])
        );

        let before = [1, 2, 3, 4, 5].map(state);
        for (after, expected) in [
            (
                [state(4), Missing, state(5), state(1), state(3)],
                swapped(&[[0, 3], [2, 4]], &[1]),
            ),
            // Every file has the content of another one, but no two are swapped
            ([2, 3, 1, 4, 5].map(state), gone(vec![0, 1, 2])),
            ([state(1), Missing, state(3), state(4), Unknown], Changes::default()),
        ] {
            assert_eq!(find_changes(&before, &after), expected, "{after:?}");
        }
    }

    #[test]
    fn states_are_read_from_disk() {
        let dir = std::env::temp_dir().join(format!("krokiet_external_program_{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let file = |name: &str| OpenedFile {
            folder: dir.to_string_lossy().as_ref().into(),
            name: name.into(),
            scanned: [None; 4],
        };
        fs::write(dir.join("a"), "1").unwrap();
        fs::write(dir.join("b"), "22").unwrap();

        let opened = OpenedFiles::new(TAB, vec![file("a"), file("b")], String::new());
        assert_eq!(opened.current_changes(), Changes::default());
        fs::rename(dir.join("a"), dir.join("tmp")).unwrap();
        assert_eq!(opened.current_changes(), gone(vec![0]));
        fs::rename(dir.join("b"), dir.join("a")).unwrap();
        fs::rename(dir.join("tmp"), dir.join("b")).unwrap();
        assert_eq!(opened.current_changes().swapped, [[0, 1]]);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn swapped_files_keep_their_group_and_checkbox() {
        let model = groups(false);
        let mut row = model.row_data(2).unwrap();
        row.checked = true;
        model.set_row_data(2, row);

        let rows = after_swap(&model, [&opened("b", 2), &opened("e", 5)]);
        assert_eq!(rows, ["-", "a1", "e2", "c3", "-", "d4", "b5"]);
        assert!(model.row_data(2).unwrap().checked);
        assert!(!model.row_data(6).unwrap().checked);
    }

    #[test]
    fn reference_file_keeps_its_place_after_swap() {
        let model = groups(true);
        let rows = after_swap(&model, [&opened("a", 1), &opened("c", 3)]);
        assert_eq!(rows, ["a3", "b2", "c1", "d4", "e5"]);
        assert!(model.row_data(0).unwrap().filled_header_row);
        assert!(!model.row_data(2).unwrap().header_row);
    }

    #[test]
    fn removed_files_leave_no_group_with_one_file() {
        let remaining = |with_reference: bool, files: &[&OpenedFile]| {
            describe(&remove_files(&groups(with_reference), TAB, files).unwrap())
        };
        assert_eq!(remaining(false, &[&opened("b", 2)]), ["-", "a1", "c3", "-", "d4", "e5"]);
        assert_eq!(remaining(false, &[&opened("d", 4)]), ["-", "a1", "b2", "c3"]);
        assert_eq!(remaining(true, &[&opened("b", 2)]), ["a1", "c3", "d4", "e5"]);
        assert_eq!(remaining(true, &[&opened("a", 1)]), ["d4", "e5"]);
    }

    #[test]
    fn rows_from_newer_scan_are_not_changed() {
        let model = groups(false);
        assert!(remove_files(&model, TAB, &[&opened("b", 7)]).is_none());
        assert!(swap_files(&model, TAB, [&opened("a", 2), &opened("b", 1)]).is_none());
    }
}
