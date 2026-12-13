use std::{
    io::prelude::*,
    sync::{Arc, atomic::AtomicBool},
    time::Instant,
};

use crossbeam_channel::Sender;
use fun_time::fun_time;

use crate::{
    common::{
        consts::{AUDIO_FILES_CONTENT_EXTENSIONS, AUDIO_FILES_TAGS_EXTENSIONS},
        model::{CheckingMethod, WorkContinueStatus},
        progress_data::ProgressData,
        tool_data::{CommonData, CommonToolData, DeleteItemType, DeleteMethod},
        traits::{AllTraits, DebugPrint, DeletingItems, PrintResults, Search},
    },
    flc,
    tools::same_music::{
        Info, MusicEntry, MusicSimilarity, SameMusic, SameMusicParameters, core::format_audio_duration,
    },
};

impl AllTraits for SameMusic {}

impl Search for SameMusic {
    #[fun_time(message = "find_same_music", level = "info")]
    fn search(&mut self, stop_flag: &Arc<AtomicBool>, progress_sender: Option<&Sender<ProgressData>>) {
        let start_time = Instant::now();

        let () = (|| {
            let audio_extensions = match self.params.check_type {
                CheckingMethod::AudioTags => AUDIO_FILES_TAGS_EXTENSIONS,
                CheckingMethod::AudioContent => AUDIO_FILES_CONTENT_EXTENSIONS,
                _ => unreachable!(),
            };
            if self.prepare_items(Some(audio_extensions)).is_err() {
                return;
            }
            self.common_data.use_reference_folders = !self.common_data.directories.reference_directories.is_empty()
                || !self.common_data.directories.reference_files.is_empty();
            if self.check_files(stop_flag, progress_sender) == WorkContinueStatus::Stop {
                self.common_data.stopped_search = true;
                return;
            }
            match self.params.check_type {
                CheckingMethod::AudioTags => {
                    if self.params.music_similarity == MusicSimilarity::NONE {
                        self.common_data.text_messages.critical = flc!("core_no_similarity_method_selected").into();
                        return;
                    }

                    // Comparing tags is fast, so groups are built from already read tags even after stop
                    let stopped = self.read_tags(stop_flag, progress_sender) == WorkContinueStatus::Stop;
                    self.check_for_duplicate_tags(progress_sender);
                    if stopped {
                        self.common_data.stopped_search = true;
                        return;
                    }
                }
                CheckingMethod::AudioContent => {
                    if self.read_tags(stop_flag, progress_sender) == WorkContinueStatus::Stop {
                        self.common_data.stopped_search = true;
                        return;
                    }
                    if self.calculate_fingerprint(stop_flag, progress_sender) == WorkContinueStatus::Stop {
                        self.common_data.stopped_search = true;
                        return;
                    }
                    if self.check_for_duplicate_fingerprints(stop_flag, progress_sender) == WorkContinueStatus::Stop {
                        self.common_data.stopped_search = true;
                        return;
                    }
                }
                _ => panic!(),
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

impl DebugPrint for SameMusic {
    #[expect(clippy::print_stdout)]
    fn debug_print(&self) {
        if !cfg!(debug_assertions) || cfg!(test) {
            return;
        }
        println!("---------------DEBUG PRINT---------------");
        println!("Found files music - {}", self.music_entries.len());
        println!("Found duplicated files music - {}", self.duplicated_music_entries.len());
        self.debug_print_common();
        println!("-----------------------------------------");
    }
}

impl PrintResults for SameMusic {
    fn write_results<T: Write>(&self, writer: &mut T) -> std::io::Result<()> {
        self.write_base_search_paths(writer)?;
        if !self.duplicated_music_entries.is_empty() {
            writeln!(
                writer,
                "{} music files which have similar friends\n\n.",
                self.duplicated_music_entries.len()
            )?;

            for vec_file_entry in &self.duplicated_music_entries {
                writeln!(
                    writer,
                    "Found {} music files which have similar friends",
                    vec_file_entry.len()
                )?;
                for file_entry in vec_file_entry {
                    write_music_entry(writer, file_entry)?;
                }
                writeln!(writer)?;
            }
        } else if !self.duplicated_music_entries_referenced.is_empty() {
            writeln!(
                writer,
                "{} music files which have similar friends\n\n.",
                self.duplicated_music_entries_referenced.len()
            )?;
            for (file_entry, vec_file_entry) in &self.duplicated_music_entries_referenced {
                writeln!(
                    writer,
                    "Found {} music files which have similar friends",
                    vec_file_entry.len()
                )?;
                writeln!(writer)?;
                write_music_entry(writer, file_entry)?;
                for file_entry in vec_file_entry {
                    write_music_entry(writer, file_entry)?;
                }
                writeln!(writer)?;
            }
        } else {
            write!(writer, "Not found any similar music files.")?;
        }

        Ok(())
    }

    fn save_results_to_file_as_json(&self, file_name: &str, pretty_print: bool) -> std::io::Result<()> {
        if self.get_use_reference() {
            self.save_results_to_file_as_json_internal(
                file_name,
                &self.duplicated_music_entries_referenced,
                pretty_print,
            )
        } else {
            self.save_results_to_file_as_json_internal(file_name, &self.duplicated_music_entries, pretty_print)
        }
    }
}

fn write_music_entry<T: Write>(writer: &mut T, file_entry: &MusicEntry) -> std::io::Result<()> {
    writeln!(
        writer,
        "TT: {}  -  TA: {}  -  Y: {}  -  L: {}  -  G: {}  -  B: {}  -  P: \"{}\"",
        file_entry.track_title,
        file_entry.track_artist,
        file_entry.year,
        format_audio_duration(file_entry.length),
        file_entry.genre,
        file_entry.bitrate,
        file_entry.path.to_string_lossy()
    )
}

impl CommonData for SameMusic {
    type Info = Info;
    type Parameters = SameMusicParameters;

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
        self.get_params().check_type
    }
    fn found_any_items(&self) -> bool {
        self.information.number_of_duplicates > 0
    }
}

impl DeletingItems for SameMusic {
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
                .duplicated_music_entries_referenced
                .iter()
                .flat_map(|(_, files)| files.iter().cloned())
                .collect();
            return self.delete_simple_elements_and_add_to_messages(
                stop_flag,
                progress_sender,
                DeleteItemType::DeletingFiles(files_to_delete),
            );
        }
        let files_to_delete = self.duplicated_music_entries.clone();
        self.delete_advanced_elements_and_add_to_messages(stop_flag, progress_sender, files_to_delete)
    }
}
