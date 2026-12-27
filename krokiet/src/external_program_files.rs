// Decides which files an external program gets: two, or with %* all from the highlighted rows

use std::path::Path;

use czkawka_core::common::{consts::VIDEO_FILES_EXTENSIONS, image_extensions::IMAGE_EXTENSIONS};
use slint::{ComponentHandle, Model, ModelRc};

use crate::{
    ActiveTab, ExternalProgram, ExternalProgramFiles, GuiState, MainWindow, Settings, SingleMainListModel,
    connect_row_selection::get_highlighted_rows,
    external_program_changes::OpenedFile,
    external_program_command::{has_program, min_number_of_files},
};

/// Program with the files it would open.
pub(crate) type MatchingProgram = (ExternalProgram, Vec<OpenedFile>);

struct HighlightedFiles {
    all: Vec<OpenedFile>,
    // One row is opened together with its reference file
    pair: Option<[OpenedFile; 2]>,
}

impl HighlightedFiles {
    fn read(app: &MainWindow) -> Self {
        let active_tab = app.global::<GuiState>().get_active_tab();
        let model = active_tab.get_tool_model(app);
        let rows = get_highlighted_rows(active_tab, &model);
        let file = |idx: usize| OpenedFile::from_row(&get_row(&model, idx), active_tab);
        Self {
            pair: find_rows_of_pair(&model, &rows).map(|pair| pair.map(file)),
            all: rows.into_iter().map(file).collect(),
        }
    }

    fn for_program(&self, program: &ExternalProgram) -> Option<&[OpenedFile]> {
        let files = match min_number_of_files(&program.command) {
            Some(min) => (self.all.len() >= min).then_some(self.all.as_slice()),
            None => self.pair.as_ref().map(<[OpenedFile; 2]>::as_slice),
        }?;
        files
            .iter()
            .all(|file| opens(program.files, &file.path()))
            .then_some(files)
    }
}

/// Programs that can open the highlighted files, in the order of the list.
pub(crate) fn get_matching_programs(app: &MainWindow) -> Vec<MatchingProgram> {
    let files = HighlightedFiles::read(app);
    app.global::<Settings>()
        .get_external_programs()
        .iter()
        .filter(|program| has_program(&program.command))
        .filter_map(|program| {
            let files = files.for_program(&program)?.to_vec();
            Some((program, files))
        })
        .collect()
}

// Runs on every click, so it must not depend on the size of the list
pub(crate) fn can_open_rows(app: &MainWindow, active_tab: ActiveTab, highlighted_rows: usize) -> bool {
    let is_pair = match highlighted_rows {
        1 => has_reference_files(&active_tab.get_tool_model(app)),
        2 => true,
        _ => false,
    };
    let takes_all =
        |program: ExternalProgram| min_number_of_files(&program.command).is_some_and(|min| highlighted_rows >= min);
    active_tab.get_is_header_mode()
        && (is_pair || app.global::<Settings>().get_external_programs().iter().any(takes_all))
}

// Either every group has a reference file or none has it, so the first header is enough
fn has_reference_files(model: &ModelRc<SingleMainListModel>) -> bool {
    model.row_data(0).is_some_and(|row| row.filled_header_row)
}

fn find_rows_of_pair(model: &ModelRc<SingleMainListModel>, highlighted_rows: &[usize]) -> Option<[usize; 2]> {
    match *highlighted_rows {
        [first, second] => Some([first, second]),
        [row] => find_reference_row(model, row).map(|reference| [reference, row]),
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        common::create_model_from_model_vec, external_program_changes::tests::opened, test_common::get_model_vec,
    };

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
    fn two_highlighted_rows_are_a_pair_even_with_reference() {
        for with_reference in [false, true] {
            let model = grouped_model(with_reference);
            assert_eq!(find_rows_of_pair(&model, &[1, 2]), Some([1, 2]));
            assert_eq!(find_rows_of_pair(&model, &[2, 4]), Some([2, 4]));
        }
    }

    #[test]
    fn one_highlighted_row_is_a_pair_with_reference_of_its_group() {
        let model = grouped_model(true);
        assert!(has_reference_files(&model));
        assert_eq!(find_rows_of_pair(&model, &[2]), Some([0, 2]));
        assert_eq!(find_rows_of_pair(&model, &[5]), Some([3, 5]));
    }

    #[test]
    fn other_numbers_of_rows_are_not_a_pair() {
        let model = grouped_model(false);
        assert!(!has_reference_files(&model));
        assert_eq!(find_rows_of_pair(&model, &[1]), None);
        assert_eq!(find_rows_of_pair(&model, &[]), None);
        assert_eq!(find_rows_of_pair(&grouped_model(true), &[1, 2, 4]), None);
    }

    #[test]
    fn command_decides_which_files_the_program_gets() {
        let [reference, a, b, c] = ["ref.png", "a.png", "b.png", "c.mp4"].map(|name| opened(name, 1));
        let one = HighlightedFiles {
            all: vec![a.clone()],
            pair: Some([reference.clone(), a.clone()]),
        };
        let three = HighlightedFiles {
            all: vec![a.clone(), b.clone(), c.clone()],
            pair: None,
        };
        let get = |files: &HighlightedFiles, command: &str, kind: ExternalProgramFiles| {
            let program = ExternalProgram {
                command: command.into(),
                files: kind,
                ..Default::default()
            };
            files.for_program(&program).map(<[OpenedFile]>::to_vec)
        };
        let any = ExternalProgramFiles::Any;
        assert_eq!(get(&one, "tool", any), Some(vec![reference, a.clone()]));
        assert_eq!(
            get(&one, "tool %*", any),
            Some(vec![a.clone()]),
            "without the reference"
        );
        assert_eq!(get(&one, "tool %1 %2 %*", any), None, "%2 needs a second file");
        assert_eq!(get(&three, "tool %1 %2", any), None);
        assert_eq!(get(&three, "tool %*", any), Some(vec![a, b, c]));
        assert_eq!(
            get(&three, "tool %*", ExternalProgramFiles::Images),
            None,
            "one is a video"
        );
    }
}
