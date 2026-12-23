//! The file access test of the info tab: how many files and folders the app can reach on the storage volumes.

use std::{
    fs,
    path::Path,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Instant,
};

use zelazo::app::Task;

use crate::{Cedinia, Msg, Source, volumes};

pub(crate) const MOCK_REPORT: Report = Report {
    volumes: 2,
    files: 12_345,
    folders: 678,
    millis: 420,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Report {
    pub volumes: usize,
    pub files: u64,
    pub folders: u64,
    pub millis: u128,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AccessTest {
    #[default]
    Idle,
    Running,
    Stopped,
    Done(Report),
}

const MILLIS_PER_SECOND: u128 = 1000;
const MILLIS_PER_MINUTE: u128 = 60 * MILLIS_PER_SECOND;

/// "420 ms", "5 s 3 ms", "1 min 5 s 3 ms": zero parts after the first are left out.
pub(crate) fn duration_text(millis: u128) -> String {
    let (minutes, seconds, rest) = (
        millis / MILLIS_PER_MINUTE,
        millis % MILLIS_PER_MINUTE / MILLIS_PER_SECOND,
        millis % MILLIS_PER_SECOND,
    );
    let mut parts = Vec::new();
    if minutes > 0 {
        parts.push(format!("{minutes} min"));
    }
    if minutes > 0 || seconds > 0 {
        parts.push(format!("{seconds} s"));
    }
    if rest > 0 || parts.is_empty() {
        parts.push(format!("{rest} ms"));
    }
    parts.join(" ")
}

/// Files and folders below `root`; the walk ends early (and `stopped` is set) once `stop` is raised.
fn count(root: &Path, stop: &AtomicBool, stopped: &mut bool) -> (u64, u64) {
    let (mut files, mut folders) = (0u64, 0u64);
    let Ok(entries) = fs::read_dir(root) else {
        return (0, 0);
    };
    for entry in entries.flatten() {
        if stop.load(Ordering::Relaxed) {
            *stopped = true;
            break;
        }
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        if kind.is_dir() {
            folders = folders.saturating_add(1);
            let (inner_files, inner_folders) = count(&entry.path(), stop, stopped);
            files = files.saturating_add(inner_files);
            folders = folders.saturating_add(inner_folders);
        } else {
            files = files.saturating_add(1);
        }
        if *stopped {
            break;
        }
    }
    (files, folders)
}

fn run(stop: &AtomicBool) -> Report {
    let start = Instant::now();
    let volumes = volumes::detect();
    let (mut files, mut folders, mut stopped) = (0u64, 0u64, false);
    for volume in &volumes {
        let root = fs::canonicalize(&volume.path).unwrap_or_else(|_| volume.path.clone().into());
        let (volume_files, volume_folders) = count(&root, stop, &mut stopped);
        files = files.saturating_add(volume_files);
        folders = folders.saturating_add(volume_folders);
        if stopped {
            break;
        }
    }
    Report {
        volumes: volumes.len(),
        files,
        folders,
        millis: start.elapsed().as_millis(),
    }
}

impl Cedinia {
    pub(crate) fn start_access_test(&mut self) -> Task<Msg> {
        self.access_test = AccessTest::Running;
        if self.source == Source::Mock {
            return Task::run(|| Msg::AccessTestDone(MOCK_REPORT));
        }
        self.access_stop = Arc::new(AtomicBool::new(false));
        let stop = self.access_stop.clone();
        Task::run(move || Msg::AccessTestDone(run(&stop)))
    }

    pub(crate) fn stop_access_test(&mut self) {
        self.access_stop.store(true, Ordering::Relaxed);
        self.access_test = AccessTest::Stopped;
    }

    /// The report of a stopped test is partial but still shown.
    pub(crate) fn finish_access_test(&mut self, report: Report) {
        if matches!(self.access_test, AccessTest::Running | AccessTest::Stopped) {
            self.access_test = AccessTest::Done(report);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn durations_are_read_from_text() {
        assert_eq!(duration_text(0), "0 ms");
        assert_eq!(duration_text(420), "420 ms");
        assert_eq!(duration_text(5_000), "5 s");
        assert_eq!(duration_text(5_003), "5 s 3 ms");
        assert_eq!(duration_text(65_000), "1 min 5 s");
        assert_eq!(duration_text(65_003), "1 min 5 s 3 ms");
    }

    #[test]
    fn counting_sees_nested_files_and_folders_and_obeys_the_stop_flag() {
        let root = std::env::temp_dir().join(format!("cedinia_access_{}", std::process::id()));
        fs::create_dir_all(root.join("a/b")).unwrap();
        fs::write(root.join("one"), b"1").unwrap();
        fs::write(root.join("a/b/two"), b"2").unwrap();
        let mut stopped = false;
        assert_eq!(count(&root, &AtomicBool::new(false), &mut stopped), (2, 2));
        assert!(!stopped);
        assert_eq!(count(&root, &AtomicBool::new(true), &mut stopped).0, 0);
        assert!(stopped);
        fs::remove_dir_all(&root).unwrap();
    }
}
