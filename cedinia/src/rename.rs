//! Renaming one result file from its sheet, and sharing it.

use std::path::Path;

use zelazo::app::Task;

use crate::{Cedinia, Msg, Source, data::Tool};

/// Whether the system has a share sheet for a file (Android only).
pub const SHARE_AVAILABLE: bool = cfg!(target_os = "android");

#[cfg(target_os = "android")]
pub fn share(path: &str) -> Result<(), String> {
    zelazo::android::share::file(Path::new(path), "*/*").map_err(|error| format!("Cannot share {path}: {error}"))
}

#[cfg(not(target_os = "android"))]
pub fn share(_path: &str) -> Result<(), String> {
    Err("Sharing is available on Android only".to_owned())
}

/// The path with its file name replaced, or why that is not possible.
pub fn renamed_path(path: &str, name: &str) -> Result<String, String> {
    let name = name.trim();
    if name.is_empty() || name.contains(['/', '\\']) {
        return Err("The name is empty or has a slash".to_owned());
    }
    let target = Path::new(path).with_file_name(name);
    if target.exists() {
        return Err(format!("{} exists already", target.display()));
    }
    Ok(target.to_string_lossy().into_owned())
}

impl Cedinia {
    /// The file name of a row, the start of the rename field.
    pub(crate) fn file_name_of(&self, tool: Tool, index: usize) -> String {
        self.scan_state(tool)
            .and_then(|state| state.rows.get(index))
            .and_then(|row| Path::new(&row.path).file_name())
            .map_or_else(String::new, |name| name.to_string_lossy().into_owned())
    }

    pub(crate) fn rename_row(&mut self, tool: Tool, index: usize) {
        let Some(old) = self
            .scan_state(tool)
            .and_then(|state| state.rows.get(index))
            .map(|row| row.path.clone())
        else {
            return;
        };
        let new = match renamed_path(&old, &self.rename_input) {
            Ok(new) => new,
            Err(error) => {
                self.notice = Some(error);
                return;
            }
        };
        if self.source == Source::Real
            && let Err(error) = std::fs::rename(&old, &new)
        {
            self.notice = Some(format!("Cannot rename {old}: {error}"));
            return;
        }
        let old_name = self.file_name_of(tool, index);
        let new_name = self.rename_input.trim().to_owned();
        if let Some(state) = self.scans.get_mut(&tool) {
            if let Some(row) = state.rows.get_mut(index) {
                row.path.clone_from(&new);
                if row.title == old_name {
                    row.title = new_name;
                }
            }
            if state.checked.remove(&old) {
                state.checked.insert(new);
            }
        }
        self.menu = None;
    }

    /// The copy that sharing needs takes as long as the file is large, so it runs off the UI thread.
    pub(crate) fn share_row(&mut self, tool: Tool, index: usize) -> Task<Msg> {
        let Some(path) = self
            .scan_state(tool)
            .and_then(|state| state.rows.get(index))
            .map(|row| row.path.clone())
        else {
            return Task::none();
        };
        self.menu = None;
        Task::run(move || Msg::ShareDone(share(&path)))
    }
}
