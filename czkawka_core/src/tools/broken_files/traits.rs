use std::{
    io::Write,
    sync::{Arc, atomic::AtomicBool},
    time::Instant,
};

use crate::common::scope_timer::ScopeTimer;
use crossbeam_channel::Sender;

use crate::{
    common::{
        consts::{
            AUDIO_FILES_CONTENT_EXTENSIONS, BZ2_FILES_EXTENSIONS, FONT_FILES_EXTENSIONS, GZ_FILES_EXTENSIONS,
            JSON_FILES_EXTENSIONS, PDF_FILES_EXTENSIONS, SEVENZ_FILES_EXTENSIONS, SVG_FILES_EXTENSIONS,
            TAR_FILES_EXTENSIONS, TOML_FILES_EXTENSIONS, VIDEO_FILES_EXTENSIONS, XML_FILES_EXTENSIONS,
            XZ_FILES_EXTENSIONS, YAML_FILES_EXTENSIONS, ZIP_FILES_EXTENSIONS, ZST_FILES_EXTENSIONS,
        },
        ffmpeg_utils::ensure_ffmpeg_programs_available,
        image_extensions::BROKEN_IMAGE_FILES_EXTENSIONS,
        model::WorkContinueStatus,
        progress_data::ProgressData,
        tool_data::{CommonData, CommonToolData, DeleteItemType, DeleteMethod},
        traits::{AllTraits, DebugPrint, DeletingItems, PrintResults, Search},
    },
    flc,
    tools::broken_files::{BrokenFiles, BrokenFilesParameters, CheckedTypes, Info},
};

impl AllTraits for BrokenFiles {}

impl Search for BrokenFiles {
    fn search(&mut self, stop_flag: &Arc<AtomicBool>, progress_sender: Option<&Sender<ProgressData>>) {
        let _timer = ScopeTimer::info("find_broken_files");
        let start_time = Instant::now();

        let () = (|| {
            let video_types = CheckedTypes::VIDEO_FFPROBE | CheckedTypes::VIDEO_FFMPEG;
            if self.params.checked_types.intersects(video_types)
                && !ensure_ffmpeg_programs_available(&mut self.common_data.text_messages)
            {
                return;
            }

            let simple_mappings: &[(CheckedTypes, &[&str])] = &[
                (CheckedTypes::PDF, PDF_FILES_EXTENSIONS),
                (CheckedTypes::AUDIO, AUDIO_FILES_CONTENT_EXTENSIONS),
                (CheckedTypes::IMAGE, BROKEN_IMAGE_FILES_EXTENSIONS),
            ];
            let mut extensions: Vec<&str> = simple_mappings
                .iter()
                .filter(|(checked_type, _)| self.get_params().checked_types.contains(*checked_type))
                .flat_map(|(_, exts)| exts.iter().copied())
                .collect();

            // Archive covers all supported compression/archive formats
            if self.get_params().checked_types.contains(CheckedTypes::ARCHIVE) {
                extensions.extend_from_slice(ZIP_FILES_EXTENSIONS);
                extensions.extend_from_slice(SEVENZ_FILES_EXTENSIONS);
                extensions.extend_from_slice(GZ_FILES_EXTENSIONS);
                extensions.extend_from_slice(TAR_FILES_EXTENSIONS);
                extensions.extend_from_slice(ZST_FILES_EXTENSIONS);
                extensions.extend_from_slice(BZ2_FILES_EXTENSIONS);
                extensions.extend_from_slice(XZ_FILES_EXTENSIONS);
            }

            if self.get_params().checked_types.contains(CheckedTypes::FONT) {
                extensions.extend_from_slice(FONT_FILES_EXTENSIONS);
            }

            if self.get_params().checked_types.contains(CheckedTypes::MARKUP) {
                extensions.extend_from_slice(JSON_FILES_EXTENSIONS);
                extensions.extend_from_slice(XML_FILES_EXTENSIONS);
                extensions.extend_from_slice(TOML_FILES_EXTENSIONS);
                extensions.extend_from_slice(YAML_FILES_EXTENSIONS);
                extensions.extend_from_slice(SVG_FILES_EXTENSIONS);
            }

            if self.get_params().checked_types.intersects(video_types) {
                extensions.extend_from_slice(VIDEO_FILES_EXTENSIONS);
            }

            if extensions.is_empty() {
                self.common_data.text_messages.critical = Some(flc!("core_needs_to_set_at_least_one_broken_option"));
                return;
            }

            if self.prepare_items(Some(&extensions)).is_err() {
                return;
            }
            if self.check_files(stop_flag, progress_sender) == WorkContinueStatus::Stop {
                self.common_data.stopped_search = true;
                return;
            }
            if self.look_for_broken_files(stop_flag, progress_sender) == WorkContinueStatus::Stop {
                self.common_data.stopped_search = true;
                return;
            }
            if self.delete_files(stop_flag, progress_sender) == WorkContinueStatus::Stop {
                self.common_data.stopped_search = true;
            }
        })();

        self.information.scanning_time = start_time.elapsed();

        if !self.common_data.stopped_search {
            self.debug_print();
        }
    }
}

impl DebugPrint for BrokenFiles {
    fn debug_print(&self) {
        if !cfg!(debug_assertions) || cfg!(test) {
            return;
        }
        self.debug_print_common();
    }
}

impl PrintResults for BrokenFiles {
    fn write_results<T: Write>(&self, writer: &mut T) -> std::io::Result<()> {
        self.write_base_search_paths(writer)?;

        if self.broken_files.is_empty() {
            write!(writer, "Not found any broken files.")?;
        } else {
            writeln!(
                writer,
                "Found {} broken files.",
                self.information.number_of_broken_files
            )?;
            for file_entry in &self.broken_files {
                writeln!(
                    writer,
                    "\"{}\" - {}",
                    file_entry.path.to_string_lossy(),
                    file_entry.get_error_string()
                )?;
            }
        }

        Ok(())
    }

    fn save_results_to_file_as_json(&self, file_name: &str, pretty_print: bool) -> std::io::Result<()> {
        self.save_results_to_file_as_json_internal(file_name, &self.broken_files, pretty_print)
    }
}
impl DeletingItems for BrokenFiles {
    fn delete_files(
        &mut self,
        stop_flag: &Arc<AtomicBool>,
        progress_sender: Option<&Sender<ProgressData>>,
    ) -> WorkContinueStatus {
        let _timer = ScopeTimer::debug("delete_files");
        match self.common_data.delete_method {
            DeleteMethod::Delete => self.delete_simple_elements_and_add_to_messages(
                stop_flag,
                progress_sender,
                DeleteItemType::DeletingFiles(self.broken_files.clone()),
            ),
            DeleteMethod::None => WorkContinueStatus::Continue,
            _ => unreachable!(),
        }
    }
}

impl CommonData for BrokenFiles {
    type Info = Info;
    type Parameters = BrokenFilesParameters;

    fn get_information(&self) -> Self::Info {
        self.information
    }
    fn get_params(&self) -> Self::Parameters {
        self.params.clone()
    }
    fn get_cd(&self) -> &CommonToolData {
        &self.common_data
    }
    fn get_cd_mut(&mut self) -> &mut CommonToolData {
        &mut self.common_data
    }
    fn found_any_items(&self) -> bool {
        self.information.number_of_broken_files > 0
    }
}
