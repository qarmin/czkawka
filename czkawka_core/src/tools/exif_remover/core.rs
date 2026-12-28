use std::{
    collections::BTreeMap,
    fs, mem, panic,
    path::Path,
    sync::{Arc, atomic::AtomicBool},
};

use crate::common::scope_timer::ScopeTimer;
use crossbeam_channel::Sender;
use log::debug;
use rayon::prelude::*;

use crate::{
    common::{
        cache::{
            CACHE_EXIF_VERSION, load_and_split_cache_generalized_by_path, save_and_connect_cache_generalized_by_path,
        },
        dir_traversal::{DirTraversalBuilder, DirTraversalResult},
        model::{ToolType, WorkContinueStatus},
        progress_data::{CacheLoadPhase, ExifRemoverStage, ProgressData, ToolStage},
        progress_stop_handler::{check_if_stop_received, prepare_thread_handler_common},
        tool_data::CommonToolData,
    },
    tools::exif_remover::{
        ExifEntry, ExifRemover, ExifRemoverParameters, ExifTagInfo, ExifTagsFixerParams, Info, exif_io,
    },
};

impl ExifRemover {
    pub fn new(params: ExifRemoverParameters) -> Self {
        Self {
            common_data: CommonToolData::new(ToolType::ExifRemover),
            information: Info::default(),
            exif_files: Vec::new(),
            files_to_check: Default::default(),
            params,
        }
    }

    pub(crate) fn find_exif_files(
        &mut self,
        stop_flag: &Arc<AtomicBool>,
        progress_sender: Option<&Sender<ProgressData>>,
    ) -> WorkContinueStatus {
        let _timer = ScopeTimer::debug("find_exif_files");
        let result = DirTraversalBuilder::new()
            .common_data(&self.common_data)
            .group_by(|_fe| ())
            .stop_flag(stop_flag)
            .progress_sender(progress_sender)
            .build()
            .run();

        match result {
            DirTraversalResult::SuccessFiles {
                grouped_file_entries,
                warnings,
            } => {
                self.files_to_check = grouped_file_entries
                    .into_values()
                    .flatten()
                    .map(|fe| {
                        let exif_entry = ExifEntry {
                            path: fe.path.clone(),
                            size: fe.size,
                            modified_date: fe.modified_date,
                            exif_tags: Vec::new(),
                            error: None,
                        };
                        (fe.path.to_string_lossy().to_string(), exif_entry)
                    })
                    .collect();

                self.common_data.text_messages.warnings.extend(warnings);
                debug!("find_exif_files - Found {} files to check.", self.files_to_check.len());

                WorkContinueStatus::Continue
            }

            DirTraversalResult::Stopped => WorkContinueStatus::Stop,
        }
    }

    fn load_cache(
        &mut self,
        _stop_flag: &Arc<AtomicBool>,
        progress_sender: Option<&Sender<ProgressData>>,
    ) -> (
        BTreeMap<String, ExifEntry>,
        BTreeMap<String, ExifEntry>,
        BTreeMap<String, ExifEntry>,
    ) {
        let _timer = ScopeTimer::debug("load_cache");
        let progress_handler = prepare_thread_handler_common(
            progress_sender,
            ToolStage::ExifRemover(ExifRemoverStage::LoadingCache(CacheLoadPhase::Loading)),
            0,
            0,
        );
        let res = load_and_split_cache_generalized_by_path(
            &get_exif_remover_cache_file(),
            mem::take(&mut self.files_to_check),
            self,
        );

        progress_handler.join_thread();
        res
    }

    fn save_to_cache(
        &mut self,
        vec_file_entry: &[ExifEntry],
        loaded_hash_map: BTreeMap<String, ExifEntry>,
        _stop_flag: &Arc<AtomicBool>,
        progress_sender: Option<&Sender<ProgressData>>,
    ) {
        let _timer = ScopeTimer::debug("save_to_cache");
        let progress_handler = prepare_thread_handler_common(
            progress_sender,
            ToolStage::ExifRemover(ExifRemoverStage::SavingCache),
            0,
            0,
        );

        save_and_connect_cache_generalized_by_path(
            &get_exif_remover_cache_file(),
            vec_file_entry,
            loaded_hash_map,
            self,
        );

        progress_handler.join_thread();
    }

    pub(crate) fn check_exif_in_files(
        &mut self,
        stop_flag: &Arc<AtomicBool>,
        progress_sender: Option<&Sender<ProgressData>>,
    ) -> WorkContinueStatus {
        let _timer = ScopeTimer::debug("check_exif_in_files");
        if self.files_to_check.is_empty() {
            return WorkContinueStatus::Continue;
        }

        let (loaded_hash_map, records_already_cached, non_cached_files_to_check) =
            self.load_cache(stop_flag, progress_sender);

        let progress_handler = prepare_thread_handler_common(
            progress_sender,
            ToolStage::ExifRemover(ExifRemoverStage::ExtractingTags),
            non_cached_files_to_check.len(),
            non_cached_files_to_check.values().map(|item| item.size).sum::<u64>(),
        );

        let non_cached_files_to_check = non_cached_files_to_check.into_iter().collect::<Vec<_>>();

        debug!("check_exif_in_files - started extracting EXIF data");
        let mut vec_file_entry: Vec<ExifEntry> = non_cached_files_to_check
            .into_par_iter()
            .map(|(_, mut file_entry)| {
                if check_if_stop_received(stop_flag) {
                    return None;
                }

                let size = file_entry.size;
                let res = extract_exif_tags(&file_entry.path);

                progress_handler.increase_items(1);
                progress_handler.increase_size(size);

                match res {
                    Ok(tags) => {
                        file_entry.exif_tags = tags
                            .into_iter()
                            .map(|(name, code, group)| ExifTagInfo { name, code, group })
                            .collect();
                    }
                    Err(e) => {
                        file_entry.error = Some(format!(
                            "Failed to extract Exif data for file \"{}\": {}",
                            file_entry.path.to_string_lossy(),
                            e
                        ));
                    }
                }

                Some(file_entry)
            })
            .while_some()
            .collect();
        debug!("check_exif_in_files - finished extracting EXIF data");

        progress_handler.join_thread();

        vec_file_entry.extend(records_already_cached.into_values());

        self.save_to_cache(&vec_file_entry, loaded_hash_map, stop_flag, progress_sender);

        // After saving to cache, remove ignored tags - because in cache we need to store full info about tags
        for entry in &mut vec_file_entry {
            if self.params.ignored_tags.is_empty() {
                continue;
            }

            entry
                .exif_tags
                .retain(|tag_item| !self.params.ignored_tags.contains(&tag_item.name));
        }

        self.exif_files = vec_file_entry
            .into_iter()
            .filter(|f| f.error.is_none() && !f.exif_tags.is_empty())
            .collect();
        self.exif_files
            .iter_mut()
            .for_each(|file| file.exif_tags.sort_unstable_by(|a, b| a.name.cmp(&b.name)));

        self.information.number_of_files_with_exif = self.exif_files.len();
        debug!(
            "Found {} files with EXIF data.",
            self.information.number_of_files_with_exif
        );

        self.files_to_check = Default::default();

        if check_if_stop_received(stop_flag) {
            WorkContinueStatus::Stop
        } else {
            WorkContinueStatus::Continue
        }
    }

    pub(crate) fn fix_files(
        &mut self,
        stop_flag: &Arc<AtomicBool>,
        _progress_sender: Option<&Sender<ProgressData>>,
        fix_params: &ExifTagsFixerParams,
    ) {
        let _timer = ScopeTimer::debug("fix_files");
        let warnings: Vec<_> = mem::take(&mut self.exif_files)
            .into_par_iter()
            .map(|entry| {
                if check_if_stop_received(stop_flag) {
                    return None;
                }

                let exif_data_to_remove: Vec<(u16, String)> = entry
                    .exif_tags
                    .iter()
                    .map(|item_tag| (item_tag.code, item_tag.group.clone()))
                    .collect();
                match clean_exif_tags(
                    &entry.path.to_string_lossy(),
                    &exif_data_to_remove,
                    fix_params.override_file,
                ) {
                    Ok(_number_removed_tags) => Some(None),
                    Err(e) => Some(Some(format!(
                        "Failed to clean EXIF tags for file \"{}\": {}",
                        entry.path.to_string_lossy(),
                        e
                    ))),
                }
            })
            .while_some()
            .flatten()
            .collect();

        self.common_data.text_messages.warnings.extend(warnings);
    }
}

pub fn clean_exif_tags(file_path: &str, tags_to_remove: &[(u16, String)], override_file: bool) -> Result<u32, String> {
    panic::catch_unwind(|| {
        let file_path = Path::new(file_path);
        let file_data = fs::read(file_path).map_err(|e| e.to_string())?;
        let (cleaned, removed) = exif_io::clean_tags(&file_data, tags_to_remove)?;
        write_cleaned_file(file_path, cleaned, override_file)?;
        Ok(removed)
    })
    .map_err(|e| format!("Panic occurred while reading EXIF: {e:?}"))?
    .map_err(|e: String| format!("Failed to remove EXIF from file {file_path} - {e}"))
}

fn write_cleaned_file(file_path: &Path, data: Vec<u8>, override_file: bool) -> Result<(), String> {
    if override_file {
        return fs::write(file_path, data).map_err(|e| e.to_string());
    }
    let extension = file_path.extension().and_then(|ext| ext.to_str()).unwrap_or("");
    let new_file_path = file_path.with_extension(format!("czkawka_cleaned_exif.{extension}"));
    fs::write(new_file_path, data).map_err(|e| e.to_string())
}

pub fn extract_exif_tags_public(path: &Path) -> Result<Vec<(u16, String)>, String> {
    let tags = extract_exif_tags(path)?;
    Ok(tags.into_iter().map(|(_, code, group)| (code, group)).collect())
}

fn extract_exif_tags(path: &Path) -> Result<Vec<(String, u16, String)>, String> {
    panic::catch_unwind(|| {
        let data = fs::read(path).map_err(|e| e.to_string())?;
        exif_io::extract_tags(&data)
    })
    .map_err(|e| {
        format!(
            "Panic occurred while reading \"{}\" - EXIF: {e:?}",
            path.to_string_lossy()
        )
    })?
}

pub fn get_exif_remover_cache_file() -> String {
    format!("cache_exif_remover_{CACHE_EXIF_VERSION}.bin")
}
