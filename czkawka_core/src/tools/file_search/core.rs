use std::sync::{Arc, atomic::AtomicBool};

use crossbeam_channel::Sender;
use fun_time::fun_time;

use crate::{
    common::{
        model::{CheckingMethod, ToolType, WorkContinueStatus},
        progress_data::{ProgressData, ToolStage},
        progress_stop_handler::{check_if_stop_received, prepare_thread_handler_common},
        tool_data::CommonToolData,
    },
    tools::{
        disk_usage::scan::ScanContext,
        file_search::{
            FileSearch, FileSearchParameters, Info,
            entry::{EntryKind, EntryTable, NO_PARENT},
            scan::scan,
        },
    },
};

impl FileSearch {
    pub fn new(params: FileSearchParameters) -> Self {
        Self {
            common_data: CommonToolData::new(ToolType::FileSearch),
            information: Info::default(),
            table: EntryTable::default(),
            params,
        }
    }

    #[fun_time(message = "scan_file_search", level = "debug")]
    pub(crate) fn scan_file_search(
        &mut self,
        stop_flag: &Arc<AtomicBool>,
        progress_sender: Option<&Sender<ProgressData>>,
    ) -> WorkContinueStatus {
        let directories = &self.common_data.directories;
        let roots = directories
            .included_directories
            .iter()
            .chain(&directories.included_files)
            .cloned()
            .collect::<Vec<_>>();

        let progress_handler =
            prepare_thread_handler_common(progress_sender, ToolStage::CollectingFiles(CheckingMethod::None), 0, 0);
        let context = ScanContext {
            directories,
            stop_flag,
            entries_counter: progress_handler.items_counter(),
            content_detection: self.params.content_detection,
            excluded_items: &self.common_data.excluded_items,
            ignore_excluded_items: self.params.ignore_excluded_items,
            ignore_excluded_directories: self.params.ignore_excluded_directories,
        };
        let table = scan(&roots, &context, self.common_data.recursive_search);
        progress_handler.join_thread();

        self.information = count_entries(&table);
        self.table = table;

        if check_if_stop_received(stop_flag) {
            WorkContinueStatus::Stop
        } else {
            WorkContinueStatus::Continue
        }
    }
}

fn count_entries(table: &EntryTable) -> Info {
    let mut info = Info {
        total_size: table.total_size(),
        ..Info::default()
    };
    for entry in &table.entries {
        match entry.kind {
            EntryKind::File => info.number_of_files += 1,
            EntryKind::Directory if entry.parent != NO_PARENT => info.number_of_directories += 1,
            EntryKind::Inaccessible => info.number_of_inaccessible_entries += 1,
            EntryKind::Directory | EntryKind::Symlink => {}
        }
    }
    info
}
