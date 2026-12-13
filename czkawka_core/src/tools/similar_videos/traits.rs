use std::{
    io::Write,
    sync::{Arc, atomic::AtomicBool},
    time::Instant,
};

use crossbeam_channel::Sender;
use fun_time::fun_time;
use humansize::{BINARY, format_size};

use crate::{
    common::{
        consts::VIDEO_FILES_EXTENSIONS,
        ffmpeg_utils::ensure_ffmpeg_programs_available,
        model::{CheckingMethod, WorkContinueStatus},
        progress_data::ProgressData,
        tool_data::{CommonData, CommonToolData, DeleteItemType, DeleteMethod},
        traits::{AllTraits, DebugPrint, DeletingItems, PrintResults, Search},
    },
    tools::similar_videos::{
        Info, SimilarVideos, SimilarVideosParameters,
        core::{format_bitrate_opt, format_duration_opt},
    },
};

impl AllTraits for SimilarVideos {}

impl Search for SimilarVideos {
    #[fun_time(message = "find_similar_videos", level = "info")]
    fn search(&mut self, stop_flag: &Arc<AtomicBool>, progress_sender: Option<&Sender<ProgressData>>) {
        let start_time = Instant::now();

        let () = (|| {
            if self.params.check_audio_content {
                // Audio fingerprint mode - no need for ffmpeg
                if self.prepare_items(Some(VIDEO_FILES_EXTENSIONS)).is_err() {
                    return;
                }
                self.common_data.use_reference_folders = !self.common_data.directories.reference_directories.is_empty()
                    || !self.common_data.directories.reference_files.is_empty();
                if self.check_for_similar_videos(stop_flag, progress_sender) == WorkContinueStatus::Stop {
                    self.common_data.stopped_search = true;
                    return;
                }
                if self.calculate_audio_fingerprints(stop_flag, progress_sender) == WorkContinueStatus::Stop {
                    self.common_data.stopped_search = true;
                    return;
                }
                if self.compare_audio_fingerprints(stop_flag, progress_sender) == WorkContinueStatus::Stop {
                    self.common_data.stopped_search = true;
                    return;
                }
                if self.create_thumbnails(progress_sender, stop_flag) == WorkContinueStatus::Stop {
                    self.common_data.stopped_search = true;
                    return;
                }
            } else {
                // Visual similarity mode (existing behaviour, requires ffmpeg)
                if !ensure_ffmpeg_programs_available(&mut self.common_data.text_messages) {
                    return;
                }

                if self.prepare_items(Some(VIDEO_FILES_EXTENSIONS)).is_err() {
                    return;
                }
                self.common_data.use_reference_folders = !self.common_data.directories.reference_directories.is_empty()
                    || !self.common_data.directories.reference_files.is_empty();
                if self.check_for_similar_videos(stop_flag, progress_sender) == WorkContinueStatus::Stop {
                    self.common_data.stopped_search = true;
                    return;
                }
                if self.sort_videos(stop_flag, progress_sender) == WorkContinueStatus::Stop {
                    self.common_data.stopped_search = true;
                    return;
                }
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

impl DeletingItems for SimilarVideos {
    #[fun_time(message = "delete_files", level = "debug")]
    fn delete_files(
        &mut self,
        stop_flag: &Arc<AtomicBool>,
        progress_sender: Option<&Sender<ProgressData>>,
    ) -> WorkContinueStatus {
        if self.get_cd().delete_method == DeleteMethod::None {
            return WorkContinueStatus::Continue;
        }
        if self.get_use_reference_folders() {
            let files_to_delete: Vec<_> = self
                .similar_referenced_vectors
                .iter()
                .flat_map(|(_, files)| files.iter().cloned())
                .collect();
            return self.delete_simple_elements_and_add_to_messages(
                stop_flag,
                progress_sender,
                DeleteItemType::DeletingFiles(files_to_delete),
            );
        }
        let files_to_delete = self.similar_vectors.clone();
        self.delete_advanced_elements_and_add_to_messages(stop_flag, progress_sender, files_to_delete)
    }
}

impl DebugPrint for SimilarVideos {
    #[expect(clippy::print_stdout)]
    fn debug_print(&self) {
        if !cfg!(debug_assertions) || cfg!(test) {
            return;
        }

        println!("---------------DEBUG PRINT---------------");
        self.debug_print_common();
        println!("-----------------------------------------");
    }
}

impl PrintResults for SimilarVideos {
    fn write_results<T: Write>(&self, writer: &mut T) -> std::io::Result<()> {
        self.write_base_search_paths(writer)?;

        fn write_video_entry<T: Write>(
            writer: &mut T,
            file_entry: &crate::tools::similar_videos::VideosEntry,
        ) -> std::io::Result<()> {
            let bitrate = format_bitrate_opt(file_entry.bitrate);
            let fps = file_entry.fps.map_or_default(|e| format!("{e:.2}"));
            let codec = file_entry.codec.clone().unwrap_or_default();
            let dimensions = if let (Some(w), Some(h)) = (file_entry.width, file_entry.height) {
                format!("{w}x{h}")
            } else {
                String::new()
            };
            let duration = format_duration_opt(file_entry.duration);

            writeln!(
                writer,
                "\"{}\" - {} - {} - {} - {} - {} - {}",
                file_entry.path.to_string_lossy(),
                format_size(file_entry.size, BINARY),
                bitrate,
                fps,
                codec,
                dimensions,
                duration
            )
        }

        if !self.similar_vectors.is_empty() {
            write!(
                writer,
                "{} videos which have similar friends\n\n",
                self.similar_vectors.len()
            )?;

            for struct_similar in &self.similar_vectors {
                writeln!(
                    writer,
                    "Found {} videos which have similar friends (path, size, bitrate, fps, codec, dimensions, duration)",
                    struct_similar.len()
                )?;
                for file_entry in struct_similar {
                    write_video_entry(writer, file_entry)?;
                }
                writeln!(writer)?;
            }
        } else if !self.similar_referenced_vectors.is_empty() {
            write!(
                writer,
                "{} videos which have similar friends (path, size, bitrate, fps, codec, dimensions, duration)\n\n",
                self.similar_referenced_vectors.len()
            )?;

            for (fe, struct_similar) in &self.similar_referenced_vectors {
                writeln!(
                    writer,
                    "Found {} videos which have similar friends",
                    struct_similar.len()
                )?;
                writeln!(writer)?;
                write_video_entry(writer, fe)?;
                for file_entry in struct_similar {
                    write_video_entry(writer, file_entry)?;
                }
                writeln!(writer)?;
            }
        } else {
            write!(writer, "Not found any similar videos.")?;
        }

        Ok(())
    }

    fn save_results_to_file_as_json(&self, file_name: &str, pretty_print: bool) -> std::io::Result<()> {
        if self.get_use_reference() {
            self.save_results_to_file_as_json_internal(file_name, &self.similar_referenced_vectors, pretty_print)
        } else {
            self.save_results_to_file_as_json_internal(file_name, &self.similar_vectors, pretty_print)
        }
    }
}

impl CommonData for SimilarVideos {
    type Info = Info;
    type Parameters = SimilarVideosParameters;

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
    fn get_check_method(&self) -> CheckingMethod {
        if self.params.check_audio_content {
            CheckingMethod::VideoAudioContent
        } else {
            CheckingMethod::None
        }
    }
    fn found_any_items(&self) -> bool {
        self.information.number_of_duplicates > 0
    }
}
