use std::{
    cmp::Reverse,
    io::Write,
    sync::{Arc, atomic::AtomicBool},
    time::Instant,
};

use crossbeam_channel::Sender;
use fun_time::fun_time;
use humansize::{BINARY, format_size};
use serde::Serialize;

use crate::{
    common::{
        model::WorkContinueStatus,
        progress_data::ProgressData,
        tool_data::{CommonData, CommonToolData},
        traits::{AllTraits, DebugPrint, DeletingItems, PrintResults, Search},
    },
    tools::file_search::{FileSearch, FileSearchParameters, Info},
};

const REPORT_ENTRIES: usize = 1000;

#[derive(Debug, Serialize)]
struct ReportEntry {
    path: String,
    category: &'static str,
    size: u64,
    modified: u64,
}

impl AllTraits for FileSearch {}

impl DeletingItems for FileSearch {
    fn delete_files(
        &mut self,
        _stop_flag: &Arc<AtomicBool>,
        _progress_sender: Option<&Sender<ProgressData>>,
    ) -> WorkContinueStatus {
        WorkContinueStatus::Continue
    }
}

impl DebugPrint for FileSearch {
    #[expect(clippy::print_stdout)]
    fn debug_print(&self) {
        if !cfg!(debug_assertions) || cfg!(test) {
            return;
        }

        println!("### INDIVIDUAL DEBUG PRINT ###");
        println!("Info: {:?}", self.information);
        println!("Params: {:?}", self.params);
        self.debug_print_common();
        println!("-----------------------------------------");
    }
}

impl FileSearch {
    fn biggest_entries(&self) -> Vec<ReportEntry> {
        let mut indices = self
            .table
            .iter()
            .filter(|(_, entry)| !entry.removed)
            .map(|(index, _)| index)
            .collect::<Vec<_>>();
        indices.sort_unstable_by_key(|&index| Reverse(self.table.entries[index as usize].size));
        indices
            .into_iter()
            .take(REPORT_ENTRIES)
            .map(|index| {
                let entry = &self.table.entries[index as usize];
                ReportEntry {
                    path: self.table.path(index).to_string_lossy().into_owned(),
                    category: entry.category.name(),
                    size: entry.size,
                    modified: entry.modified,
                }
            })
            .collect()
    }
}

impl PrintResults for FileSearch {
    fn write_results<T: Write>(&self, writer: &mut T) -> std::io::Result<()> {
        self.write_base_search_paths(writer)?;

        if !self.found_any_items() {
            return writeln!(writer, "Not found any files.");
        }
        writeln!(
            writer,
            "{} files in {} directories, {} in total. The {REPORT_ENTRIES} biggest entries:\n",
            self.information.number_of_files,
            self.information.number_of_directories,
            format_size(self.information.total_size, BINARY)
        )?;
        for entry in self.biggest_entries() {
            writeln!(writer, "{:>10}  {}", format_size(entry.size, BINARY), entry.path)?;
        }
        Ok(())
    }

    fn save_results_to_file_as_json(&self, file_name: &str, pretty_print: bool) -> std::io::Result<()> {
        self.save_results_to_file_as_json_internal(file_name, &self.biggest_entries(), pretty_print)
    }
}

impl Search for FileSearch {
    #[fun_time(message = "find_file_search", level = "info")]
    fn search(&mut self, stop_flag: &Arc<AtomicBool>, progress_sender: Option<&Sender<ProgressData>>) {
        let start_time = Instant::now();

        let () = (|| {
            // Roots inside excluded paths are pruned by prepare_items, so exclusions must be dropped before it
            if self.params.ignore_excluded_directories {
                self.common_data.directories.clear_excluded_paths();
            }
            if self.prepare_items(None).is_err() {
                return;
            }
            if self.scan_file_search(stop_flag, progress_sender) == WorkContinueStatus::Stop {
                self.common_data.stopped_search = true;
            }
        })();

        self.information.scanning_time = start_time.elapsed();

        if !self.common_data.stopped_search {
            self.debug_print();
        }
    }
}

impl CommonData for FileSearch {
    type Info = Info;
    type Parameters = FileSearchParameters;

    fn get_information(&self) -> Self::Info {
        self.information.clone()
    }
    fn get_params(&self) -> Self::Parameters {
        self.params
    }
    fn get_cd(&self) -> &CommonToolData {
        &self.common_data
    }
    fn get_cd_mut(&mut self) -> &mut CommonToolData {
        &mut self.common_data
    }
    fn found_any_items(&self) -> bool {
        self.information.number_of_files > 0
    }
}
