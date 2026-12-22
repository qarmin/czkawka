//! `file_fixer stress`: damaged copies of one file in many ways, and a before and after table of repairing them.

use std::{
    fmt::Write as _,
    path::{Path, PathBuf},
    process::ExitCode,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    },
    time::{Duration, Instant},
};

use file_fixer::{
    engine::{Budget, RepairOptions, repair_file},
    report::{Outcome, RepairReport},
    stress::{
        self, Manifest, ManifestEntry,
        health::{Health, health, matching_frames, original_frames},
    },
};
use rayon::prelude::*;

use crate::cli::{StressAction, StressArgs, StressCheckArgs, StressMakeArgs};

/// How long one copy may take when the repair has no budget of its own.
const NO_BUDGET_PATIENCE_SECONDS: u64 = 600;
const HEARTBEAT_STEP: Duration = Duration::from_millis(250);
const HEARTBEAT_EVERY: Duration = Duration::from_secs(10);
const REPORT_NAME: &str = "report.md";
const FIXED_DIR: &str = "fixed";
/// A repair that keeps at least this share of the original's pictures is not called lossy.
const KEPT_ENOUGH: f64 = 0.99;

pub fn run(args: &StressArgs) -> ExitCode {
    match &args.action {
        StressAction::Make(make) => make_variants(make),
        StressAction::Check(check) => check_variants(check),
    }
}

fn make_variants(args: &StressMakeArgs) -> ExitCode {
    if args.list {
        for variant in stress::variants(args.seed) {
            println!("{:<12} {}", variant.name, variant.spec.kind.label());
        }
        return ExitCode::SUCCESS;
    }
    if !args.input.is_file() {
        eprintln!("{} is not a file", args.input.display());
        return ExitCode::from(2);
    }
    match stress::write_variants(&args.input, &args.output_dir, args.seed) {
        Ok(mut manifest) => {
            if !args.only.is_empty() {
                keep_only(&mut manifest, &args.only, &args.output_dir);
            }
            println!(
                "wrote {} damaged copies of {} into {}",
                manifest.variants.len(),
                args.input.display(),
                args.output_dir.display()
            );
            println!("next: file_fixer stress check {}", args.output_dir.display());
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("cannot write the damaged copies: {error}");
            ExitCode::from(2)
        }
    }
}

/// `--only` drops the other copies again, so the directory holds just what was asked for.
fn keep_only(manifest: &mut Manifest, names: &[String], directory: &Path) {
    manifest.variants.retain(|entry| {
        let keep = names.iter().any(|name| name.eq_ignore_ascii_case(&entry.name));
        if !keep && let Err(error) = std::fs::remove_file(&entry.file) {
            eprintln!("cannot remove {}: {error}", entry.file.display());
        }
        keep
    });
    match serde_json::to_vec_pretty(manifest) {
        Ok(json) => {
            if let Err(error) = std::fs::write(directory.join(stress::MANIFEST_NAME), json) {
                eprintln!("cannot update the manifest: {error}");
            }
        }
        Err(error) => eprintln!("cannot update the manifest: {error}"),
    }
}

/// What is being repaired right now and how many copies are done, for the line the check prints while it waits.
#[derive(Default)]
struct Tracker {
    running: Mutex<Vec<(String, Instant)>>,
    done: AtomicUsize,
    stopped: AtomicBool,
}

impl Tracker {
    fn started(&self, name: &str) {
        if let Ok(mut running) = self.running.lock() {
            running.push((name.to_owned(), Instant::now()));
        }
    }

    /// How many copies are done now, this one included.
    fn finished(&self, name: &str) -> usize {
        if let Ok(mut running) = self.running.lock() {
            running.retain(|(running_name, _)| running_name != name);
        }
        self.done.fetch_add(1, Ordering::Relaxed) + 1
    }

    fn stop(&self) {
        self.stopped.store(true, Ordering::Relaxed);
    }

    fn line(&self, total: usize) -> String {
        let running = self.running.lock().map_or_else(
            |_| String::new(),
            |running| {
                running
                    .iter()
                    .map(|(name, since)| format!("{name} {}s", since.elapsed().as_secs()))
                    .collect::<Vec<_>>()
                    .join(", ")
            },
        );
        format!(
            "... {}/{total} done, working on: {running}",
            self.done.load(Ordering::Relaxed)
        )
    }
}

/// A line every few seconds, so a copy that takes long is told apart from a check that hangs.
fn start_heartbeat(tracker: &Arc<Tracker>, total: usize) -> std::thread::JoinHandle<()> {
    let tracker = Arc::clone(tracker);
    std::thread::spawn(move || {
        let mut waited = Duration::ZERO;
        while !tracker.stopped.load(Ordering::Relaxed) {
            std::thread::sleep(HEARTBEAT_STEP);
            waited += HEARTBEAT_STEP;
            if waited >= HEARTBEAT_EVERY && !tracker.stopped.load(Ordering::Relaxed) {
                eprintln!("{}", tracker.line(total));
                waited = Duration::ZERO;
            }
        }
    })
}

/// What happened to one damaged copy.
struct Row {
    name: String,
    before: Health,
    before_kept: Option<f64>,
    report: RepairReport,
    timed_out: bool,
    after: Option<Health>,
    after_kept: Option<f64>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Verdict {
    /// Better than before and, where the original is known, most of its content is back.
    Improved,
    /// The file was fine before and stayed so.
    Untouched,
    /// The repair changed nothing that can be measured.
    Same,
    /// The output is worse than the damaged input.
    Worse,
    /// Nothing was written and the file is still damaged.
    NotFixed,
    /// The repair says it fixed the file, but a decoder or the original disagrees.
    Lies,
    /// The repair did not finish in time although it has a time budget.
    Hangs,
}

impl Verdict {
    const fn as_str(self) -> &'static str {
        match self {
            Self::Improved => "IMPROVED",
            Self::Untouched => "untouched",
            Self::Same => "same",
            Self::Worse => "WORSE",
            Self::NotFixed => "NOT FIXED",
            Self::Lies => "LIES",
            Self::Hangs => "HANGS",
        }
    }
}

fn check_variants(args: &StressCheckArgs) -> ExitCode {
    crate::configure_thread_pool(args.jobs);
    let manifest = stress::read_manifest(&args.dir);
    let original = args
        .original
        .clone()
        .or_else(|| manifest.as_ref().map(|manifest| manifest.original.clone()));
    let entries = entries_of(&args.dir, manifest.as_ref(), &args.only);
    if entries.is_empty() {
        eprintln!(
            "no damaged copies found in {} (run `stress make` first)",
            args.dir.display()
        );
        return ExitCode::from(2);
    }
    let output_dir = args.output_dir.clone().unwrap_or_else(|| args.dir.join(FIXED_DIR));
    if let Err(error) = std::fs::create_dir_all(&output_dir) {
        eprintln!("cannot create {}: {error}", output_dir.display());
        return ExitCode::from(2);
    }
    if original.is_some() {
        eprintln!("decoding the original to compare pictures with...");
    }
    let reference_hashes = original.as_deref().and_then(original_frames).map(Arc::new);
    match (&original, &reference_hashes) {
        (Some(path), Some(hashes)) => eprintln!("original: {} ({} pictures)", path.display(), hashes.len()),
        (Some(path), None) => eprintln!("original: {} (not a video, so no picture comparison)", path.display()),
        _ => eprintln!("no original known, pictures are not compared"),
    }
    let options = RepairOptions {
        mode: args.mode.into(),
        budget: Budget {
            deadline: (args.budget > 0).then(|| std::time::Duration::from_secs(args.budget)),
            ..Budget::default()
        },
        references: args.reference.clone(),
        output_dir: Some(output_dir),
        force: true,
        ..RepairOptions::default()
    };

    let patience = Duration::from_secs(if args.budget > 0 {
        args.budget * 2 + 30
    } else {
        NO_BUDGET_PATIENCE_SECONDS
    });
    let total = entries.len();
    eprintln!(
        "checking {total} damaged copies ({} at a time, up to {}s each); results come in the order they finish",
        rayon::current_num_threads(),
        patience.as_secs()
    );
    let tracker = Arc::new(Tracker::default());
    let heartbeat = start_heartbeat(&tracker, total);
    let rows: Vec<Row> = entries
        .par_iter()
        .map(|entry| {
            tracker.started(&entry.name);
            let began = Instant::now();
            let row = check_one(entry, &options, reference_hashes.as_ref(), patience);
            let done = tracker.finished(&entry.name);
            eprintln!(
                "[{done}/{total}] {:<12} {:<10} {:.1}s",
                row.name,
                verdict_of(&row).as_str(),
                began.elapsed().as_secs_f64()
            );
            row
        })
        .collect();
    tracker.stop();
    drop(heartbeat.join());

    let table = render(&rows, false);
    println!("{table}");
    let markdown = render(&rows, true);
    let report = args.dir.join(REPORT_NAME);
    match std::fs::write(&report, markdown) {
        Ok(()) => eprintln!("report written to {}", report.display()),
        Err(error) => eprintln!("cannot write {}: {error}", report.display()),
    }
    let bad = rows
        .iter()
        .any(|row| matches!(verdict_of(row), Verdict::Worse | Verdict::Lies | Verdict::Hangs));
    ExitCode::from(u8::from(bad))
}

fn entries_of(dir: &Path, manifest: Option<&Manifest>, only: &[String]) -> Vec<ManifestEntry> {
    let wanted = |name: &str| only.is_empty() || only.iter().any(|candidate| candidate.eq_ignore_ascii_case(name));
    if let Some(manifest) = manifest {
        return manifest
            .variants
            .iter()
            .filter(|entry| wanted(&entry.name) && entry.file.is_file())
            .cloned()
            .collect();
    }
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.is_file() && path.file_name().is_some_and(|name| name != stress::MANIFEST_NAME))
        .collect();
    files.sort();
    files
        .into_iter()
        .map(|file| ManifestEntry {
            name: file.file_stem().unwrap_or_default().to_string_lossy().into_owned(),
            damage: String::new(),
            size: std::fs::metadata(&file).map_or(0, |meta| meta.len()),
            file,
        })
        .filter(|entry| wanted(&entry.name))
        .collect()
}

/// Repairs and measures one copy on a thread of its own: a strategy that ignores its budget would otherwise stop the
/// whole check, and that is itself a finding worth a row.
fn check_one(
    entry: &ManifestEntry,
    options: &RepairOptions,
    original: Option<&Arc<Vec<String>>>,
    patience: Duration,
) -> Row {
    let name = entry.name.clone();
    eprintln!("{name}: measuring the damaged copy ({} bytes)", entry.size);
    let before = health(&entry.file);
    let before_kept = original.map(|hashes| kept(hashes, &entry.file));
    eprintln!("{name}: before: {}", before.summary());
    let (sender, receiver) = std::sync::mpsc::channel();
    let (file, owned_options, hashes) = (entry.file.clone(), options.clone(), original.cloned());
    std::thread::spawn(move || {
        eprintln!("{name}: repairing");
        let report = repair_file(&file, &owned_options);
        eprintln!(
            "{name}: repair {} by {} in {:.1}s{}",
            report.outcome.as_str(),
            report.winning_strategy.as_deref().unwrap_or("no strategy"),
            report.elapsed_ms as f64 / 1000.0,
            report
                .error
                .as_ref()
                .map_or_else(String::new, |error| format!(" ({error})")),
        );
        let (after, after_kept) = if let Some(path) = report.output_path.clone() {
            eprintln!("{name}: measuring the repaired file");
            (Some(health(&path)), hashes.as_ref().map(|hashes| kept(hashes, &path)))
        } else {
            eprintln!("{name}: nothing was written");
            (None, None)
        };
        // The check may have given up already, which leaves nobody to receive.
        let _ = sender.send((report, after, after_kept));
    });
    let (report, after, after_kept, timed_out) =
        if let Ok((report, after, after_kept)) = receiver.recv_timeout(patience) {
            (report, after, after_kept, false)
        } else {
            let mut report = RepairReport::failed(
                entry.file.clone(),
                options.mode,
                format!(
                    "no answer after {}s, a strategy ignores its time budget",
                    patience.as_secs()
                ),
            );
            report.elapsed_ms = u64::try_from(patience.as_millis()).unwrap_or(u64::MAX);
            (report, None, None, true)
        };
    Row {
        name: entry.name.clone(),
        before,
        before_kept,
        report,
        after,
        after_kept,
        timed_out,
    }
}

/// The share of the original's pictures that `path` still shows.
fn kept(original: &[String], path: &Path) -> f64 {
    match matching_frames(original, path) {
        Some((matching, total)) if total > 0 => matching as f64 / total as f64,
        _ => 0.0,
    }
}

fn verdict_of(row: &Row) -> Verdict {
    if row.timed_out {
        return Verdict::Hangs;
    }
    let claims_fixed = matches!(row.report.outcome, Outcome::FullyRepaired);
    let Some(after) = &row.after else {
        return if row.before.healthy {
            Verdict::Untouched
        } else {
            Verdict::NotFixed
        };
    };
    let lost_content = match (row.before_kept, row.after_kept) {
        (Some(before), Some(after)) => after + (1.0 - KEPT_ENOUGH) < before,
        _ => false,
    };
    if claims_fixed && (!after.healthy || lost_content) {
        return Verdict::Lies;
    }
    if let (Some(before), Some(after_kept)) = (row.before_kept, row.after_kept) {
        return if after_kept > before + (1.0 - KEPT_ENOUGH) || (!row.before.healthy && after.healthy) {
            Verdict::Improved
        } else if lost_content {
            Verdict::Worse
        } else {
            Verdict::Same
        };
    }
    match (row.before.healthy, after.healthy) {
        (false, true) => Verdict::Improved,
        (true, false) => Verdict::Worse,
        (true, true) => Verdict::Untouched,
        (false, false) => match (row.before.clean_frames(), after.clean_frames()) {
            (Some(before), Some(after)) if after > before => Verdict::Improved,
            (Some(before), Some(after)) if after < before => Verdict::Worse,
            _ => Verdict::Same,
        },
    }
}

fn percent(share: Option<f64>) -> String {
    share.map_or_else(|| "-".to_owned(), |share| format!("{:.0}%", share * 100.0))
}

/// A plain text table, or the same as markdown.
fn render(rows: &[Row], markdown: bool) -> String {
    let mut sorted: Vec<&Row> = rows.iter().collect();
    sorted.sort_by(|a, b| a.name.cmp(&b.name));
    let header = [
        "damage",
        "before",
        "of original",
        "repair",
        "after",
        "of original",
        "verdict",
        "ms",
    ];
    let lines: Vec<[String; 8]> = sorted
        .iter()
        .map(|row| {
            [
                row.name.clone(),
                row.before.summary(),
                percent(row.before_kept),
                format!(
                    "{}{}",
                    row.report.outcome.as_str(),
                    row.report
                        .winning_strategy
                        .as_ref()
                        .map_or_else(String::new, |strategy| format!(" ({strategy})"))
                ),
                row.after
                    .as_ref()
                    .map_or_else(|| "no output".to_owned(), Health::summary),
                percent(row.after_kept),
                verdict_of(row).as_str().to_owned(),
                row.report.elapsed_ms.to_string(),
            ]
        })
        .collect();
    let mut out = String::new();
    if markdown {
        let _ = writeln!(out, "| {} |", header.join(" | "));
        let _ = writeln!(out, "|{}", "---|".repeat(header.len()));
        for line in &lines {
            let _ = writeln!(out, "| {} |", line.join(" | "));
        }
        for row in sorted
            .iter()
            .filter(|row| !row.report.notes.is_empty() || row.report.error.is_some())
        {
            let _ = writeln!(
                out,
                "\n- {}: {}{}",
                row.name,
                row.report.notes.join("; "),
                row.report
                    .error
                    .as_ref()
                    .map_or_else(String::new, |error| format!(" ERROR: {error}"))
            );
        }
        return out;
    }
    let widths: Vec<usize> = header
        .iter()
        .enumerate()
        .map(|(column, title)| {
            lines
                .iter()
                .filter_map(|line| line.get(column))
                .map(|cell| cell.chars().count())
                .fold(title.len(), usize::max)
        })
        .collect();
    let format_line = |cells: &[&str]| {
        cells
            .iter()
            .zip(&widths)
            .map(|(cell, width)| format!("{cell:<width$}"))
            .collect::<Vec<_>>()
            .join("  ")
    };
    let _ = writeln!(out, "{}", format_line(&header));
    for line in &lines {
        let cells: Vec<&str> = line.iter().map(String::as_str).collect();
        let _ = writeln!(out, "{}", format_line(&cells));
    }
    let count = |verdict: Verdict| sorted.iter().filter(|row| verdict_of(row) == verdict).count();
    let _ = write!(
        out,
        "\n{} damaged copies: {} improved, {} same, {} worse, {} not fixed, {} lies, {} hang",
        sorted.len(),
        count(Verdict::Improved),
        count(Verdict::Same),
        count(Verdict::Worse),
        count(Verdict::NotFixed),
        count(Verdict::Lies),
        count(Verdict::Hangs),
    );
    out
}
