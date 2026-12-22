//! The included and excluded directories: adding, removing, choosing a volume or a folder with the system chooser.

use std::path::PathBuf;

use zelazo::app::{DialogError, FileDialog, Task};

use crate::{Cedinia, DirsPopup, Msg, PathList, Source, volumes};

const PICK_TITLE: &str = "Choose a directory";

/// Strips trailing separators so that `/a/b` and `/a/b/` are one folder; the root stays `/`.
fn normalize_path(path: &str) -> String {
    let trimmed = path.trim_end_matches(['/', '\\']);
    if trimmed.is_empty() && !path.is_empty() {
        "/".to_owned()
    } else {
        trimmed.to_owned()
    }
}

pub(crate) fn without_newlines(text: &str) -> String {
    text.chars().filter(|c| !matches!(c, '\n' | '\r')).collect()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PathKind {
    Directory,
    File,
    Missing,
}

pub(crate) fn path_kind(path: &str) -> PathKind {
    let path = std::path::Path::new(path);
    if path.is_dir() {
        PathKind::Directory
    } else if path.exists() {
        PathKind::File
    } else {
        PathKind::Missing
    }
}

impl Cedinia {
    fn list_mut(&mut self, which: PathList) -> &mut Vec<String> {
        match which {
            PathList::Included => &mut self.prefs.included,
            PathList::Excluded => &mut self.prefs.excluded,
        }
    }

    pub fn contains_path(&self, which: PathList, path: &str) -> bool {
        self.paths(which).iter().any(|known| known == path)
    }

    pub(crate) fn add_path(&mut self, which: PathList, path: &str) {
        let path = normalize_path(path);
        if !path.is_empty() && !self.contains_path(which, &path) {
            self.list_mut(which).push(path);
        }
    }

    pub(crate) fn remove_path(&mut self, which: PathList, index: usize) {
        let list = self.list_mut(which);
        if index < list.len() {
            let removed = list.remove(index);
            if which == PathList::Included {
                self.prefs.referenced.retain(|path| *path != removed);
            }
        }
    }

    /// The included folder at `index` holds originals, or stops doing so.
    pub(crate) fn toggle_referenced(&mut self, index: usize) {
        let Some(path) = self.prefs.included.get(index).cloned() else {
            return;
        };
        if let Some(position) = self.prefs.referenced.iter().position(|known| *known == path) {
            self.prefs.referenced.remove(position);
        } else {
            self.prefs.referenced.push(path);
        }
    }

    pub fn is_referenced(&self, path: &str) -> bool {
        self.prefs.referenced.iter().any(|known| known == path)
    }

    pub(crate) fn add_typed_path(&mut self, which: PathList) {
        let path = self.path_input.trim().to_owned();
        if !path.is_empty() {
            self.add_path(which, &path);
            self.path_input.clear();
            self.path_edit = None;
        }
    }

    /// A button of the bar opens its panel, or closes it when it is the open one; the volumes are read when it opens.
    pub(crate) fn toggle_dirs_popup(&mut self, popup: DirsPopup) {
        if self.dirs_popup == Some(popup) {
            self.dirs_popup = None;
        } else {
            self.refresh_volumes();
            // a list of volumes without any volume does not open
            let empty = popup == DirsPopup::Volumes && self.volumes.is_empty();
            self.dirs_popup = (!empty).then_some(popup);
        }
    }

    /// A volume is in the list of `which` or not: one tap flips it, and it leaves the other list.
    pub(crate) fn toggle_volume(&mut self, which: PathList, index: usize) {
        let Some(path) = self.volumes.get(index).map(|volume| volume.path.clone()) else {
            return;
        };
        if let Some(position) = self.paths(which).iter().position(|known| *known == path) {
            self.remove_path(which, position);
            return;
        }
        let other = match which {
            PathList::Included => PathList::Excluded,
            PathList::Excluded => PathList::Included,
        };
        if let Some(position) = self.paths(other).iter().position(|known| *known == path) {
            self.remove_path(other, position);
        }
        self.add_path(which, &path);
    }

    pub(crate) fn refresh_volumes(&mut self) {
        self.volumes = match self.source {
            Source::Real => volumes::detect(),
            Source::Mock => crate::mock::volumes(),
        };
    }

    pub(crate) fn browse(&self, which: PathList, start: PathBuf) -> Task<Msg> {
        if self.source == Source::Mock {
            return Task::none();
        }
        let dialog = FileDialog::new(PICK_TITLE).directory(start).pick_directory();
        Task::pick_files(dialog, move |answer| Msg::Picked(which, answer))
    }

    pub(crate) fn picked(&mut self, which: PathList, answer: Result<Vec<PathBuf>, DialogError>) {
        match answer {
            Ok(paths) => {
                self.notice = None;
                for path in paths {
                    self.add_path(which, &path.to_string_lossy());
                }
            }
            Err(error) => self.notice = Some(error.to_string()),
        }
    }
}

#[cfg(test)]
mod path_tests {
    use super::normalize_path;

    #[test]
    fn trailing_separators_are_stripped_and_the_root_stays() {
        assert_eq!(normalize_path("/a/b/"), "/a/b");
        assert_eq!(normalize_path("/a/b"), "/a/b");
        assert_eq!(normalize_path("/"), "/");
        assert_eq!(normalize_path(""), "");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn newlines_are_stripped() {
        assert_eq!(without_newlines("/a\r\n/b\n"), "/a/b");
    }

    #[test]
    fn kinds_of_paths() {
        let dir = std::env::temp_dir();
        assert_eq!(path_kind(dir.to_str().unwrap()), PathKind::Directory);
        assert_eq!(path_kind("/definitely/not/here/xyz"), PathKind::Missing);
        assert_eq!(
            path_kind(concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.toml")),
            PathKind::File
        );
    }
}
