//! File Search: every file and folder below the included paths as a table that the application filters.

use czkawka_core::{
    common::traits::Search,
    tools::{
        disk_usage::ContentDetection,
        file_search::{FileSearch, FileSearchParameters, entry::EntryKind},
    },
};

use super::{Context, ScanOutput, SharedTable, messages_of};
use crate::{
    data::Tool,
    options::{Combo, SubCheck, Switch},
};

pub fn file_search(context: &Context<'_>) -> ScanOutput {
    let request = context.request;
    let on = |check| request.on(Switch::Sub(Tool::FileSearch, check));
    let params = FileSearchParameters {
        ignore_excluded_items: on(SubCheck::IgnoreExcludedItems),
        ignore_excluded_directories: on(SubCheck::IgnoreExcludedFolders),
        ..FileSearchParameters::new(
            request
                .settings
                .pick(
                    Combo::FileSearchDetection,
                    [
                        ContentDetection::ExtensionOnly,
                        ContentDetection::LargeFiles,
                        ContentDetection::AllFiles,
                    ],
                )
                .unwrap_or_default(),
        )
    };
    let mut tool = FileSearch::new(params);
    request.configure(&mut tool);
    tool.search(context.stop, Some(&context.progress));
    let (critical, messages) = messages_of(&tool);
    let failed = critical.is_some();
    let stopped = czkawka_core::common::tool_data::CommonData::get_stopped_search(&tool);
    let table = tool.take_table();
    let summary = critical.unwrap_or_else(|| {
        let files = table.iter().filter(|(_, entry)| entry.kind == EntryKind::File).count();
        let size = super::cells::size(table.total_size());
        let english = format!("Found {files} files in {}, {size} in total", context.elapsed());
        context.found(
            super::flat_key(Tool::FileSearch),
            (files, None),
            Some(size),
            english,
            stopped,
        )
    });
    ScanOutput {
        rows: Vec::new(),
        summary,
        messages,
        stopped,
        failed,
        table: Some(SharedTable::new(table)),
        tree: None,
        saver: None,
    }
}
