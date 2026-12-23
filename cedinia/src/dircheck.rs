//! The check of the chosen folders (the "Analyze" popup of the directories screen): how many files the included,
//! excluded and referenced folders hold and how many a scan would process.

use std::{
    collections::HashSet,
    fs,
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

use zelazo::app::Task;

use crate::{Cedinia, Msg, Source};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Tally {
    pub count: u64,
    pub bytes: u64,
}

impl Tally {
    fn add(&mut self, bytes: u64) {
        self.count = self.count.saturating_add(1);
        self.bytes = self.bytes.saturating_add(bytes);
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Stats {
    pub included: Tally,
    pub excluded: Tally,
    pub referenced: Tally,
    pub would_scan: Tally,
    pub processable: Tally,
}

pub(crate) const MOCK_STATS: Stats = Stats {
    included: Tally {
        count: 1_240,
        bytes: 3_400_000_000,
    },
    excluded: Tally {
        count: 85,
        bytes: 120_000_000,
    },
    referenced: Tally {
        count: 310,
        bytes: 900_000_000,
    },
    would_scan: Tally {
        count: 1_100,
        bytes: 3_000_000_000,
    },
    processable: Tally {
        count: 790,
        bytes: 2_100_000_000,
    },
};

const PROGRESS_INTERVAL: Duration = Duration::from_millis(300);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DirCheck {
    #[default]
    Idle,
    /// The number of files seen so far.
    Running(u64),
    Done(Stats),
}

/// Calls `visit` with the size of every file below `root`; false once `stop` ended the walk.
fn walk(root: &Path, stop: &AtomicBool, visit: &mut impl FnMut(&Path, u64)) -> bool {
    let Ok(entries) = fs::read_dir(root) else {
        return true;
    };
    for entry in entries.flatten() {
        if stop.load(Ordering::Relaxed) {
            return false;
        }
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        let path = entry.path();
        if kind.is_dir() {
            if !walk(&path, stop, visit) {
                return false;
            }
        } else if kind.is_file()
            && let Ok(meta) = entry.metadata()
        {
            visit(&path, meta.len());
        }
    }
    true
}

fn canonical(path: &Path) -> PathBuf {
    fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}

/// The canonical folders that are not inside another one of the list.
fn outermost(paths: &[String]) -> Vec<PathBuf> {
    let all: Vec<PathBuf> = paths.iter().map(|path| canonical(Path::new(path))).collect();
    all.iter()
        .enumerate()
        .filter(|(index, path)| {
            !all.iter()
                .enumerate()
                .any(|(other, parent)| *index != other && path.starts_with(parent) && *path != parent)
        })
        .map(|(_, path)| path.clone())
        .collect()
}

fn inside(path: &Path, folders: &[PathBuf]) -> bool {
    folders.iter().any(|folder| path.starts_with(folder))
}

pub(crate) fn compute(
    included: &[String],
    excluded: &[String],
    referenced: &[String],
    stop: &AtomicBool,
    on_progress: &mut impl FnMut(u64),
) -> Option<Stats> {
    let mut seen_files = 0u64;
    let mut last_report = Instant::now();
    let mut stats = Stats::default();
    let included = outermost(included);
    let excluded = outermost(excluded);
    let referenced = outermost(referenced);
    let mut seen = HashSet::new();
    for folder in &included {
        let finished = walk(folder, stop, &mut |path, bytes| {
            seen_files += 1;
            if last_report.elapsed() >= PROGRESS_INTERVAL {
                on_progress(seen_files);
                last_report = Instant::now();
            }
            if !seen.insert(canonical(path)) {
                return;
            }
            stats.included.add(bytes);
            if inside(path, &excluded) {
                return;
            }
            stats.would_scan.add(bytes);
            if !inside(path, &referenced) {
                stats.processable.add(bytes);
            }
        });
        if !finished {
            return None;
        }
    }
    for (folders, tally) in [(&excluded, &mut stats.excluded), (&referenced, &mut stats.referenced)] {
        for folder in folders {
            if !walk(folder, stop, &mut |_, bytes| tally.add(bytes)) {
                return None;
            }
        }
    }
    Some(stats)
}

impl Cedinia {
    pub(crate) fn start_dir_check(&mut self) -> Task<Msg> {
        self.dir_check = Some(DirCheck::Running(0));
        if self.source == Source::Mock {
            return Task::run(|| Msg::DirCheckDone(Some(MOCK_STATS)));
        }
        self.dir_check_stop = Arc::new(AtomicBool::new(false));
        let stop = self.dir_check_stop.clone();
        let included = self.prefs.included.clone();
        let excluded = self.prefs.excluded.clone();
        let referenced = self.prefs.referenced.clone();
        Task::stream(move |sender| {
            let stats = compute(&included, &excluded, &referenced, &stop, &mut |count| {
                sender.send(Msg::DirCheckProgress(count));
            });
            Msg::DirCheckDone(stats)
        })
    }

    pub(crate) fn stop_dir_check(&self) {
        self.dir_check_stop.store(true, Ordering::Relaxed);
    }

    pub(crate) fn progress_dir_check(&mut self, count: u64) {
        if matches!(self.dir_check, Some(DirCheck::Running(_))) {
            self.dir_check = Some(DirCheck::Running(count));
        }
    }

    pub(crate) fn close_dir_check(&mut self) {
        self.dir_check_stop.store(true, Ordering::Relaxed);
        self.dir_check = None;
    }

    /// A result that arrives after the popup was closed is dropped.
    pub(crate) fn finish_dir_check(&mut self, stats: Option<Stats>) {
        if matches!(self.dir_check, Some(DirCheck::Running(_))) {
            self.dir_check = Some(stats.map_or(DirCheck::Idle, DirCheck::Done));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(path: &Path) -> String {
        path.to_string_lossy().into_owned()
    }

    #[test]
    fn files_are_split_into_included_excluded_referenced_and_processable() {
        let root = std::env::temp_dir().join(format!("cedinia_dircheck_{}", std::process::id()));
        for folder in ["all/skip", "all/ref", "other"] {
            fs::create_dir_all(root.join(folder)).unwrap();
        }
        fs::write(root.join("all/a"), [0u8; 10]).unwrap();
        fs::write(root.join("all/skip/b"), [0u8; 20]).unwrap();
        fs::write(root.join("all/ref/c"), [0u8; 30]).unwrap();
        let included = [text(&root.join("all")), text(&root.join("all/ref"))];
        let excluded = [text(&root.join("all/skip"))];
        let referenced = [text(&root.join("all/ref"))];
        let stats = compute(&included, &excluded, &referenced, &AtomicBool::new(false), &mut |_| {}).unwrap();
        assert_eq!(stats.included, Tally { count: 3, bytes: 60 });
        assert_eq!(stats.excluded, Tally { count: 1, bytes: 20 });
        assert_eq!(stats.referenced, Tally { count: 1, bytes: 30 });
        assert_eq!(stats.would_scan, Tally { count: 2, bytes: 40 });
        assert_eq!(stats.processable, Tally { count: 1, bytes: 10 });
        assert!(compute(&included, &excluded, &referenced, &AtomicBool::new(true), &mut |_| {}).is_none());
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn progress_and_stop_keep_the_popup_open() {
        let mut app = Cedinia::mock();
        drop(app.start_dir_check());
        app.progress_dir_check(42);
        assert_eq!(app.dir_check, Some(DirCheck::Running(42)));
        app.finish_dir_check(None);
        assert_eq!(app.dir_check, Some(DirCheck::Idle));
        app.progress_dir_check(7);
        assert_eq!(app.dir_check, Some(DirCheck::Idle));
    }
}
