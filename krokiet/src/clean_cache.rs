//! The Clean Outdated Cache dialog of the real mode: the question, then the progress of `clean_all_cache_files` with
//! Stop, then what it did and the files it could not clean, as Krokiet's popup.

use std::{
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

use czkawka_core::common::cache::{CacheProgressCleaning, clean_all_cache_files};
use zelazo::{
    app::{Element, Task},
    ir::{
        Dimension, FlexDirection, LayoutStyle, Size,
        tokens::{color, typography},
    },
};

use crate::{
    DataSource, Krokiet, Msg, Popup,
    confirm::frame_plain_locked,
    scan,
    widgets::{
        controls::{dialog_button, text},
        i18n::tr,
        tokens,
    },
};

const TICK: Duration = Duration::from_millis(100);
const SIZE: (f32, f32) = (500.0, 300.0);
const QUESTION: &str = "Are you sure you want to clean outdated cache entries? This will remove cache entries for files that no longer exist or have been modified.";

/// What a running cleaning shares with the view: its stop flag and the last progress it reported.
#[derive(Clone, Debug, Default)]
pub struct Shared {
    stop: Arc<AtomicBool>,
    progress: Arc<Mutex<Option<CacheProgressCleaning>>>,
}

/// What a finished cleaning says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Report {
    pub lines: Vec<String>,
    pub errors: Vec<String>,
    pub failed_files: usize,
    pub stopped: bool,
}

#[derive(Clone, Debug, Default)]
pub enum CacheClean {
    #[default]
    Asking,
    Running(Shared),
    Finished(Report),
}

impl PartialEq for CacheClean {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Asking, Self::Asking) => true,
            (Self::Finished(a), Self::Finished(b)) => a == b,
            (Self::Running(a), Self::Running(b)) => Arc::ptr_eq(&a.stop, &b.stop),
            _ => false,
        }
    }
}

fn clean(shared: &Shared) -> Report {
    crate::backend::init_paths(None);
    let started = Instant::now();
    let (sender, receiver) = crossbeam_channel::unbounded();
    let result = std::thread::scope(|scope| {
        scope.spawn(|| {
            while let Ok(progress) = receiver.recv() {
                if let Ok(mut slot) = shared.progress.lock() {
                    *slot = Some(progress);
                }
            }
        });
        let result = clean_all_cache_files(&shared.stop, Some(&sender));
        drop(sender);
        result
    });
    let stopped = shared.stop.load(Ordering::Relaxed);
    match result {
        Ok(stats) => Report {
            lines: crate::cache_info::summary_lines(&stats, &format!("{:?}", started.elapsed())),
            failed_files: stats.files_with_errors,
            errors: stats.errors,
            stopped,
        },
        Err(error) => Report {
            lines: Vec::new(),
            failed_files: 0,
            errors: vec![error],
            stopped,
        },
    }
}

impl Krokiet {
    /// OK of the dialog: starts the cleaning, or closes the dialog once it has finished.
    pub(crate) fn clean_cache_confirm(&mut self) -> Task<Msg> {
        if self.source != DataSource::Real {
            self.popup = Some(Popup::Settings);
            self.messages
                .push("Cleaned the outdated cache: 0 entries removed (mock)".to_owned());
            return Task::none();
        }
        match &self.cache_clean {
            CacheClean::Asking => {
                let shared = Shared::default();
                self.cache_clean = CacheClean::Running(shared.clone());
                Task::batch([
                    Task::run(move || Msg::CacheCleaned(clean(&shared))),
                    Task::after(TICK, Msg::CacheCleanTick),
                ])
            }
            CacheClean::Running(_) => Task::none(),
            CacheClean::Finished(_) => {
                self.close_clean_cache();
                Task::none()
            }
        }
    }

    pub(crate) fn close_clean_cache(&mut self) {
        self.cache_clean = CacheClean::Asking;
        self.popup = Some(Popup::Settings);
    }

    pub(crate) fn clean_cache_tick(&self) -> Task<Msg> {
        match self.cache_clean {
            CacheClean::Running(_) => Task::after(TICK, Msg::CacheCleanTick),
            _ => Task::none(),
        }
    }

    pub(crate) fn clean_cache_stop(&self) {
        if let CacheClean::Running(shared) = &self.cache_clean {
            shared.stop.store(true, Ordering::Relaxed);
        }
    }

    pub(crate) fn clean_cache_done(&mut self, report: Report) {
        self.refresh_cache_info();
        self.cache_clean = CacheClean::Finished(report);
    }

    pub fn clean_cache_dialog(&self) -> Element<Msg> {
        let (lines, ok) = match &self.cache_clean {
            CacheClean::Asking => (
                vec![centered("clean-cache-question", &tr(QUESTION), typography::BODY)],
                Some(dialog_button("dialog-ok", None, "Clean", true, Msg::Confirm)),
            ),
            CacheClean::Running(shared) => (
                running_lines(shared),
                Some(dialog_button("dialog-stop", None, "Stop", true, Msg::CacheCleanStop)),
            ),
            CacheClean::Finished(report) => (finished_lines(report), None),
        };
        let locked = matches!(self.cache_clean, CacheClean::Running(_));
        frame_plain_locked("Clean Outdated Cache", (SIZE.0, Some(SIZE.1)), lines, ok, !locked)
    }
}

fn centered(key: &str, content: &str, typography: &'static str) -> Element<Msg> {
    text(key, content, typography, color::ON_SURFACE)
        .style(
            zelazo::ir::Style {
                typography: Some(zelazo::ir::Token::new(typography)),
                foreground: Some(zelazo::ir::Token::new(color::ON_SURFACE)),
                ..zelazo::ir::Style::default()
            }
            .text_align(zelazo::ir::TextAlign::Center),
        )
        .layout(LayoutStyle {
            size: Size {
                width: Dimension::Percent(100.0),
                height: Dimension::Auto,
            },
            shrink: 0.0,
            ..LayoutStyle::default()
        })
}

fn percent(done: usize, all: usize) -> u32 {
    (done * 100)
        .checked_div(all)
        .map_or(0, |percent| percent.min(100) as u32)
}

fn bar_block(key: &str, title: &str, done: usize, all: usize, counts: bool) -> Element<Msg> {
    let mut block = Element::container(key.to_owned())
        .layout(LayoutStyle {
            direction: FlexDirection::Column,
            gap: 5.0,
            size: Size {
                width: Dimension::Percent(100.0),
                height: Dimension::Auto,
            },
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .child(text(format!("{key}-title"), title, typography::BODY, color::ON_SURFACE))
        .child(scan::bar(&format!("{key}-bar"), percent(done, all)));
    if counts {
        block = block.child(centered(
            &format!("{key}-counts"),
            &format!("{done}/{all}"),
            tokens::SMALL,
        ));
    }
    block
}

fn running_lines(shared: &Shared) -> Vec<Element<Msg>> {
    let progress = shared
        .progress
        .lock()
        .ok()
        .and_then(|slot| slot.clone())
        .unwrap_or_default();
    let mut lines = vec![centered(
        "clean-cache-progress",
        &format!(
            "{} {}/{}",
            tr("Processing cache file:"),
            progress.current_cache_file,
            progress.total_cache_files
        ),
        typography::BODY,
    )];
    if !progress.current_file_name.is_empty() {
        lines.push(centered(
            "clean-cache-file",
            &format!("{} {}", tr("Current file:"), progress.current_file_name),
            tokens::SMALL,
        ));
    }
    lines.push(bar_block(
        "clean-cache-entries",
        &tr("Current file progress:"),
        progress.checked_entries,
        progress.all_entries,
        true,
    ));
    lines.push(bar_block(
        "clean-cache-files",
        &tr("Overall progress:"),
        progress.current_cache_file,
        progress.total_cache_files,
        false,
    ));
    lines
}

fn finished_lines(report: &Report) -> Vec<Element<Msg>> {
    let headline = if report.stopped {
        "Cache cleaning was stopped by user"
    } else {
        "Cache cleaning completed successfully!"
    };
    let mut lines = vec![centered("clean-cache-headline", &tr(headline), typography::BODY)];
    for (index, line) in report.lines.iter().enumerate() {
        lines.push(centered(&format!("clean-cache-line-{index}"), line, typography::BODY));
    }
    if report.failed_files > 0 {
        lines.push(centered(
            "clean-cache-failed",
            &format!("{} {}", tr("Files with errors:"), report.failed_files),
            typography::BODY,
        ));
    }
    if !report.errors.is_empty() {
        lines.push(centered(
            "clean-cache-errors-title",
            &tr("Error details:"),
            typography::BODY,
        ));
        for (index, error) in report.errors.iter().enumerate() {
            lines.push(centered(&format!("clean-cache-error-{index}"), error, tokens::SMALL));
        }
    }
    lines
}
