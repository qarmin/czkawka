//! Actions on the files of the results, done by the real source.

use std::{
    path::{Path, PathBuf},
    time::Duration,
};

use czkawka_core::{
    common::fs_ops::{
        make_file_symlink, make_hard_link, remove_folder_if_contains_only_empty_folders, remove_single_file,
        remove_single_folder,
    },
    tools::file_repair::RepairPreset,
};
use rayon::iter::{IntoParallelIterator, ParallelIterator};

use super::action_run::ActionRun;
use crate::widgets::i18n::fl;

fn already_exists(target: &Path) -> String {
    let file = target.display().to_string();
    fl(
        "rust_file_already_exists",
        &[("file", file.clone())],
        format!("File \"{file}\" already exists, and will not be overridden"),
    )
}

pub(crate) fn rename_failed(old: &str, new: &Path, error: &dyn std::fmt::Display) -> String {
    let new_path = new.display().to_string();
    fl(
        "rust_failed_to_rename_file",
        &[
            ("old_path", old.to_owned()),
            ("new_path", new_path.clone()),
            ("error", error.to_string()),
        ],
        format!("Failed to rename file {old} to {new_path}, error: {error}"),
    )
}

fn link_failed(rework: &Rework, name: &str, target: &str, error: &std::io::Error) -> String {
    let (key, verb) = if *rework == Rework::Softlink {
        ("rust_symlink_failed", "symlink")
    } else {
        ("rust_hardlink_failed", "hardlink")
    };
    fl(
        key,
        &[
            ("name", name.to_owned()),
            ("target", target.to_owned()),
            ("reason", error.to_string()),
        ],
        format!("Failed to {verb} {name} to {target}, reason {error}"),
    )
}

/// How Delete removes: for good, or into the trash.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Removal {
    Permanent,
    Trash,
}

/// What a delete does to a folder: the empty-folder tools list folders that must hold no files, File Search lists
/// folders the user chose to remove with everything inside.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Folders {
    OnlyEmpty,
    Whole,
}

/// What an action did: the full paths it handled and one line for each that failed.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Outcome {
    pub done: Vec<String>,
    pub errors: Vec<String>,
}

/// Removes files and folders; a folder is removed only when it is empty of files, as `czkawka_core` does. The files go
/// in parallel on a pool of their own (the global one is built once by the first scan, with the chosen thread count,
/// and a delete must not build it first); the folders one after another, because removing a folder takes the folders
/// inside it with it.
pub fn remove(paths: Vec<String>, removal: Removal, folder_rule: Folders, run: &ActionRun) -> Outcome {
    let to_trash = removal == Removal::Trash;
    let is_folder = |path: &String| std::fs::symlink_metadata(path).is_ok_and(|meta| meta.is_dir());
    let removed_files: Vec<(String, Result<(), String>)> =
        match rayon::ThreadPoolBuilder::new().num_threads(run.threads()).build() {
            Ok(pool) => pool.install(|| {
                let (folders, files): (Vec<String>, Vec<String>) = paths.into_par_iter().partition(is_folder);
                let mut removed: Vec<(String, Result<(), String>)> = files
                    .into_par_iter()
                    .filter_map(|path| run.begin().then(|| (remove_single_file(&path, to_trash), path)))
                    .map(|(result, path)| (path, result))
                    .collect();
                removed.extend(
                    folders
                        .into_iter()
                        .map_while(|path| run.begin().then(|| (remove_folder(&path, to_trash, folder_rule), path)))
                        .map(|(result, path)| (path, result)),
                );
                removed
            }),
            Err(error) => {
                return Outcome {
                    errors: vec![error.to_string()],
                    ..Outcome::default()
                };
            }
        };
    let mut outcome = Outcome::default();
    for (path, result) in removed_files {
        match result {
            Ok(()) => outcome.done.push(path),
            Err(error) => outcome.errors.push(error),
        }
    }
    outcome
}

fn remove_folder(path: &str, to_trash: bool, folders: Folders) -> Result<(), String> {
    match folders {
        Folders::OnlyEmpty => remove_folder_if_contains_only_empty_folders(path, to_trash),
        Folders::Whole => remove_single_folder(path, to_trash),
    }
}

/// What Hardlink, Softlink and Rename do to the checked files.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Rework {
    Hardlink,
    Softlink,
    FixExtension,
    FixName,
    Move,
    Copy,
    CleanExif {
        overwrite: bool,
    },
    Optimize(Encoding),
    Crop {
        overwrite: bool,
        reencode: Option<(czkawka_core::tools::video_optimizer::VideoCodec, u32)>,
    },
    Repair(RepairPlan),
}

/// What the Repair confirmation chose.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RepairPlan {
    /// A healthy file from the same source, for files that lost the description of their video.
    pub reference: Option<String>,
    /// `None` puts the repaired copy next to the original.
    pub output_dir: Option<String>,
    pub replace_original: bool,
}

/// The longest one file may take to repair.
const FIX_TIME_BUDGET: Duration = Duration::from_secs(120);

/// Repairs each file by the plan; the repaired copy is a new file, so no row leaves the list.
pub fn repair(files: Vec<String>, plan: &RepairPlan, run: &ActionRun) -> Outcome {
    use czkawka_core::tools::file_repair::{FixOutcome, FixParameters, cancel_scope, fix_file};
    let params = FixParameters {
        preset: RepairPreset::Aggressive,
        references: plan.reference.iter().map(PathBuf::from).collect(),
        output_dir: plan.output_dir.as_ref().map(PathBuf::from),
        replace_original: plan.replace_original,
        time_budget: FIX_TIME_BUDGET,
    };
    let _cancel = cancel_scope(run.stop_flag());
    in_parallel(files, run, |path| {
        match fix_file(Path::new(&path), &params, run.stop_flag()) {
            FixOutcome::Fixed { .. } => Ok(path),
            FixOutcome::Failed(reason) => Err(format!("Failed to repair {path}, reason: {reason}")),
            FixOutcome::Cancelled => Err(format!("Repair of {path} was cancelled")),
        }
    })
}

/// Runs `work` on every item in parallel on a pool of its own (see [`remove`]), keeping the order of the items in the
/// outcome; an item that starts after Stop was pressed is left alone. `work` gives the name of what was done or the error.
fn in_parallel<T: Send>(items: Vec<T>, run: &ActionRun, work: impl Fn(T) -> Result<String, String> + Sync) -> Outcome {
    let results: Vec<Option<Result<String, String>>> =
        match rayon::ThreadPoolBuilder::new().num_threads(run.threads()).build() {
            Ok(pool) => pool.install(|| {
                items
                    .into_par_iter()
                    .map(|item| run.begin().then(|| work(item)))
                    .collect()
            }),
            Err(error) => {
                return Outcome {
                    errors: vec![error.to_string()],
                    ..Outcome::default()
                };
            }
        };
    let mut outcome = Outcome::default();
    for result in results.into_iter().flatten() {
        match result {
            Ok(done) => outcome.done.push(done),
            Err(error) => outcome.errors.push(error),
        }
    }
    outcome
}

/// Like [`in_parallel`] but one item after another, as Krokiet does for videos: every transcode already uses all cores
/// and several of them at once can exhaust the memory.
fn in_sequence<T>(items: Vec<T>, run: &ActionRun, work: impl Fn(T) -> Result<String, String>) -> Outcome {
    let mut outcome = Outcome::default();
    for item in items {
        if !run.begin() {
            break;
        }
        match work(item) {
            Ok(done) => outcome.done.push(done),
            Err(error) => outcome.errors.push(error),
        }
    }
    outcome
}

/// Makes each `derived` file a link to its `original`.
pub fn link(pairs: Vec<(String, String)>, rework: &Rework, run: &ActionRun) -> Outcome {
    in_parallel(pairs, run, |(original, derived)| {
        let result = match rework {
            Rework::Hardlink => make_hard_link(&original, &derived),
            Rework::Softlink => make_file_symlink(&original, &derived),
            Rework::FixExtension
            | Rework::FixName
            | Rework::Move
            | Rework::Copy
            | Rework::CleanExif { .. }
            | Rework::Optimize(_)
            | Rework::Crop { .. }
            | Rework::Repair(_) => Ok(()),
        };
        match result {
            Ok(()) => Ok(derived),
            Err(error) => Err(link_failed(rework, &original, &derived, &error)),
        }
    })
}

/// Gives each file the extension its content was detected as.
pub fn fix_extensions(files: Vec<(String, String)>, run: &ActionRun) -> Outcome {
    in_parallel(files, run, |(path, proper)| {
        if proper.is_empty() {
            return Err(format!("No proper extension known for {path}"));
        }
        let target = Path::new(&path).with_extension(&proper);
        if target.exists() {
            return Err(already_exists(&target));
        }
        match std::fs::rename(&path, &target) {
            Ok(()) => Ok(path),
            Err(error) => Err(rename_failed(&path, &target, &error)),
        }
    })
}

/// Opens a file or a folder with the program the system chose for it.
pub fn open(path: &Path) -> Result<(), String> {
    launch(path).map_err(|error| format!("Cannot open {}: {error}", path.display()))
}

/// `open::that_detached` sets a new session in the child (`pre_exec`), which makes std fork the whole process: with
/// gigabytes of results that copied the page tables for over a hundred milliseconds on the window's thread. Without
/// `pre_exec` std uses `posix_spawn`, which does not copy them, and a thread reaps the launcher.
#[cfg(all(unix, not(target_os = "macos")))]
fn launch(path: &Path) -> std::io::Result<()> {
    use std::process::Stdio;

    let mut last = std::io::Error::new(std::io::ErrorKind::NotFound, "no program to open it with");
    for mut command in open::commands(path) {
        command.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
        match command.spawn() {
            Ok(mut child) => {
                std::thread::spawn(move || match child.wait() {
                    Ok(status) if !status.success() => log::warn!("The program that opens files ended with {status}"),
                    Err(error) => log::warn!("Cannot wait for the program that opens files: {error}"),
                    Ok(_) => {}
                });
                return Ok(());
            }
            Err(error) => last = error,
        }
    }
    Err(last)
}

#[cfg(not(all(unix, not(target_os = "macos"))))]
fn launch(path: &Path) -> std::io::Result<()> {
    open::that_detached(path)
}

/// The folder or files the system chooser returns, empty when it was cancelled.
pub fn choose(title: &str, directory: bool, multiple: bool) -> Result<Vec<String>, String> {
    let mut dialog = zelazo::app::FileDialog::new(title);
    if directory {
        dialog = dialog.pick_directory();
    }
    if multiple {
        dialog = dialog.multiple();
    }
    dialog
        .show()
        .map(|paths| paths.iter().map(|path| path.to_string_lossy().into_owned()).collect())
        .map_err(|error| format!("No file chooser available: {error:?}"))
}

/// How Move places files.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Placement {
    pub copy: bool,
    pub preserve_folders: bool,
    pub rename_on_conflict: bool,
}

fn free_name(wanted: &Path, claimed: &std::collections::HashSet<std::path::PathBuf>) -> std::path::PathBuf {
    if !claimed.contains(wanted) && !wanted.exists() {
        return wanted.to_path_buf();
    }
    let stem = wanted
        .file_stem()
        .map_or_default(|stem| stem.to_string_lossy().into_owned());
    let extension = wanted
        .extension()
        .map_or_default(|extension| format!(".{}", extension.to_string_lossy()));
    (1..u32::MAX)
        .map(|number| wanted.with_file_name(format!("{stem}({number}){extension}")))
        .find(|candidate| !claimed.contains(candidate) && !candidate.exists())
        .unwrap_or_else(|| wanted.to_path_buf())
}

/// Moves or copies files into `target`; across file systems a move copies and then removes the original.
pub fn relocate(paths: Vec<String>, target: &Path, placement: Placement, run: &ActionRun) -> Outcome {
    let mut outcome = Outcome::default();
    if let Err(error) = std::fs::create_dir_all(target) {
        let folder = target.display().to_string();
        outcome.errors.push(fl(
            "rust_cannot_create_output_folder",
            &[("output_folder", folder.clone()), ("error", error.to_string())],
            format!("Cannot create output folder {folder}, reason: {error}"),
        ));
        return outcome;
    }
    let claimed = std::sync::Mutex::new(std::collections::HashSet::new());
    let moved = in_parallel(paths, run, |path| {
        let source = Path::new(&path);
        let relative = if placement.preserve_folders {
            source
                .components()
                .filter(|component| matches!(component, std::path::Component::Normal(_)))
                .collect::<std::path::PathBuf>()
        } else {
            source.file_name().map_or_default(std::path::PathBuf::from)
        };
        let mut wanted = target.join(relative);
        if placement.rename_on_conflict {
            let mut claimed = claimed.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            wanted = free_name(&wanted, &claimed);
            claimed.insert(wanted.clone());
        } else if wanted.exists() {
            return Err(already_exists(&wanted));
        }
        wanted
            .parent()
            .map_or(Ok(()), std::fs::create_dir_all)
            .and_then(|()| place(source, &wanted, placement.copy))
            .map(|()| path.clone())
            .map_err(|error| {
                fl(
                    "rust_error_copying_file",
                    &[
                        ("input", path.clone()),
                        ("output", wanted.display().to_string()),
                        ("reason", error.to_string()),
                    ],
                    format!(
                        "Error while copying \"{path}\" to \"{}\", reason: {error}",
                        wanted.display()
                    ),
                )
            })
    });
    outcome.done = moved.done;
    outcome.errors.extend(moved.errors);
    outcome
}

fn place(source: &Path, wanted: &Path, copy: bool) -> std::io::Result<()> {
    if !copy && std::fs::rename(source, wanted).is_ok() {
        return Ok(());
    }
    if source.is_dir() {
        copy_folder(source, wanted)?;
        return if copy { Ok(()) } else { std::fs::remove_dir_all(source) };
    }
    std::fs::copy(source, wanted)?;
    if copy { Ok(()) } else { std::fs::remove_file(source) }
}

fn copy_folder(source: &Path, wanted: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(wanted)?;
    for entry in std::fs::read_dir(source)? {
        let entry = entry?;
        let to = wanted.join(entry.file_name());
        let kind = entry.file_type()?;
        if kind.is_symlink() {
            copy_symlink(&entry.path(), &to)?;
        } else if kind.is_dir() {
            copy_folder(&entry.path(), &to)?;
        } else {
            std::fs::copy(entry.path(), to)?;
        }
    }
    Ok(())
}

/// A link is copied as a link, not as what it points to (which may be a folder, a huge file or nothing at all).
#[cfg(unix)]
fn copy_symlink(source: &Path, wanted: &Path) -> std::io::Result<()> {
    std::os::unix::fs::symlink(std::fs::read_link(source)?, wanted)
}

#[cfg(not(unix))]
fn copy_symlink(source: &Path, wanted: &Path) -> std::io::Result<()> {
    std::fs::copy(source, wanted).map(drop)
}

/// Removes the tags the scan kept for each file (the ignored tags stay), in place or into a copy named
/// `*.czkawka_cleaned_exif.*`.
pub fn clean_exif(files: Vec<(String, Vec<(u16, String)>)>, overwrite: bool, run: &ActionRun) -> Outcome {
    use czkawka_core::tools::exif_remover::core::clean_exif_tags;
    in_parallel(files, run, |(path, tags)| {
        clean_exif_tags(&path, &tags, overwrite).map(|_| path)
    })
}

/// Writes the list as `<name>.txt`, `.csv` and `.json` into `directory`; a group is a blank line in the text, an
/// array of objects in the JSON. Returns the files written.
pub fn save_results(
    directory: &Path,
    name: &str,
    columns: &[&str],
    rows: &[crate::data::Row],
) -> Result<Vec<std::path::PathBuf>, String> {
    let lines: Vec<Option<Vec<String>>> = rows
        .iter()
        .map(|row| (!row.header).then(|| (0..columns.len()).map(|at| row.value(at).into_owned()).collect()))
        .collect();
    let mut text = String::new();
    let mut csv = format!("{}\n", columns.join(","));
    let mut groups: Vec<Vec<serde_json::Value>> = vec![Vec::new()];
    for line in &lines {
        let Some(values) = line else {
            text.push('\n');
            if groups.last().is_some_and(|group| !group.is_empty()) {
                groups.push(Vec::new());
            }
            continue;
        };
        text.push_str(&values.join("\t"));
        text.push('\n');
        csv.push_str(&values.iter().map(|value| csv_cell(value)).collect::<Vec<_>>().join(","));
        csv.push('\n');
        let object: serde_json::Map<String, serde_json::Value> = columns
            .iter()
            .zip(values)
            .map(|(column, value)| ((*column).to_owned(), serde_json::Value::String(value.clone())))
            .collect();
        if let Some(group) = groups.last_mut() {
            group.push(serde_json::Value::Object(object));
        }
    }
    groups.retain(|group| !group.is_empty());
    let json = serde_json::to_string_pretty(&groups).map_err(|error| error.to_string())?;
    let mut written = Vec::new();
    for (extension, content) in [("txt", text), ("csv", csv), ("json", json)] {
        let path = directory.join(format!("{name}.{extension}"));
        std::fs::write(&path, content).map_err(|error| format!("Cannot write {}: {error}", path.display()))?;
        written.push(path);
    }
    Ok(written)
}

fn csv_cell(value: &str) -> String {
    if value.contains([',', '"', '\n']) {
        format!("\"{}\"", value.replace('"', "\"\""))
    } else {
        value.to_owned()
    }
}

/// Renames each file inside its folder to the new name Bad Names suggests.
pub fn rename_to(files: Vec<(String, String)>, run: &ActionRun) -> Outcome {
    in_parallel(files, run, |(path, new_name)| {
        if new_name.is_empty() || new_name.contains(['/', '\\']) {
            return Err(format!("No usable new name for {path}"));
        }
        let target = Path::new(&path).with_file_name(&new_name);
        if target.exists() {
            return Err(already_exists(&target));
        }
        match std::fs::rename(&path, &target) {
            Ok(()) => Ok(path),
            Err(error) => Err(rename_failed(&path, &target, &error)),
        }
    })
}

/// The options of the Optimize confirmation; the codec, quality and limits Krokiet sets elsewhere keep its defaults.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Encoding {
    pub fail_if_bigger: bool,
    pub overwrite: bool,
    pub limit_size: bool,
    pub limit_fps: bool,
    pub codec: czkawka_core::tools::video_optimizer::VideoCodec,
    pub quality: u32,
    pub noise_reduction: czkawka_core::tools::video_optimizer::NoiseReductionMethod,
    pub noise_strength: u32,
    pub max_size: (u32, u32),
    pub max_fps: u32,
}

/// Re-encodes each video (path and the codec it has now); one that has the target codec already is skipped as done.
pub fn optimize(videos: Vec<(String, String)>, encoding: Encoding, run: &ActionRun) -> Outcome {
    use czkawka_core::tools::video_optimizer::{VideoTranscodeFixParams, core::process_video};
    let params = VideoTranscodeFixParams {
        codec: encoding.codec,
        quality: encoding.quality,
        fail_if_not_smaller: encoding.fail_if_bigger,
        overwrite_original: encoding.overwrite,
        max_dimensions: encoding.limit_size.then_some(encoding.max_size),
        max_fps: encoding.limit_fps.then_some(encoding.max_fps),
        noise_reduction: encoding.noise_reduction,
        noise_reduction_strength: encoding.noise_strength,
    };
    let target = encoding.codec.as_codec_name();
    in_sequence(videos, run, |(path, codec)| {
        if codec == target {
            return Ok(path);
        }
        let size = std::fs::metadata(&path).map_or(0, |meta| meta.len());
        process_video(run.stop_flag(), &path, size, &params).map(|()| path)
    })
}

/// One video to crop: its path, the codec it has now and what to cut.
pub type CropJob = (String, String, crate::data::Crop);

/// Cuts each video to its rectangle, re-encoding with the codec and quality when given, as Krokiet's Optimize does in the crop mode.
pub fn crop(
    jobs: Vec<CropJob>,
    overwrite: bool,
    reencode: Option<(czkawka_core::tools::video_optimizer::VideoCodec, u32)>,
    run: &ActionRun,
) -> Outcome {
    use czkawka_core::tools::video_optimizer::{
        VideoCropSingleFixParams, VideoCroppingMechanism, core::fix_video_crop,
    };
    in_sequence(jobs, run, |(path, _codec, crop)| {
        let params = VideoCropSingleFixParams {
            overwrite_original: overwrite,
            target_codec: reencode.map(|(codec, _)| codec),
            quality: reencode.map(|(_, quality)| quality),
            crop_rectangle: crop.rectangle,
            crop_mechanism: if crop.static_content {
                VideoCroppingMechanism::StaticContent
            } else {
                VideoCroppingMechanism::BlackBars
            },
        };
        fix_video_crop(std::path::Path::new(&path), &params, run.stop_flag()).map(|()| path)
    })
}

/// Remembers how the healthy videos under `folders` were recorded; `Ok(None)` when Stop ended it before anything was saved.
pub fn collect_references(
    folders: &[PathBuf],
    max_profiles: usize,
    run: &ActionRun,
) -> Result<Option<czkawka_core::tools::file_repair::CollectedReferences>, String> {
    let (sender, receiver) = crossbeam_channel::unbounded();
    std::thread::scope(|scope| {
        scope.spawn(|| {
            while let Ok(data) = receiver.recv() {
                run.publish(data);
            }
        });
        let result =
            czkawka_core::tools::file_repair::collect_references(folders, max_profiles, run.stop_flag(), Some(&sender));
        drop(sender);
        result
    })
}
