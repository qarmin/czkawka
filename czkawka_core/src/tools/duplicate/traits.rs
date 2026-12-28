use std::{
    io::{
        prelude::*,
        {self},
    },
    sync::{Arc, atomic::AtomicBool},
    time::Instant,
};

use crate::common::scope_timer::ScopeTimer;
use crossbeam_channel::Sender;
use humansize::{BINARY, format_size};

use crate::{
    common::{
        model::{CheckingMethod, WorkContinueStatus},
        progress_data::ProgressData,
        tool_data::{CommonData, CommonToolData, DeleteItemType, DeleteMethod},
        traits::{AllTraits, DebugPrint, DeletingItems, PrintResults, Search},
    },
    tools::duplicate::{DuplicateFinder, DuplicateFinderParameters, Info},
};

impl AllTraits for DuplicateFinder {}

impl DeletingItems for DuplicateFinder {
    fn delete_files(
        &mut self,
        stop_flag: &Arc<AtomicBool>,
        progress_sender: Option<&Sender<ProgressData>>,
    ) -> WorkContinueStatus {
        let _timer = ScopeTimer::debug("delete_files");
        if self.common_data.delete_method == DeleteMethod::None {
            return WorkContinueStatus::Continue;
        }

        if self.common_data.use_reference_folders {
            if self.common_data.delete_method == DeleteMethod::HardLink {
                // For each group the referenced map already holds (original, destinations).
                // Feed this directly into HardlinkingFiles so the reference file is used as
                // the hardlink source and the non-reference duplicates are replaced.
                let hardlink_items = match self.get_params().check_method {
                    CheckingMethod::Name => self
                        .files_with_identical_names_referenced
                        .values()
                        .cloned()
                        .collect::<Vec<_>>(),
                    CheckingMethod::SizeName => self
                        .files_with_identical_size_names_referenced
                        .values()
                        .cloned()
                        .collect::<Vec<_>>(),
                    CheckingMethod::Size => self
                        .files_with_identical_size_referenced
                        .values()
                        .cloned()
                        .collect::<Vec<_>>(),
                    CheckingMethod::Hash => self
                        .files_with_identical_hashes_referenced
                        .values()
                        .flatten()
                        .cloned()
                        .collect::<Vec<_>>(),
                    _ => panic!(),
                };
                return self.delete_simple_elements_and_add_to_messages(
                    stop_flag,
                    progress_sender,
                    DeleteItemType::HardlinkingFiles(hardlink_items),
                );
            }
            // For non-HardLink methods with reference folders, delete every non-reference
            // duplicate.  The reference file is already retained as the "original", so we
            // flatten all destination lists and delete them unconditionally - bypassing the
            // "keep one" group-selection logic of delete_advanced_elements which would
            // incorrectly preserve files in single-element groups (AllExcept* modes).
            let files_to_delete: Vec<_> = match self.get_params().check_method {
                CheckingMethod::Name => self
                    .files_with_identical_names_referenced
                    .values()
                    .flat_map(|(_, files)| files.iter().cloned())
                    .collect(),
                CheckingMethod::SizeName => self
                    .files_with_identical_size_names_referenced
                    .values()
                    .flat_map(|(_, files)| files.iter().cloned())
                    .collect(),
                CheckingMethod::Size => self
                    .files_with_identical_size_referenced
                    .values()
                    .flat_map(|(_, files)| files.iter().cloned())
                    .collect(),
                CheckingMethod::Hash => self
                    .files_with_identical_hashes_referenced
                    .values()
                    .flatten()
                    .flat_map(|(_, files)| files.iter().cloned())
                    .collect(),
                _ => panic!(),
            };
            return self.delete_simple_elements_and_add_to_messages(
                stop_flag,
                progress_sender,
                DeleteItemType::DeletingFiles(files_to_delete),
            );
        }

        let files_to_delete = match self.get_params().check_method {
            CheckingMethod::Name => self.files_with_identical_names.values().cloned().collect::<Vec<_>>(),
            CheckingMethod::SizeName => self
                .files_with_identical_size_names
                .values()
                .cloned()
                .collect::<Vec<_>>(),
            CheckingMethod::Hash => self
                .files_with_identical_hashes
                .values()
                .flatten()
                .cloned()
                .collect::<Vec<_>>(),
            CheckingMethod::Size => self.files_with_identical_size.values().cloned().collect::<Vec<_>>(),
            _ => panic!(),
        };
        self.delete_advanced_elements_and_add_to_messages(stop_flag, progress_sender, files_to_delete)
    }
}

impl Search for DuplicateFinder {
    fn search(&mut self, stop_flag: &Arc<AtomicBool>, progress_sender: Option<&Sender<ProgressData>>) {
        let _timer = ScopeTimer::info("find_duplicates");
        let start_time = Instant::now();

        let () = (|| {
            if self.prepare_items(None).is_err() {
                return;
            }
            self.common_data.use_reference_folders = !self.common_data.directories.reference_directories.is_empty()
                || !self.common_data.directories.reference_files.is_empty();

            match self.get_params().check_method {
                CheckingMethod::Name => {
                    self.common_data.stopped_search =
                        self.check_files_name(stop_flag, progress_sender) == WorkContinueStatus::Stop;
                    if self.common_data.stopped_search {
                        return;
                    }
                }
                CheckingMethod::SizeName => {
                    self.common_data.stopped_search =
                        self.check_files_size_name(stop_flag, progress_sender) == WorkContinueStatus::Stop;
                    if self.common_data.stopped_search {
                        return;
                    }
                }
                CheckingMethod::Size => {
                    self.common_data.stopped_search =
                        self.check_files_size(stop_flag, progress_sender) == WorkContinueStatus::Stop;
                    if self.common_data.stopped_search {
                        return;
                    }
                }
                CheckingMethod::Hash => {
                    self.common_data.stopped_search =
                        self.check_files_size(stop_flag, progress_sender) == WorkContinueStatus::Stop;
                    if self.common_data.stopped_search {
                        return;
                    }
                    self.common_data.stopped_search =
                        self.check_files_hash(stop_flag, progress_sender) == WorkContinueStatus::Stop;
                    if self.common_data.stopped_search {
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

        self.debug_print();
    }
}

impl DebugPrint for DuplicateFinder {
    #[expect(clippy::print_stdout)]
    fn debug_print(&self) {
        if !cfg!(debug_assertions) || cfg!(test) {
            return;
        }
        println!("---------------DEBUG PRINT---------------");
        println!(
            "Number of duplicated files by size(in groups) - {} ({})",
            self.information.number_of_duplicated_files_by_size, self.information.number_of_groups_by_size
        );
        println!(
            "Number of duplicated files by hash(in groups) - {} ({})",
            self.information.number_of_duplicated_files_by_hash, self.information.number_of_groups_by_hash
        );
        println!(
            "Number of duplicated files by name(in groups) - {} ({})",
            self.information.number_of_duplicated_files_by_name, self.information.number_of_groups_by_name
        );
        println!(
            "Lost space by size - {} ({} bytes)",
            format_size(self.information.lost_space_by_size, BINARY),
            self.information.lost_space_by_size
        );
        println!(
            "Lost space by hash - {} ({} bytes)",
            format_size(self.information.lost_space_by_hash, BINARY),
            self.information.lost_space_by_hash
        );

        println!("### Other");

        println!("Files list size - {}", self.files_with_identical_size.len());
        println!("Hashed files list size - {}", self.files_with_identical_hashes.len());
        println!("Files with identical names - {}", self.files_with_identical_names.len());
        println!(
            "Files with identical size names - {}",
            self.files_with_identical_size_names.len()
        );
        println!(
            "Files with identical names referenced - {}",
            self.files_with_identical_names_referenced.len()
        );
        println!(
            "Files with identical size names referenced - {}",
            self.files_with_identical_size_names_referenced.len()
        );
        println!(
            "Files with identical size referenced - {}",
            self.files_with_identical_size_referenced.len()
        );
        println!(
            "Files with identical hashes referenced - {}",
            self.files_with_identical_hashes_referenced.len()
        );
        println!("Checking Method - {:?}", self.get_params().check_method);
        self.debug_print_common();
        println!("-----------------------------------------");
    }
}

impl PrintResults for DuplicateFinder {
    fn write_results<T: Write>(&self, writer: &mut T) -> io::Result<()> {
        self.write_base_search_paths(writer)?;

        match self.get_params().check_method {
            CheckingMethod::Name => {
                if !self.files_with_identical_names.is_empty() {
                    writeln!(
                        writer,
                        "-------------------------------------------------Files with same names-------------------------------------------------"
                    )?;
                    writeln!(
                        writer,
                        "Found {} files in {} groups with same name(may have different content)",
                        self.information.number_of_duplicated_files_by_name, self.information.number_of_groups_by_name,
                    )?;
                    for (name, vector) in self.files_with_identical_names.iter().rev() {
                        writeln!(writer, "Name - {} - {} files ", name, vector.len())?;
                        for j in vector {
                            writeln!(writer, "\"{}\"", j.path.to_string_lossy())?;
                        }
                        writeln!(writer)?;
                    }
                } else if !self.files_with_identical_names_referenced.is_empty() {
                    writeln!(
                        writer,
                        "-------------------------------------------------Files with same names in referenced folders-------------------------------------------------"
                    )?;
                    writeln!(
                        writer,
                        "Found {} files in {} groups with same name(may have different content)",
                        self.information.number_of_duplicated_files_by_name, self.information.number_of_groups_by_name,
                    )?;
                    for (name, (file_entry, vector)) in self.files_with_identical_names_referenced.iter().rev() {
                        writeln!(writer, "Name - {} - {} files ", name, vector.len())?;
                        writeln!(writer, "Reference file - \"{}\"", file_entry.path.to_string_lossy())?;
                        for j in vector {
                            writeln!(writer, "\"{}\"", j.path.to_string_lossy())?;
                        }
                        writeln!(writer)?;
                    }
                } else {
                    write!(writer, "Not found any files with same names.")?;
                }
            }
            CheckingMethod::SizeName => {
                if !self.files_with_identical_size_names.is_empty() {
                    writeln!(
                        writer,
                        "-------------------------------------------------Files with same size and names-------------------------------------------------"
                    )?;
                    writeln!(
                        writer,
                        "Found {} files in {} groups with same size and name(may have different content)",
                        self.information.number_of_duplicated_files_by_size_name,
                        self.information.number_of_groups_by_size_name,
                    )?;
                    for ((size, name), vector) in self.files_with_identical_size_names.iter().rev() {
                        writeln!(
                            writer,
                            "Name - {}, {} - {} files ",
                            name,
                            format_size(*size, BINARY),
                            vector.len()
                        )?;
                        for j in vector {
                            writeln!(writer, "\"{}\"", j.path.to_string_lossy())?;
                        }
                        writeln!(writer)?;
                    }
                } else if !self.files_with_identical_size_names_referenced.is_empty() {
                    writeln!(
                        writer,
                        "-------------------------------------------------Files with same size and names in referenced folders-------------------------------------------------"
                    )?;
                    writeln!(
                        writer,
                        "Found {} files in {} groups with same size and name(may have different content)",
                        self.information.number_of_duplicated_files_by_size_name,
                        self.information.number_of_groups_by_size_name,
                    )?;
                    for ((size, name), (file_entry, vector)) in
                        self.files_with_identical_size_names_referenced.iter().rev()
                    {
                        writeln!(
                            writer,
                            "Name - {}, {} - {} files ",
                            name,
                            format_size(*size, BINARY),
                            vector.len()
                        )?;
                        writeln!(writer, "Reference file - \"{}\"", file_entry.path.to_string_lossy())?;
                        for j in vector {
                            writeln!(writer, "\"{}\"", j.path.to_string_lossy())?;
                        }
                        writeln!(writer)?;
                    }
                } else {
                    write!(writer, "Not found any files with same size and names.")?;
                }
            }
            CheckingMethod::Size => {
                if !self.files_with_identical_size.is_empty() {
                    writeln!(
                        writer,
                        "-------------------------------------------------Files with same size-------------------------------------------------"
                    )?;
                    writeln!(
                        writer,
                        "Found {} duplicated files which in {} groups which takes {}.",
                        self.information.number_of_duplicated_files_by_size,
                        self.information.number_of_groups_by_size,
                        format_size(self.information.lost_space_by_size, BINARY)
                    )?;
                    for (size, vector) in self.files_with_identical_size.iter().rev() {
                        write!(
                            writer,
                            "\n---- Size {} ({}) - {} files \n",
                            format_size(*size, BINARY),
                            size,
                            vector.len()
                        )?;
                        for file_entry in vector {
                            writeln!(writer, "\"{}\"", file_entry.path.to_string_lossy())?;
                        }
                    }
                } else if !self.files_with_identical_size_referenced.is_empty() {
                    writeln!(
                        writer,
                        "-------------------------------------------------Files with same size in referenced folders-------------------------------------------------"
                    )?;
                    writeln!(
                        writer,
                        "Found {} duplicated files which in {} groups which takes {}.",
                        self.information.number_of_duplicated_files_by_size,
                        self.information.number_of_groups_by_size,
                        format_size(self.information.lost_space_by_size, BINARY)
                    )?;
                    for (size, (file_entry, vector)) in self.files_with_identical_size_referenced.iter().rev() {
                        writeln!(
                            writer,
                            "\n---- Size {} ({}) - {} files",
                            format_size(*size, BINARY),
                            size,
                            vector.len()
                        )?;
                        writeln!(writer, "Reference file - \"{}\"", file_entry.path.to_string_lossy())?;
                        for file_entry in vector {
                            writeln!(writer, "\"{}\"", file_entry.path.to_string_lossy())?;
                        }
                    }
                } else {
                    write!(writer, "Not found any duplicates.")?;
                }
            }
            CheckingMethod::Hash => {
                if !self.files_with_identical_hashes.is_empty() {
                    writeln!(
                        writer,
                        "-------------------------------------------------Files with same hashes-------------------------------------------------"
                    )?;
                    writeln!(
                        writer,
                        "Found {} duplicated files which in {} groups which takes {}.",
                        self.information.number_of_duplicated_files_by_hash,
                        self.information.number_of_groups_by_hash,
                        format_size(self.information.lost_space_by_hash, BINARY)
                    )?;
                    for (size, vectors_vector) in self.files_with_identical_hashes.iter().rev() {
                        for vector in vectors_vector {
                            writeln!(
                                writer,
                                "\n---- Size {} ({}) - {} files",
                                format_size(*size, BINARY),
                                size,
                                vector.len()
                            )?;
                            for file_entry in vector {
                                writeln!(writer, "\"{}\"", file_entry.path.to_string_lossy())?;
                            }
                        }
                    }
                } else if !self.files_with_identical_hashes_referenced.is_empty() {
                    writeln!(
                        writer,
                        "-------------------------------------------------Files with same hashes in referenced folders-------------------------------------------------"
                    )?;
                    writeln!(
                        writer,
                        "Found {} duplicated files which in {} groups which takes {}.",
                        self.information.number_of_duplicated_files_by_hash,
                        self.information.number_of_groups_by_hash,
                        format_size(self.information.lost_space_by_hash, BINARY)
                    )?;
                    for (size, vectors_vector) in self.files_with_identical_hashes_referenced.iter().rev() {
                        for (file_entry, vector) in vectors_vector {
                            writeln!(
                                writer,
                                "\n---- Size {} ({}) - {} files",
                                format_size(*size, BINARY),
                                size,
                                vector.len()
                            )?;
                            writeln!(writer, "Reference file - \"{}\"", file_entry.path.to_string_lossy())?;
                            for file_entry in vector {
                                writeln!(writer, "\"{}\"", file_entry.path.to_string_lossy())?;
                            }
                        }
                    }
                } else {
                    write!(writer, "Not found any duplicates.")?;
                }
            }
            _ => panic!(),
        }

        Ok(())
    }

    // TODO - check if is possible to save also data in header about size and name in SizeName mode - https://github.com/qarmin/czkawka/issues/1137
    fn save_results_to_file_as_json(&self, file_name: &str, pretty_print: bool) -> io::Result<()> {
        if self.get_use_reference() {
            match self.get_params().check_method {
                CheckingMethod::Name => self.save_results_to_file_as_json_internal(
                    file_name,
                    &self.files_with_identical_names_referenced,
                    pretty_print,
                ),
                CheckingMethod::SizeName => self.save_results_to_file_as_json_internal(
                    file_name,
                    &self
                        .files_with_identical_size_names_referenced
                        .values()
                        .collect::<Vec<_>>(),
                    pretty_print,
                ),
                CheckingMethod::Size => self.save_results_to_file_as_json_internal(
                    file_name,
                    &self.files_with_identical_size_referenced,
                    pretty_print,
                ),
                CheckingMethod::Hash => self.save_results_to_file_as_json_internal(
                    file_name,
                    &self.files_with_identical_hashes_referenced,
                    pretty_print,
                ),
                _ => panic!(),
            }
        } else {
            match self.get_params().check_method {
                CheckingMethod::Name => self.save_results_to_file_as_json_internal(
                    file_name,
                    &self.files_with_identical_names,
                    pretty_print,
                ),
                CheckingMethod::SizeName => self.save_results_to_file_as_json_internal(
                    file_name,
                    &self.files_with_identical_size_names.values().collect::<Vec<_>>(),
                    pretty_print,
                ),
                CheckingMethod::Size => {
                    self.save_results_to_file_as_json_internal(file_name, &self.files_with_identical_size, pretty_print)
                }
                CheckingMethod::Hash => self.save_results_to_file_as_json_internal(
                    file_name,
                    &self.files_with_identical_hashes,
                    pretty_print,
                ),
                _ => panic!(),
            }
        }
    }
}

impl CommonData for DuplicateFinder {
    type Info = Info;
    type Parameters = DuplicateFinderParameters;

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
        self.get_params().check_method
    }
    fn found_any_items(&self) -> bool {
        self.get_information().number_of_duplicated_files_by_hash > 0
            || self.get_information().number_of_duplicated_files_by_name > 0
            || self.get_information().number_of_duplicated_files_by_size > 0
            || self.get_information().number_of_duplicated_files_by_size_name > 0
    }
}
