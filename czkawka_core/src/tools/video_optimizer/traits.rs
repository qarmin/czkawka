use std::{
    io::Write,
    sync::{Arc, atomic::AtomicBool},
    time::Instant,
};

use crate::common::scope_timer::ScopeTimer;
use crossbeam_channel::Sender;
use humansize::{BINARY, format_size};

use crate::{
    common::{
        consts::VIDEO_FILES_EXTENSIONS,
        ffmpeg_utils::ensure_ffmpeg_programs_available,
        model::WorkContinueStatus,
        progress_data::ProgressData,
        tool_data::{CommonData, CommonToolData},
        traits::{AllTraits, DebugPrint, DeletingItems, FixingItems, PrintResults, Search},
    },
    tools::video_optimizer::{Info, VideoOptimizer, VideoOptimizerFixParams, VideoOptimizerParameters},
};

impl AllTraits for VideoOptimizer {}

impl DeletingItems for VideoOptimizer {
    fn delete_files(
        &mut self,
        _stop_flag: &Arc<AtomicBool>,
        _progress_sender: Option<&Sender<ProgressData>>,
    ) -> WorkContinueStatus {
        let _timer = ScopeTimer::debug("delete_files");
        unreachable!("VideoOptimizer does not support deleting files");
    }
}

impl FixingItems for VideoOptimizer {
    type FixParams = VideoOptimizerFixParams;
    fn fix_items(
        &mut self,
        stop_flag: &Arc<AtomicBool>,
        progress_sender: Option<&Sender<ProgressData>>,
        fix_params: Self::FixParams,
    ) {
        let _timer = ScopeTimer::debug("fix_items");
        self.fix_files(stop_flag, progress_sender, fix_params);
    }
}

impl DebugPrint for VideoOptimizer {
    #[expect(clippy::print_stdout)]
    fn debug_print(&self) {
        if !cfg!(debug_assertions) || cfg!(test) {
            return;
        }

        println!("### INDIVIDUAL DEBUG PRINT ###");
        println!("Info: {:?}", self.information);
        println!("Mode: {:?}", self.params);
        println!("Video transcode entries: {}", self.video_transcode_result_entries.len());
        println!("Video crop entries: {}", self.video_crop_result_entries.len());
        self.debug_print_common();
        println!("-----------------------------------------");
    }
}

impl PrintResults for VideoOptimizer {
    fn write_results<T: Write>(&self, writer: &mut T) -> std::io::Result<()> {
        self.write_base_search_paths(writer)?;

        match self.params.clone() {
            VideoOptimizerParameters::VideoTranscode(_) => {
                writeln!(writer)?;

                let total_entries = self.video_transcode_result_entries.len();
                let entries_needing_optimization = self
                    .video_transcode_result_entries
                    .iter()
                    .filter(|e| !e.codec.is_empty() && e.error.is_none())
                    .count();
                let failed_entries = self
                    .video_transcode_result_entries
                    .iter()
                    .filter(|e| e.error.is_some())
                    .count();

                writeln!(writer, "Total files found: {total_entries}")?;
                writeln!(writer, "Files needing optimization: {entries_needing_optimization}")?;
                writeln!(writer, "Failed to analyze: {failed_entries}")?;
                writeln!(writer)?;

                for entry in &self.video_transcode_result_entries {
                    if !entry.codec.is_empty() {
                        writeln!(
                            writer,
                            "\"{}\" - Codec: {} - Dimensions: {}x{} - Size: {}",
                            entry.path.to_string_lossy(),
                            entry.codec,
                            entry.width,
                            entry.height,
                            format_size(entry.size, BINARY)
                        )?;
                    }
                }
            }
            VideoOptimizerParameters::VideoCrop(_) => {
                writeln!(writer)?;

                let total_entries = self.video_crop_result_entries.len();
                let entries_with_crop_info = self
                    .video_crop_result_entries
                    .iter()
                    .filter(|e| !e.codec.is_empty() && e.error.is_none())
                    .count();
                let failed_entries = self
                    .video_crop_result_entries
                    .iter()
                    .filter(|e| e.error.is_some())
                    .count();

                writeln!(writer, "Total files found: {total_entries}")?;
                writeln!(writer, "Files with crop information: {entries_with_crop_info}")?;
                writeln!(writer, "Failed to analyze: {failed_entries}")?;
                writeln!(writer)?;

                for entry in &self.video_crop_result_entries {
                    if !entry.codec.is_empty() {
                        let (left, top, right, bottom) = entry.new_image_dimensions;
                        let new_image_dimensions =
                            format!("  Crop: left={left}, top={top}, right={right}, bottom={bottom}");
                        writeln!(
                            writer,
                            "\"{}\" - Codec: {} - Dimensions: {}x{} - Size: {}{new_image_dimensions}",
                            entry.path.to_string_lossy(),
                            entry.codec,
                            entry.width,
                            entry.height,
                            format_size(entry.size, BINARY)
                        )?;
                    }
                }
            }
        }

        Ok(())
    }

    fn save_results_to_file_as_json(&self, file_name: &str, pretty_print: bool) -> std::io::Result<()> {
        match &self.params {
            VideoOptimizerParameters::VideoTranscode(_) => self.save_results_to_file_as_json_internal(
                file_name,
                &self.video_transcode_result_entries,
                pretty_print,
            ),
            VideoOptimizerParameters::VideoCrop(_) => {
                self.save_results_to_file_as_json_internal(file_name, &self.video_crop_result_entries, pretty_print)
            }
        }
    }
}

impl Search for VideoOptimizer {
    fn search(&mut self, stop_flag: &Arc<AtomicBool>, progress_sender: Option<&Sender<ProgressData>>) {
        let _timer = ScopeTimer::info("scan_media_files");
        let start_time = Instant::now();

        let () = (|| {
            if !ensure_ffmpeg_programs_available(&mut self.common_data.text_messages) {
                return;
            }

            if self.prepare_items(Some(VIDEO_FILES_EXTENSIONS)).is_err() {
                return;
            }
            if self.scan_files(stop_flag, progress_sender) == WorkContinueStatus::Stop {
                self.common_data.stopped_search = true;
                return;
            }
            if self.check_files(stop_flag, progress_sender) == WorkContinueStatus::Stop {
                self.common_data.stopped_search = true;
            }
        })();

        self.information.scanning_time = start_time.elapsed();

        if !self.common_data.stopped_search {
            self.debug_print();
        }
    }
}

impl CommonData for VideoOptimizer {
    type Info = Info;
    type Parameters = VideoOptimizerParameters;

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
        match &self.params {
            VideoOptimizerParameters::VideoTranscode(_) => self.information.number_of_videos_to_transcode > 0,
            VideoOptimizerParameters::VideoCrop(_) => self.information.number_of_videos_to_crop > 0,
        }
    }
}
