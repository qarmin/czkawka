use std::{
    path::PathBuf,
    sync::{Arc, atomic::AtomicBool},
};

use czkawka_core::{
    common::{tool_data::CommonData, traits::Search},
    tools::{
        disk_usage::ContentDetection,
        file_search::{FileSearch, FileSearchParameters, Info, entry::EntryTable},
    },
};

use crate::scan_runner::{CommonFilters, ScanResultHandler, apply_filters, spawn_progress_forwarder};

pub(crate) fn scan_file_search<H: ScanResultHandler>(
    dirs: Vec<PathBuf>,
    accurate_categories: bool,
    filters: &CommonFilters,
    stop: &Arc<AtomicBool>,
    handler: &Arc<H>,
    scan_id: u32,
) -> (EntryTable, Info) {
    let (ptx, fwd) = spawn_progress_forwarder(Arc::clone(handler), scan_id);
    let content_detection = if accurate_categories {
        ContentDetection::LargeFiles
    } else {
        ContentDetection::ExtensionOnly
    };
    let params = FileSearchParameters {
        ignore_excluded_items: false,
        ..FileSearchParameters::new(content_detection)
    };
    let mut tool = FileSearch::new(params);
    tool.set_included_paths(dirs);
    apply_filters(&mut tool, filters);
    tool.search(stop, Some(&ptx));
    drop(ptx);
    fwd.join().expect("Failed to join progress forwarder thread");

    let info = tool.get_information();
    (tool.take_table(), info)
}
