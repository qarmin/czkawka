//! Starting and finishing a scan of `czkawka_core`: the worker thread is a zelazo stream task that reports the stage and
//! ends with the finished rows.

use std::{
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
    time::{Duration, Instant},
};

use zelazo::app::Task;

use crate::{
    Krokiet, Msg, PathEntry,
    backend::{self, ScanOutput, ScanRequest},
    data::Tool,
    scan,
};

/// The progress panel is redrawn at most this often: `czkawka_core` reports far more often than anyone reads.
const PROGRESS_INTERVAL: Duration = Duration::from_millis(50);

fn paths(entries: &[PathEntry], keep: impl Fn(&PathEntry) -> bool) -> Vec<PathBuf> {
    entries
        .iter()
        .filter(|entry| keep(entry))
        .map(|entry| PathBuf::from(&entry.path))
        .collect()
}

impl Krokiet {
    pub fn scan_request(&self) -> ScanRequest {
        ScanRequest {
            tool: self.tool,
            included: paths(&self.included, |_| true),
            referenced: paths(&self.included, |entry| entry.reference),
            excluded: paths(&self.excluded, |_| true),
            settings: self.settings.clone(),
        }
    }

    pub(crate) fn start_scan(&mut self) -> Task<Msg> {
        self.scan_counter += 1;
        let id = self.scan_counter;
        let progress = scan::Progress::real(self.tool, id);
        let stop = std::sync::Arc::clone(&progress.stop);
        let tool = self.tool;
        self.scans.insert(tool, progress);
        let request = self.scan_request();

        Task::stream(move |sender| {
            let started = Instant::now();
            let last = AtomicU64::new(0);
            let output = backend::scan(&request, &stop, &|stage| {
                let now = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
                let previous = last.load(Ordering::Relaxed);
                let interval = u64::try_from(PROGRESS_INTERVAL.as_millis()).unwrap_or(0);
                if now.saturating_sub(previous) >= interval {
                    last.store(now, Ordering::Relaxed);
                    sender.send(Msg::ScanProgress(tool, id, stage));
                }
            });
            Msg::ScanFinished(tool, crate::reaper::Handoff::new(output))
        })
    }

    pub(crate) fn finish_real_scan(&mut self, tool: Tool, output: ScanOutput) -> Task<Msg> {
        let Some(progress) = self.scans.remove(&tool) else {
            return Task::none();
        };
        let completed = !output.stopped && progress.stage.count > 0;
        let mut announce = Vec::new();
        let announce_end = !output.stopped && !output.failed;
        if announce_end
            && self.settings.is_on(crate::options::Switch::General(
                crate::options::General::ShowNotification,
            ))
        {
            announce.push(Task::notify(tool.name(), output.summary.clone()));
        }
        if announce_end
            && self
                .settings
                .is_on(crate::options::Switch::General(crate::options::General::PlaySound))
        {
            announce.push(Task::play_sound(zelazo::app::Sound::Complete));
        }
        if tool == self.tool {
            self.summary = output.summary;
            self.messages = output.messages;
            self.nav = krokiet_zelazo_widgets::navigation::Navigation::default();
        } else {
            if completed {
                self.unseen.insert(tool);
            }
            self.parked.insert(tool, (output.summary, output.messages));
        }
        if let Some(saver) = output.saver {
            self.savers.insert(tool, saver);
        }
        if let Some(tree) = output.tree {
            let tree = Arc::try_unwrap(tree.0).unwrap_or_else(|shared| (*shared).clone());
            if let Some(old) = self.disk.tree.replace(tree) {
                crate::reaper::discard(old);
            }
            self.disk.zoom.clear();
            self.disk.selected = None;
        } else if let Some(table) = output.table {
            announce.push(self.set_file_search_table(&table));
        } else {
            self.put_rows(tool, output.rows);
        }
        Task::batch(announce)
    }
}
