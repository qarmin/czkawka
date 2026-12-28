use std::{
    io::Write,
    sync::{Arc, atomic::AtomicBool},
    time::Instant,
};

use crate::common::scope_timer::ScopeTimer;
use crossbeam_channel::Sender;

use crate::{
    common::{
        model::WorkContinueStatus,
        progress_data::ProgressData,
        tool_data::{CommonData, CommonToolData, DeleteItemType, DeleteMethod},
        traits::{AllTraits, DebugPrint, DeletingItems, FixingItems, PrintResults, Search},
    },
    flc,
    tools::bad_names::{BadNames, BadNamesParameters, Info, NameFixerParams},
};

impl AllTraits for BadNames {}

impl Search for BadNames {
    fn search(&mut self, stop_flag: &Arc<AtomicBool>, progress_sender: Option<&Sender<ProgressData>>) {
        let _timer = ScopeTimer::info("find_bad_names");
        let start_time = Instant::now();

        let () = (|| {
            if self.params.checked_issues.is_empty() {
                self.common_data.text_messages.critical = Some(flc!("core_needs_to_set_at_least_one_bad_name_option"));
                return;
            }

            if self.prepare_items(None).is_err() {
                return;
            }

            if self.check_files(stop_flag, progress_sender) == WorkContinueStatus::Stop {
                self.common_data.stopped_search = true;
                return;
            }
            if self.look_for_bad_names_files(stop_flag, progress_sender) == WorkContinueStatus::Stop {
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

impl DebugPrint for BadNames {
    fn debug_print(&self) {
        if !cfg!(debug_assertions) || cfg!(test) {
            return;
        }
        self.debug_print_common();
    }
}

impl PrintResults for BadNames {
    fn write_results<T: Write>(&self, writer: &mut T) -> std::io::Result<()> {
        self.write_base_search_paths(writer)?;

        if self.bad_names_files.is_empty() {
            write!(writer, "Not found any files with bad names.")?;
        } else {
            writeln!(
                writer,
                "Found {} files with bad names.",
                self.information.number_of_files_with_bad_names
            )?;
            for file_entry in &self.bad_names_files {
                writeln!(
                    writer,
                    "\"{}\" -> \"{}\"",
                    file_entry.path.to_string_lossy(),
                    file_entry.new_name
                )?;
            }
        }

        Ok(())
    }

    fn save_results_to_file_as_json(&self, file_name: &str, pretty_print: bool) -> std::io::Result<()> {
        self.save_results_to_file_as_json_internal(file_name, &self.bad_names_files, pretty_print)
    }
}

impl DeletingItems for BadNames {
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
                DeleteItemType::DeletingFiles(self.bad_names_files.clone()),
            ),
            DeleteMethod::None => WorkContinueStatus::Continue,
            _ => unreachable!(),
        }
    }
}

impl FixingItems for BadNames {
    type FixParams = NameFixerParams;
    fn fix_items(
        &mut self,
        stop_flag: &Arc<AtomicBool>,
        _progress_sender: Option<&Sender<ProgressData>>,
        fix_params: Self::FixParams,
    ) {
        let _timer = ScopeTimer::debug("fix_items");
        self.fix_bad_names(fix_params, stop_flag);
    }
}

impl CommonData for BadNames {
    type Info = Info;
    type Parameters = BadNamesParameters;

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
        self.information.number_of_files_with_bad_names > 0
    }
}
