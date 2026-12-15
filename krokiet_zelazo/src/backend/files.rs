//! Actions on the files of the results, done by the real source.

use std::path::Path;

use czkawka_core::common::fs_ops::{make_file_symlink, make_hard_link, remove_single_file, remove_single_folder};
use krokiet_zelazo_widgets::i18n::fl;

fn already_exists(target: &Path) -> String {
    let file = target.display().to_string();
    fl(
        "rust_file_already_exists",
        &[("file", file.clone())],
        format!("File \"{file}\" already exists, and will not be overridden"),
    )
}

fn rename_failed(old: &str, new: &Path, error: &dyn std::fmt::Display) -> String {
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

/// How Delete removes: for good, or into the trash.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Removal {
    Permanent,
    Trash,
}

/// What an action did: the full paths it handled and one line for each that failed.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Outcome {
    pub done: Vec<String>,
    pub errors: Vec<String>,
}

/// Removes files and folders; a folder is removed only when it is empty of files, as `czkawka_core` does.
pub fn remove(paths: Vec<String>, removal: Removal) -> Outcome {
    let to_trash = removal == Removal::Trash;
    let mut outcome = Outcome::default();
    for path in paths {
        let is_folder = std::fs::symlink_metadata(&path).is_ok_and(|meta| meta.is_dir());
        let result = if is_folder {
            remove_single_folder(&path, to_trash)
        } else {
            remove_single_file(&path, to_trash)
        };
        match result {
            Ok(()) => outcome.done.push(path),
            Err(error) => outcome.errors.push(format!("Cannot remove {path}: {error}")),
        }
    }
    outcome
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
}

/// Makes each `derived` file a link to its `original`.
pub fn link(pairs: Vec<(String, String)>, rework: &Rework) -> Outcome {
    let mut outcome = Outcome::default();
    for (original, derived) in pairs {
        let result = match rework {
            Rework::Hardlink => make_hard_link(&original, &derived),
            Rework::Softlink => make_file_symlink(&original, &derived),
            Rework::FixExtension
            | Rework::FixName
            | Rework::Move
            | Rework::Copy
            | Rework::CleanExif { .. }
            | Rework::Optimize(_)
            | Rework::Crop { .. } => Ok(()),
        };
        match result {
            Ok(()) => outcome.done.push(derived),
            Err(error) => outcome
                .errors
                .push(format!("Cannot link {derived} to {original}: {error}")),
        }
    }
    outcome
}

/// Gives each file the first extension of its group; `proper` is the comma separated extensions Krokiet lists.
pub fn fix_extensions(files: Vec<(String, String)>) -> Outcome {
    let mut outcome = Outcome::default();
    for (path, proper) in files {
        let Some(extension) = proper.split(',').map(str::trim).find(|part| !part.is_empty()) else {
            outcome.errors.push(format!("No proper extension known for {path}"));
            continue;
        };
        let target = Path::new(&path).with_extension(extension);
        if target.exists() {
            outcome.errors.push(already_exists(&target));
            continue;
        }
        match std::fs::rename(&path, &target) {
            Ok(()) => outcome.done.push(path),
            Err(error) => outcome.errors.push(rename_failed(&path, &target, &error)),
        }
    }
    outcome
}

/// Opens a file or a folder with the program the system chose for it.
pub fn open(path: &Path) -> Result<(), String> {
    open::that_detached(path).map_err(|error| format!("Cannot open {}: {error}", path.display()))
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

fn free_name(wanted: &Path) -> std::path::PathBuf {
    if !wanted.exists() {
        return wanted.to_path_buf();
    }
    let stem = wanted
        .file_stem()
        .map_or_default(|stem| stem.to_string_lossy().into_owned());
    let extension = wanted
        .extension()
        .map_or_default(|extension| format!(".{}", extension.to_string_lossy()));
    (1..u32::MAX)
        .map(|number| wanted.with_file_name(format!("{stem}_{number}{extension}")))
        .find(|candidate| !candidate.exists())
        .unwrap_or_else(|| wanted.to_path_buf())
}

/// Moves or copies files into `target`; across file systems a move copies and then removes the original.
pub fn relocate(paths: Vec<String>, target: &Path, placement: Placement) -> Outcome {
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
    for path in paths {
        let source = Path::new(&path);
        let relative = if placement.preserve_folders {
            source.strip_prefix("/").unwrap_or(source).to_path_buf()
        } else {
            source.file_name().map_or_default(std::path::PathBuf::from)
        };
        let mut wanted = target.join(relative);
        if placement.rename_on_conflict {
            wanted = free_name(&wanted);
        } else if wanted.exists() {
            outcome.errors.push(already_exists(&wanted));
            continue;
        }
        let result = wanted
            .parent()
            .map_or(Ok(()), std::fs::create_dir_all)
            .and_then(|()| place(source, &wanted, placement.copy));
        match result {
            Ok(()) => outcome.done.push(path),
            Err(error) => outcome.errors.push(fl(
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
            )),
        }
    }
    outcome
}

fn place(source: &Path, wanted: &Path, copy: bool) -> std::io::Result<()> {
    if !copy && std::fs::rename(source, wanted).is_ok() {
        return Ok(());
    }
    if source.is_dir() {
        return Err(std::io::Error::other("folders are moved only inside one file system"));
    }
    std::fs::copy(source, wanted)?;
    if copy { Ok(()) } else { std::fs::remove_file(source) }
}

/// Removes every EXIF tag the scan lists for the files, in place or into a copy named `*.czkawka_cleaned_exif.*`.
pub fn clean_exif(paths: Vec<String>, overwrite: bool) -> Outcome {
    use czkawka_core::tools::exif_remover::core::{clean_exif_tags, extract_exif_tags_public};
    let mut outcome = Outcome::default();
    for path in paths {
        let result =
            extract_exif_tags_public(Path::new(&path)).and_then(|tags| clean_exif_tags(&path, &tags, overwrite));
        match result {
            Ok(_) => outcome.done.push(path),
            Err(error) => outcome.errors.push(error),
        }
    }
    outcome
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
pub fn rename_to(files: Vec<(String, String)>) -> Outcome {
    let mut outcome = Outcome::default();
    for (path, new_name) in files {
        if new_name.is_empty() || new_name.contains('/') {
            outcome.errors.push(format!("No usable new name for {path}"));
            continue;
        }
        let target = Path::new(&path).with_file_name(&new_name);
        if target.exists() {
            outcome.errors.push(already_exists(&target));
            continue;
        }
        match std::fs::rename(&path, &target) {
            Ok(()) => outcome.done.push(path),
            Err(error) => outcome.errors.push(rename_failed(&path, &target, &error)),
        }
    }
    outcome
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
    pub hardware: czkawka_core::tools::video_optimizer::HardwareEncoder,
    pub noise_reduction: czkawka_core::tools::video_optimizer::NoiseReductionMethod,
    pub noise_strength: u32,
    pub max_size: (u32, u32),
    pub max_fps: u32,
    pub custom_command: Option<String>,
}

/// Re-encodes each video with ffmpeg on the processor, as Krokiet's Optimize does.
pub fn optimize(paths: Vec<String>, encoding: Encoding) -> Outcome {
    use czkawka_core::tools::video_optimizer::{VideoTranscodeFixParams, core::process_video};
    let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let params = VideoTranscodeFixParams {
        codec: encoding.codec,
        hardware_encoder: encoding.hardware,
        quality: encoding.quality,
        fail_if_not_smaller: encoding.fail_if_bigger,
        overwrite_original: encoding.overwrite,
        max_dimensions: encoding.limit_size.then_some(encoding.max_size),
        max_fps: encoding.limit_fps.then_some(encoding.max_fps),
        noise_reduction: encoding.noise_reduction,
        noise_reduction_strength: encoding.noise_strength,
        custom_ffmpeg_command: encoding.custom_command,
    };
    let mut outcome = Outcome::default();
    for path in paths {
        let size = std::fs::metadata(&path).map_or(0, |meta| meta.len());
        match process_video(&stop, &path, size, &params) {
            Ok(()) => outcome.done.push(path),
            Err(error) => outcome.errors.push(error),
        }
    }
    outcome
}

/// One video to crop: its path, the codec it has now and what to cut.
pub type CropJob = (String, String, crate::data::Crop);

/// Cuts each video to its rectangle, re-encoding with the codec and quality when given, as Krokiet's Optimize does in the crop mode.
pub fn crop(
    jobs: Vec<CropJob>,
    overwrite: bool,
    reencode: Option<(czkawka_core::tools::video_optimizer::VideoCodec, u32)>,
) -> Outcome {
    use czkawka_core::tools::video_optimizer::{
        VideoCropSingleFixParams, VideoCroppingMechanism, core::fix_video_crop,
    };
    let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let mut outcome = Outcome::default();
    for (path, codec, crop) in jobs {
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
        match fix_video_crop(std::path::Path::new(&path), &params, &stop, &codec) {
            Ok(()) => outcome.done.push(path),
            Err(error) => outcome.errors.push(error),
        }
    }
    outcome
}
