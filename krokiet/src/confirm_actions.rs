//! What OK does in a confirmation: the file actions of the real mode and the made-up results of the mock.

use czkawka_core::{
    common::progress_data::ToolStage,
    tools::{
        file_repair::{CollectedReferences, ProfileStore},
        video_optimizer::{NoiseReductionMethod, VideoCodec},
    },
};
use zelazo::app::Task;

use crate::{
    DataSource, Krokiet, Msg, Popup,
    backend::{
        self,
        files::{Outcome, Removal, Rework},
    },
    confirm::MOVE_TARGET,
    options::{Combo, DialogOption, Switch, TextField},
    selection,
};

pub(crate) fn link_pairs(tool: crate::data::Tool, rows: &[crate::data::Row]) -> Vec<(String, String)> {
    let mut pairs = Vec::new();
    let mut original: Option<String> = None;
    for row in rows {
        if row.header {
            original = row.is_reference().then(|| selection::full_path(tool, row));
        } else if row.checked {
            let path = selection::full_path(tool, row);
            match &original {
                Some(source) => pairs.push((source.clone(), path)),
                None => original = Some(path),
            }
        }
    }
    pairs
}

pub(crate) fn link_stage(rework: &Rework) -> ToolStage {
    if *rework == Rework::Softlink {
        ToolStage::SymlinkingFiles
    } else {
        ToolStage::HardlinkingFiles
    }
}

impl Krokiet {
    /// How many groups have every row checked; 0 for a tool without groups.
    pub(crate) fn groups_with_all_checked(&self) -> usize {
        if !self.tool.has_groups() || self.rows().first().is_some_and(crate::data::Row::is_reference) {
            return 0;
        }
        let (mut all, mut open, mut any) = (0, false, false);
        let mut every = true;
        for row in self.rows() {
            if row.header {
                if open && any && every {
                    all += 1;
                }
                (open, any, every) = (true, false, true);
            } else {
                any = true;
                every &= row.checked;
            }
        }
        if open && any && every {
            all += 1;
        }
        all
    }

    /// How many groups hold a checked row, for the confirmation; 0 for a tool without groups.
    pub(crate) fn groups_with_checks(&self) -> usize {
        if !self.tool.has_groups() {
            return 0;
        }
        let mut groups = 0;
        let mut counted = false;
        for row in self.rows() {
            if row.header {
                counted = false;
            } else if row.checked && !counted {
                groups += 1;
                counted = true;
            }
        }
        groups
    }

    /// OK in a confirmation. The mock changes its made-up results as the real ones would and nothing on disk; the real
    /// source removes the checked files on a worker and the rows go when it reports.
    pub(crate) fn confirm(&mut self) -> Task<Msg> {
        if self.popup == Some(Popup::References) {
            return if self.action.is_some() || self.source != DataSource::Real {
                Task::none()
            } else {
                self.choose_task(|| {
                    Msg::ReferenceFoldersChosen(backend::files::choose(
                        "Choose folders with videos that play fine",
                        true,
                        true,
                    ))
                })
            };
        }
        if self.popup == Some(Popup::CleanCache) {
            return self.clean_cache_confirm();
        }
        match self.popup {
            Some(Popup::FolderSetName(_)) => return self.scope_msg(crate::scope_ui::ScopeMsg::NameConfirm),
            Some(Popup::DeleteFolderSet) => return self.scope_msg(crate::scope_ui::ScopeMsg::DeleteConfirm),
            Some(Popup::DeletePreset) => {
                return self.preset_list_msg(crate::preset_list::PresetListMsg::DeleteConfirm);
            }
            _ => {}
        }
        let Some(popup) = self.popup.take() else {
            return Task::none();
        };
        if let Popup::RenameFile(row) = popup {
            return self.finish_rename(row);
        }
        if let Popup::ManualPath(included) = popup {
            let path = std::mem::take(&mut self.manual_draft);
            let paths = path
                .lines()
                .map(str::trim)
                .filter(|line| !line.is_empty())
                .map(str::to_owned)
                .collect();
            self.paths_chosen(included, Ok(paths));
            return Task::none();
        }
        if self.source == DataSource::Real {
            return self.confirm_real(popup);
        }
        let (grouped, checked) = (self.tool.has_groups(), self.checked());
        let gone = popup.changes_files();
        if gone && let Some(rows) = self.rows_mut() {
            selection::remove(rows, |row| row.checked, grouped);
        }
        self.nav = crate::widgets::navigation::Navigation::default();
        let done = match popup {
            Popup::Trash => format!("Moved to trash {checked} items"),
            Popup::Move => {
                let copy = self.settings.is_on(Switch::Dialog(DialogOption::Copy));
                format!(
                    "{} {checked} items to {MOVE_TARGET}",
                    if copy { "Copied" } else { "Moved" }
                )
            }
            Popup::Save => "Saved results to 3 files".to_owned(),
            Popup::Hardlink => format!("Created hardlinks for {checked} items"),
            Popup::Softlink => format!("Created softlinks for {checked} items"),
            Popup::Rename => format!("Renamed {checked} items"),
            Popup::Clean => format!("Removed EXIF data from {checked} items"),
            Popup::Optimize => format!("Re-encoded {checked} videos"),
            Popup::Repair => format!("Repaired {checked} files"),
            _ => format!("Deleted {checked} items"),
        };
        self.messages.push(format!("{done} (mock: nothing on disk changed)"));
        Task::none()
    }

    pub(crate) fn confirm_real(&mut self, popup: Popup) -> Task<Msg> {
        let removal = match popup {
            Popup::Delete => Removal::Permanent,
            Popup::Trash => Removal::Trash,
            Popup::Hardlink => return self.rework(Rework::Hardlink),
            Popup::Softlink => return self.rework(Rework::Softlink),
            Popup::Rename if self.tool == crate::data::Tool::BadNames => return self.rework(Rework::FixName),
            Popup::Rename => return self.rework(Rework::FixExtension),
            Popup::Move => return self.relocate(),
            Popup::Save => return self.save_results(),
            Popup::Optimize if self.settings.pick(Combo::OptimizerMode, [true, false]) == Some(true) => {
                let reencode = self
                    .settings
                    .is_on(Switch::Dialog(DialogOption::CropReencode))
                    .then(|| {
                        let codec = self
                            .settings
                            .pick(
                                Combo::VideoCodec,
                                [VideoCodec::H265, VideoCodec::H264, VideoCodec::Vp9, VideoCodec::Av1],
                            )
                            .unwrap_or(VideoCodec::H265);
                        (codec, self.settings.number(TextField::VideoQuality).unwrap_or(23))
                    });
                return self.rework(Rework::Crop {
                    overwrite: self.settings.is_on(Switch::Dialog(DialogOption::OptimizeOverwrite)),
                    reencode,
                });
            }
            Popup::Optimize => {
                let on = |option| self.settings.is_on(Switch::Dialog(option));
                let codec = self
                    .settings
                    .pick(
                        Combo::VideoCodec,
                        [VideoCodec::H265, VideoCodec::H264, VideoCodec::Vp9, VideoCodec::Av1],
                    )
                    .unwrap_or(VideoCodec::H265);
                return self.rework(Rework::Optimize(backend::files::Encoding {
                    fail_if_bigger: on(DialogOption::FailIfBigger),
                    overwrite: on(DialogOption::OptimizeOverwrite),
                    limit_size: on(DialogOption::LimitSize),
                    limit_fps: on(DialogOption::LimitFps),
                    codec,
                    quality: self.settings.number(TextField::VideoQuality).unwrap_or(23),
                    noise_reduction: if self
                        .settings
                        .pick(Combo::NoiseReduction, [false, true])
                        .unwrap_or(false)
                    {
                        NoiseReductionMethod::Hqdn3d
                    } else {
                        NoiseReductionMethod::None
                    },
                    noise_strength: self.settings.number(TextField::NoiseStrength).unwrap_or(5),
                    max_size: (
                        self.settings.number(TextField::OptimizeMaxWidth).unwrap_or(1920),
                        self.settings.number(TextField::OptimizeMaxHeight).unwrap_or(1920),
                    ),
                    max_fps: self.settings.number(TextField::OptimizeMaxFps).unwrap_or(60),
                }));
            }
            Popup::Repair => {
                let settings = &self.settings;
                let text = |field| Some(settings.text(field).trim().to_owned()).filter(|text| !text.is_empty());
                return self.rework(Rework::Repair(backend::files::RepairPlan {
                    reference: text(TextField::RepairReference),
                    output_dir: text(TextField::RepairOutputDir),
                    replace_original: settings.is_on(Switch::Dialog(DialogOption::RepairReplaceOriginal)),
                }));
            }
            Popup::Clean => {
                return self.rework(Rework::CleanExif {
                    overwrite: self.settings.is_on(Switch::Dialog(DialogOption::CleanOverwrite)),
                });
            }
            other => {
                self.messages.push(format!(
                    "{other:?}: not available in this port yet, nothing was changed"
                ));
                return Task::none();
            }
        };
        let tool = self.tool;
        let planned = (tool == crate::data::Tool::FileSearch)
            .then(|| self.file_search_removal_plan())
            .flatten();
        let paths: Vec<String> = match planned {
            Some((top_level, _)) => {
                let paths = top_level.iter().map(|(path, _)| path.clone()).collect();
                self.file_search.pending = top_level;
                paths
            }
            None => self
                .rows()
                .iter()
                .filter(|row| row.checked && !row.header)
                .map(|row| selection::full_path(tool, row))
                .collect(),
        };
        if paths.is_empty() {
            self.messages.push(crate::widgets::i18n::fl(
                "rust_no_files_deleted",
                &[],
                "No files or folders selected for deletion".to_owned(),
            ));
            return Task::none();
        }
        let folders = if tool == crate::data::Tool::FileSearch {
            backend::files::Folders::Whole
        } else {
            backend::files::Folders::OnlyEmpty
        };
        self.run_action(ToolStage::DeletingFiles, paths.len(), move |run| {
            Msg::ActionDone(removal, backend::files::remove(paths, removal, folders, &run))
        })
    }

    /// Links the checked files of each group to its first unchecked one, or fixes the extensions of the checked ones.
    pub(crate) fn rework(&mut self, rework: Rework) -> Task<Msg> {
        let tool = self.tool;
        let checked = |row: &&crate::data::Row| row.checked && !row.header;
        let rows = self.rows();
        if let Rework::Optimize(encoding) = rework.clone() {
            let codec = selection::column(tool, crate::data::Column::Codec);
            let files: Vec<(String, String)> = rows
                .iter()
                .filter(checked)
                .map(|row| {
                    (
                        selection::full_path(tool, row),
                        selection::value(row, codec).into_owned(),
                    )
                })
                .collect();
            if files.is_empty() {
                self.messages.push(crate::widgets::i18n::fl(
                    "rust_no_videos_optimized",
                    &[],
                    "No videos selected for optimization".to_owned(),
                ));
                return Task::none();
            }
            return self.run_action(ToolStage::OptimizingVideos, files.len(), move |run| {
                Msg::ReworkDone(rework, backend::files::optimize(files, encoding, &run))
            });
        }
        if let Rework::Crop { overwrite, reencode } = rework {
            let codec = selection::column(tool, crate::data::Column::Codec);
            let jobs: Vec<backend::files::CropJob> = rows
                .iter()
                .filter(checked)
                .filter_map(|row| {
                    row.crop().map(|crop| {
                        (
                            selection::full_path(tool, row),
                            selection::value(row, codec).into_owned(),
                            crop,
                        )
                    })
                })
                .collect();
            if jobs.is_empty() {
                self.messages.push(crate::widgets::i18n::fl(
                    "rust_no_videos_optimized",
                    &[],
                    "No videos selected for optimization".to_owned(),
                ));
                return Task::none();
            }
            return self.run_action(ToolStage::OptimizingVideos, jobs.len(), move |run| {
                Msg::ReworkDone(rework, backend::files::crop(jobs, overwrite, reencode, &run))
            });
        }
        if let Rework::Repair(plan) = &rework {
            let files: Vec<String> = rows
                .iter()
                .filter(checked)
                .map(|row| selection::full_path(tool, row))
                .collect();
            if files.is_empty() {
                self.messages.push(crate::widgets::i18n::fl(
                    "rust_no_files_repaired",
                    &[],
                    "No files selected for repair".to_owned(),
                ));
                return Task::none();
            }
            let plan = plan.clone();
            return self.run_action(ToolStage::RepairingFiles, files.len(), move |run| {
                let outcome = backend::files::repair(files, &plan, &run);
                Msg::ReworkDone(Rework::Repair(plan), outcome)
            });
        }
        if let Rework::CleanExif { overwrite } = rework {
            let files: Vec<(String, Vec<(u16, String)>)> = rows
                .iter()
                .filter(checked)
                .map(|row| {
                    let tags = match row.hidden() {
                        crate::data::Hidden::ExifTags(tags) => tags.clone(),
                        _ => Vec::new(),
                    };
                    (selection::full_path(tool, row), tags)
                })
                .collect();
            if files.is_empty() {
                self.messages.push(crate::widgets::i18n::fl(
                    "rust_no_exif_cleaned",
                    &[],
                    "No files selected for EXIF cleaning".to_owned(),
                ));
                return Task::none();
            }
            return self.run_action(ToolStage::CleaningExif, files.len(), move |run| {
                Msg::ReworkDone(rework, backend::files::clean_exif(files, overwrite, &run))
            });
        }
        if rework == Rework::FixName {
            let new_name = selection::column(tool, crate::data::Column::NewName);
            let files: Vec<(String, String)> = rows
                .iter()
                .filter(checked)
                .map(|row| {
                    (
                        selection::full_path(tool, row),
                        selection::value(row, new_name).into_owned(),
                    )
                })
                .collect();
            if files.is_empty() {
                self.messages.push(crate::widgets::i18n::fl(
                    "rust_no_files_renamed",
                    &[],
                    "No files or folders selected for renaming".to_owned(),
                ));
                return Task::none();
            }
            return self.run_action(ToolStage::RenamingFiles, files.len(), move |run| {
                Msg::ReworkDone(rework, backend::files::rename_to(files, &run))
            });
        }
        if rework == Rework::FixExtension {
            let files: Vec<(String, String)> = rows
                .iter()
                .filter(checked)
                .map(|row| {
                    let proper = match row.hidden() {
                        crate::data::Hidden::ProperExtension(extension) => extension.clone(),
                        _ => String::new(),
                    };
                    (selection::full_path(tool, row), proper)
                })
                .collect();
            if files.is_empty() {
                return Task::none();
            }
            return self.run_action(ToolStage::RenamingFiles, files.len(), move |run| {
                Msg::ReworkDone(rework, backend::files::fix_extensions(files, &run))
            });
        }
        let pairs = link_pairs(tool, rows);
        if pairs.is_empty() {
            let (key, english) = if rework == Rework::Softlink {
                ("rust_no_files_symlinked", "No files or folders selected for symlinking")
            } else {
                (
                    "rust_no_files_hardlinked",
                    "No files or folders selected for hardlinking",
                )
            };
            self.messages
                .push(crate::widgets::i18n::fl(key, &[], english.to_owned()));
            return Task::none();
        }
        self.run_action(link_stage(&rework), pairs.len(), move |run| {
            Msg::ReworkDone(rework.clone(), backend::files::link(pairs, &rework, &run))
        })
    }

    pub(crate) fn save_results(&mut self) -> Task<Msg> {
        if self.source == crate::DataSource::Mock {
            self.messages
                .push("The file chooser is not available in the mock".to_owned());
            return Task::none();
        }
        if self.savers.contains_key(&self.tool) {
            return self.choose_task(|| {
                Msg::SaveChosen(
                    backend::files::choose("Choose the folder for the results", true, false)
                        .map(|mut chosen| chosen.pop()),
                )
            });
        }
        let columns: Vec<&str> = self.tool.columns().iter().map(|(column, _)| column.as_str()).collect();
        let name = format!("results_{}", self.tool.key());
        let outcome = std::env::current_dir()
            .map_err(|error| error.to_string())
            .and_then(|directory| backend::files::save_results(&directory, &name, &columns, self.rows()));
        match outcome {
            Ok(files) => {
                let names: Vec<String> = files.iter().map(|path| path.display().to_string()).collect();
                self.messages.push(format!("Saved results to {}", names.join(", ")));
            }
            Err(error) => self.messages.push(error),
        }
        Task::none()
    }

    /// Writes the files of the core into the folder the chooser returned.
    pub(crate) fn save_into(&mut self, chosen: Result<Option<String>, String>) -> Task<Msg> {
        let Some(saver) = self.savers.get(&self.tool).cloned() else {
            return Task::none();
        };
        match chosen {
            Ok(Some(folder)) => Task::run(move || {
                Msg::Saved(
                    saver
                        .save(&folder)
                        .map(|()| Some(folder.clone()))
                        .map_err(|error| format!("Failed to save results to folder \"{folder}\", reason {error}")),
                )
            }),
            Ok(None) => Task::none(),
            Err(error) => {
                self.messages.push(error);
                Task::none()
            }
        }
    }

    pub(crate) fn relocate(&mut self) -> Task<Msg> {
        let tool = self.tool;
        let paths: Vec<String> = self
            .rows()
            .iter()
            .filter(|row| row.checked && !row.header)
            .map(|row| selection::full_path(tool, row))
            .collect();
        if paths.is_empty() {
            self.messages.push(crate::widgets::i18n::fl(
                "rust_no_files_moved",
                &[],
                "No files or folders selected for moving".to_owned(),
            ));
            return Task::none();
        }
        let option = |option| self.settings.is_on(Switch::Dialog(option));
        let placement = backend::files::Placement {
            copy: option(DialogOption::Copy),
            preserve_folders: option(DialogOption::PreserveFolders),
            rename_on_conflict: option(DialogOption::RenameOnConflict),
        };
        let rework = if placement.copy { Rework::Copy } else { Rework::Move };
        let Some(target) = self.move_target.take() else {
            return Task::none();
        };
        self.run_action(ToolStage::MovingFiles, paths.len(), move |run| {
            Msg::ReworkDone(
                rework,
                backend::files::relocate(paths, std::path::Path::new(&target), placement, &run),
            )
        })
    }

    pub(crate) fn finish_rework(&mut self, rework: &Rework, outcome: Outcome) {
        self.action = None;
        let (tool, grouped) = (self.action_tool, self.action_tool.has_groups());
        if matches!(
            rework,
            Rework::FixExtension | Rework::FixName | Rework::Move | Rework::Repair(_)
        ) {
            let done: std::collections::HashSet<&str> = outcome.done.iter().map(String::as_str).collect();
            self.rows_epoch += 1;
            if let Some(rows) = self.results.get_mut(&tool) {
                selection::remove(
                    rows,
                    |row| !row.header && done.contains(selection::full_path(tool, row).as_str()),
                    grouped,
                );
            }
            if tool == self.tool {
                self.nav = crate::widgets::navigation::Navigation::default();
            }
        }
        let (key, done_name, verb) = match rework {
            Rework::Hardlink => ("rust_hardlink_summary", "hardlinked", "Hardlinked"),
            Rework::Softlink => ("rust_symlink_summary", "symlinked", "Symlinked"),
            Rework::FixExtension | Rework::FixName => ("rust_rename_summary", "renamed", "Renamed"),
            Rework::Move => ("rust_move_summary", "moved", "Moved"),
            Rework::Copy => ("rust_move_summary", "moved", "Copied"),
            Rework::Optimize(_) | Rework::Crop { .. } => ("rust_optimize_video_summary", "optimized", "Optimized"),
            Rework::CleanExif { .. } => ("rust_clean_exif_summary", "cleaned", "Cleaned EXIF from"),
            Rework::Repair(_) => ("rust_repair_summary", "repaired", "Repaired"),
        };
        log_outcome(tool, verb, &outcome);
        let summary = summary_line(key, done_name, verb, outcome.done.len(), outcome.errors.len());
        self.set_status_with_messages(tool, summary, outcome.errors);
    }

    /// The worker removed what it could: those rows leave the list, the failures go to the messages.
    pub(crate) fn finish_removal(&mut self, removal: Removal, outcome: Outcome) -> Task<Msg> {
        self.action = None;
        let (tool, grouped) = (self.action_tool, self.action_tool.has_groups());
        let on_screen = tool == self.tool;
        let done: std::collections::HashSet<&str> = outcome.done.iter().map(String::as_str).collect();
        let is_file_search = tool == crate::data::Tool::FileSearch;
        if is_file_search {
            self.file_search_removed(&done);
        } else {
            self.rows_epoch += 1;
            if let Some(rows) = self.results.get_mut(&tool) {
                selection::remove(
                    rows,
                    |row| !row.header && done.contains(selection::full_path(tool, row).as_str()),
                    grouped,
                );
            }
        }
        if on_screen {
            self.nav = crate::widgets::navigation::Navigation::default();
        }
        let verb = match removal {
            Removal::Permanent => "Deleted",
            Removal::Trash => "Moved to trash",
        };
        log_outcome(tool, verb, &outcome);
        let summary = summary_line(
            "rust_delete_summary",
            "deleted",
            verb,
            outcome.done.len(),
            outcome.errors.len(),
        );
        self.set_status_with_messages(tool, summary, outcome.errors);
        if is_file_search { self.refilter() } else { Task::none() }
    }
}

fn log_outcome(tool: crate::data::Tool, verb: &str, outcome: &Outcome) {
    log::info!(
        "{verb} {} items in {}, failed {}",
        outcome.done.len(),
        tool.name(),
        outcome.errors.len()
    );
    for error in &outcome.errors {
        log::warn!("{error}");
    }
}

/// "Deleted 3 items, failed to remove 1 items, out of 4 items" in the chosen language, as Krokiet words it.
pub(crate) fn summary_line(key: &str, done_name: &str, verb: &str, done: usize, failed: usize) -> String {
    crate::widgets::i18n::fl(
        key,
        &[
            (done_name, done.to_string()),
            ("failed", failed.to_string()),
            ("total", (done + failed).to_string()),
        ],
        format!("{verb} {done} items, failed {failed}, out of {} items", done + failed),
    )
}

impl Popup {
    /// Whether OK changes files on disk in the real Krokiet, so an explorer must not press it there.
    pub(crate) fn changes_files(self) -> bool {
        matches!(
            self,
            Self::Delete | Self::Trash | Self::Move | Self::Rename | Self::Clean | Self::Optimize
        )
    }
}

impl Krokiet {
    /// Learns how the healthy videos of `folders` were recorded, so a broken one from the same camera needs no reference.
    pub(crate) fn collect_references(&mut self, folders: Vec<String>) -> Task<Msg> {
        if self.source != DataSource::Real {
            self.messages
                .push("Find references: nothing is read in the mock".to_owned());
            return Task::none();
        }
        let max_profiles = self
            .settings
            .number(crate::options::TextField::ReferenceProfilesLimit)
            .unwrap_or(czkawka_core::file_fixer::formats::mp4_profile_store::DEFAULT_MAX_PROFILES);
        log::info!(
            "Find references: started for {} folders, at most {max_profiles} profiles (0 means no limit)",
            folders.len()
        );
        self.reference_note.clear();
        self.popup = Some(Popup::References);
        self.run_action(ToolStage::ListingVideoReferences, folders.len(), move |run| {
            let folders: Vec<std::path::PathBuf> = folders.into_iter().map(Into::into).collect();
            Msg::ReferencesCollected(backend::files::collect_references(&folders, max_profiles, &run))
        })
    }

    pub(crate) fn finish_references(&mut self, result: Result<Option<CollectedReferences>, String>) {
        self.action = None;
        if let Ok(Some(collected)) = &result {
            self.reference_profiles = collected.stored;
        }
        self.reference_note = match result {
            Ok(Some(collected)) => {
                log::info!(
                    "Find references: finished, {} camera profiles remembered, {} dropped over the limit",
                    collected.stored,
                    collected.dropped
                );
                let done = crate::widgets::i18n::fl(
                    "rust_references_result",
                    &[("profiles", collected.stored.to_string())],
                    format!("Done, remembered camera profiles: {}", collected.stored),
                );
                if collected.dropped == 0 {
                    done
                } else {
                    format!(
                        "{done}\n{}",
                        crate::widgets::i18n::fl(
                            "rust_references_dropped",
                            &[("dropped", collected.dropped.to_string())],
                            format!(
                                "{} profiles did not fit in the limit and were not kept, raise the limit and search again",
                                collected.dropped
                            ),
                        )
                    )
                }
            }
            Ok(None) => {
                log::info!("Find references: stopped by the user");
                crate::widgets::i18n::fl("rust_references_stopped", &[], "Stopped, nothing was saved".to_owned())
            }
            Err(reason) => {
                log::error!("Find references: failed: {reason}");
                self.messages.push(format!("Find references failed: {reason}"));
                crate::widgets::i18n::fl(
                    "rust_references_failed",
                    &[("reason", reason.clone())],
                    format!("Failed: {reason}"),
                )
            }
        };
    }

    pub(crate) fn clear_references(&mut self) {
        match ProfileStore::clear() {
            Ok(()) => {
                log::info!("Find references: the remembered profiles were cleared");
                self.reference_profiles = 0;
                self.reference_note = crate::widgets::i18n::fl(
                    "rust_references_profiles_none",
                    &[],
                    "No camera profiles remembered yet".to_owned(),
                );
            }
            Err(error) => self.messages.push(error),
        }
    }
}
