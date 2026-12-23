// Keeps the results in step with an external program that moved, renamed, deleted or changed the files it was started with.
// Only these files are checked, so nothing has to be scanned again.

use std::{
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

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct OpenedFile {
    folder: SharedString,
    name: SharedString,
    // Modification date and size, so a row that a newer scan has already updated is left alone
    scanned: [Option<i32>; 4],
}

impl OpenedFile {
    pub(crate) fn from_row(row: &SingleMainListModel, active_tab: ActiveTab) -> Self {
        let text = |idx: usize| {
            row.val_str
                .row_data(idx)
                .unwrap_or_else(|| panic!("Row has no column {idx} in tab {active_tab:?}"))
        };
        Self {
            folder: text(active_tab.get_str_path_idx()),
            name: text(active_tab.get_str_name_idx()),
            scanned: scanned_info(row, active_tab),
        }
    }

    pub(crate) fn path(&self) -> PathBuf {
        Path::new(self.folder.as_str()).join(self.name.as_str())
    }

    fn is_in_row(&self, row: &SingleMainListModel, active_tab: ActiveTab) -> bool {
        row.val_str.row_data(active_tab.get_str_name_idx()).as_ref() == Some(&self.name)
            && row.val_str.row_data(active_tab.get_str_path_idx()).as_ref() == Some(&self.folder)
            && scanned_info(row, active_tab) == self.scanned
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Change {
    Nothing,
    Swapped,
    // Which of the files are not the scanned ones anymore
    Gone([bool; 2]),
}

fn find_change(before: [FileState; 2], after: [FileState; 2]) -> Change {
    if before == after || after.contains(&FileState::Unknown) {
        return Change::Nothing;
    }
    if after == [before[1], before[0]] && !after.contains(&FileState::Missing) {
        return Change::Swapped;
    }
    Change::Gone([before[0] != after[0], before[1] != after[1]])
}

// Must be created before the program starts
pub(crate) struct OpenedFiles {
    active_tab: ActiveTab,
    files: [OpenedFile; 2],
    before: [FileState; 2],
    program_name: String,
}

impl OpenedFiles {
    pub(crate) fn new(active_tab: ActiveTab, files: [OpenedFile; 2], program_name: String) -> Self {
        let before = [read_state(&files[0].path()), read_state(&files[1].path())];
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
            let change = self.current_change();
            if change != Change::Nothing {
                // Fails only when Krokiet was closed before the program
                let _ = weak.upgrade_in_event_loop(move |app| self.update_results_when_possible(&app, change));
            }
        });
    }

    fn current_change(&self) -> Change {
        let after = [read_state(&self.files[0].path()), read_state(&self.files[1].path())];
        find_change(self.before, after)
    }

    fn update_results_when_possible(self, app: &MainWindow, change: Change) {
        if !are_rows_in_use(app) {
            self.update_results(app, change);
            return;
        }
        let weak = app.as_weak();
        Timer::single_shot(RETRY_INTERVAL, move || {
            if let Some(app) = weak.upgrade() {
                self.update_results_when_possible(&app, change);
            }
        });
    }

    fn update_results(&self, app: &MainWindow, change: Change) {
        let model = self.active_tab.get_tool_model(app);
        let gone = match change {
            Change::Nothing => return,
            Change::Swapped => {
                if let Some(rows) = swap_files(&model, self.active_tab, &self.files) {
                    for (idx, row) in rows {
                        model.set_row_data(idx, row);
                    }
                    reload_preview(app, self.active_tab);
                    return;
                }
                [true, true]
            }
            Change::Gone(gone) => gone,
        };

        let gone_files = self
            .files
            .iter()
            .zip(gone)
            .filter_map(|(file, gone)| gone.then_some(file))
            .collect::<Vec<_>>();
        let Some(rows) = remove_files(&model, self.active_tab, &gone_files) else {
            return;
        };
        let checked_rows = rows.iter().filter(|row| row.checked).count();
        self.active_tab.set_tool_model(app, ModelRc::new(VecModel::from(rows)));
        reset_selection(app, self.active_tab, true);
        set_number_of_enabled_items(app, self.active_tab, checked_rows as u64);

        let names = gone_files.iter().map(|file| file.name.as_str()).collect::<Vec<_>>();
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
    files: &[OpenedFile; 2],
) -> Option<[(usize, SingleMainListModel); 2]> {
    let find = |file: &OpenedFile| {
        model
            .iter()
            .enumerate()
            .find(|(_, row)| file.is_in_row(row, active_tab))
    };
    let (mut first, mut second) = (find(&files[0])?, find(&files[1])?);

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
    let mut reference_is_gone = false;
    let mut remaining = Vec::with_capacity(model.row_count());
    for mut row in model.iter() {
        let is_gone = files.iter().any(|file| file.is_in_row(&row, active_tab));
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

    pub(crate) fn update_as_after_program(app: &MainWindow, files: [OpenedFile; 2], gone: [bool; 2]) {
        OpenedFiles::new(TAB, files, "program".to_string()).update_results_when_possible(app, Change::Gone(gone));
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

    fn after_swap(model: &ModelRc<SingleMainListModel>, files: &[OpenedFile; 2]) -> Vec<String> {
        for (idx, row) in swap_files(model, TAB, files).unwrap() {
            model.set_row_data(idx, row);
        }
        describe(&model.iter().collect::<Vec<_>>())
    }

    fn state(size: u64) -> FileState {
        FileState::Present { size, modified: None }
    }

    #[test]
    fn change_is_recognized_from_states_of_both_files() {
        use FileState::{Missing, Unknown};
        let before = [state(1), state(2)];
        for (after, expected) in [
            (before, Change::Nothing),
            ([state(2), state(1)], Change::Swapped),
            ([Missing, state(2)], Change::Gone([true, false])),
            ([state(1), state(3)], Change::Gone([false, true])),
            ([state(2), Missing], Change::Gone([true, true])),
            ([Unknown, Missing], Change::Nothing),
        ] {
            assert_eq!(find_change(before, after), expected, "{after:?}");
        }
        assert_eq!(
            find_change([Missing, state(2)], [state(2), Missing]),
            Change::Gone([true, true])
        );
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

        let opened = OpenedFiles::new(TAB, [file("a"), file("b")], String::new());
        assert_eq!(opened.current_change(), Change::Nothing);
        fs::rename(dir.join("a"), dir.join("tmp")).unwrap();
        assert_eq!(opened.current_change(), Change::Gone([true, false]));
        fs::rename(dir.join("b"), dir.join("a")).unwrap();
        fs::rename(dir.join("tmp"), dir.join("b")).unwrap();
        assert_eq!(opened.current_change(), Change::Swapped);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn swapped_files_keep_their_group_and_checkbox() {
        let model = groups(false);
        let mut row = model.row_data(2).unwrap();
        row.checked = true;
        model.set_row_data(2, row);

        let rows = after_swap(&model, &[opened("b", 2), opened("e", 5)]);
        assert_eq!(rows, ["-", "a1", "e2", "c3", "-", "d4", "b5"]);
        assert!(model.row_data(2).unwrap().checked);
        assert!(!model.row_data(6).unwrap().checked);
    }

    #[test]
    fn reference_file_keeps_its_place_after_swap() {
        let model = groups(true);
        let rows = after_swap(&model, &[opened("a", 1), opened("c", 3)]);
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
        assert!(swap_files(&model, TAB, &[opened("a", 2), opened("b", 1)]).is_none());
    }
}
