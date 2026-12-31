//! The tools whose result is one flat list.

use std::time::Duration;

use czkawka_core::{
    common::{
        split_path_compare,
        traits::{PrintResults, ResultEntry},
    },
    tools::{
        bad_extensions::{BadExtensions, BadExtensionsParameters},
        bad_names::{BadNames, BadNamesParameters, NameIssues},
        big_file::{BigFile, BigFileParameters, SearchMode},
        broken_files::{BrokenFiles, BrokenFilesParameters, CheckedTypes},
        empty_files::{EmptyFiles, EmptyFilesParameters},
        empty_folder::EmptyFolder,
        file_repair::{AssessParameters, RepairPreset, Repairability},
        invalid_symlinks::InvalidSymlinks,
        temporary::{Temporary, TemporaryParameters},
    },
};

use super::{Context, Saver, ScanOutput, cells, messages_of};
use crate::{
    data::{Column, Hidden, Row, Tool},
    options::{Combo, SubCheck, Switch, TextField},
};

/// The summary line under the buttons.
pub(super) fn finish<T: PrintResults + Send + 'static>(
    context: &Context<'_>,
    tool: T,
    rows: Vec<Row>,
    what: &str,
    size: Option<String>,
) -> ScanOutput {
    let (critical, messages) = messages_of(&tool);
    let failed = critical.is_some();
    let stopped = tool.get_stopped_search();
    let kind = context.request.tool;
    let extra = size.as_ref().map_or_else(String::new, |size| match kind {
        Tool::BigFiles => format!(" with size {size}"),
        _ => format!(" taking {size}"),
    });
    let summary = critical.unwrap_or_else(|| {
        let english = format!("Found {} {what}{extra} in {}", rows.len(), context.elapsed());
        context.found(super::flat_key(kind), (rows.len(), None), size, english, stopped)
    });
    ScanOutput {
        rows,
        summary,
        messages,
        stopped,
        failed,
        table: None,
        tree: None,
        saver: Some(Saver::new(tool, kind)),
    }
}

fn sorted<T: ResultEntry>(mut entries: Vec<T>) -> Vec<T> {
    entries.sort_unstable_by(|a, b| split_path_compare(a.get_path(), b.get_path()));
    entries
}

fn named_row(tool: Tool, entry: &impl ResultEntry, mut cells: Vec<(Column, String)>) -> Row {
    let (directory, file) = cells::split(entry.get_path());
    cells.extend([
        (Column::Path, directory),
        (Column::FileName, file),
        (Column::ModificationDate, cells::date(entry.get_modified_date())),
    ]);
    cells::row(tool, &cells).with_bytes(entry.get_size())
}

pub fn empty_folders(context: &Context<'_>) -> ScanOutput {
    let mut tool = EmptyFolder::new();
    context.request.configure(&mut tool);
    context.search(&mut tool);
    let entries = sorted(tool.get_empty_folder_list().values().cloned().collect());
    let rows = entries
        .iter()
        .map(|entry| {
            let (directory, name) = cells::split(entry.get_path());
            cells::row(
                Tool::EmptyFolders,
                &[
                    (Column::FolderName, name),
                    (Column::Path, directory),
                    (Column::ModificationDate, cells::date(entry.get_modified_date())),
                ],
            )
        })
        .collect();
    finish(context, tool, rows, "empty folders", None)
}

pub fn empty_files(context: &Context<'_>) -> ScanOutput {
    let request = context.request;
    let non_printable = request.on(Switch::Sub(Tool::EmptyFiles, SubCheck::NonPrintable));
    let params = EmptyFilesParameters {
        search_zero_byte_content_files: request.on(Switch::Sub(Tool::EmptyFiles, SubCheck::NullBytes)) || non_printable,
        search_non_printable_content_files: non_printable,
    };
    let mut tool = EmptyFiles::new(params);
    request.configure(&mut tool);
    context.search(&mut tool);
    let entries = sorted(tool.get_empty_files().clone());
    let rows = entries
        .iter()
        .map(|entry| named_row(Tool::EmptyFiles, entry, vec![(Column::Size, cells::size(entry.size))]))
        .collect();
    finish(context, tool, rows, "empty files", None)
}

pub fn big_files(context: &Context<'_>) -> ScanOutput {
    let request = context.request;
    let mode = if request.settings.chosen_index(Combo::BigFilesMethod) == 0 {
        SearchMode::BiggestFiles
    } else {
        SearchMode::SmallestFiles
    };
    let mut tool = BigFile::new(BigFileParameters::new(
        context
            .request
            .settings
            .number(TextField::BigFilesCount)
            .unwrap_or(BIG_FILES_COUNT),
        mode,
    ));
    request.configure(&mut tool);
    context.search(&mut tool);
    let mut entries = tool.get_big_files().clone();
    match mode {
        SearchMode::BiggestFiles => entries.sort_unstable_by_key(|entry| std::cmp::Reverse(entry.size)),
        SearchMode::SmallestFiles => entries.sort_unstable_by_key(|entry| entry.size),
    }
    let total: u64 = entries.iter().map(|entry| entry.size).sum();
    let rows = entries
        .iter()
        .map(|entry| named_row(Tool::BigFiles, entry, vec![(Column::Size, cells::size(entry.size))]))
        .collect();
    finish(context, tool, rows, "big files", Some(cells::size(total)))
}

/// How many files the Big Files tool keeps, as in Krokiet's settings.
const BIG_FILES_COUNT: usize = 50;

pub fn temporary_files(context: &Context<'_>) -> ScanOutput {
    let extensions: Vec<String> = context
        .request
        .settings
        .text(TextField::TemporaryExtensions)
        .split(',')
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .map(str::to_owned)
        .collect();
    let parameters = if extensions.is_empty() {
        TemporaryParameters::default()
    } else {
        TemporaryParameters { extensions }
    };
    let mut tool = Temporary::new(parameters);
    context.request.configure(&mut tool);
    context.search(&mut tool);
    let entries = sorted(tool.get_temporary_files().clone());
    let rows = entries
        .iter()
        .map(|entry| {
            named_row(
                Tool::TemporaryFiles,
                entry,
                vec![(Column::Size, cells::size(entry.size))],
            )
        })
        .collect();
    finish(context, tool, rows, "temporary files", None)
}

pub fn invalid_symlinks(context: &Context<'_>) -> ScanOutput {
    let mut tool = InvalidSymlinks::new();
    context.request.configure(&mut tool);
    context.search(&mut tool);
    let entries = sorted(tool.get_invalid_symlinks().clone());
    let rows = entries
        .iter()
        .map(|entry| {
            let (directory, name) = cells::split(entry.get_path());
            cells::row(
                Tool::InvalidSymlinks,
                &[
                    (Column::SymlinkName, name),
                    (Column::SymlinkFolder, directory),
                    (
                        Column::DestinationPath,
                        entry.symlink_info.destination_path.to_string_lossy().into_owned(),
                    ),
                    (Column::ErrorType, entry.symlink_info.type_of_error.to_string()),
                    (Column::ModificationDate, cells::date(entry.get_modified_date())),
                ],
            )
        })
        .collect();
    finish(context, tool, rows, "invalid symlinks", None)
}

pub fn bad_extensions(context: &Context<'_>) -> ScanOutput {
    let mut tool = BadExtensions::new(BadExtensionsParameters::new());
    context.request.configure(&mut tool);
    context.search(&mut tool);
    let entries = sorted(tool.get_bad_extensions_files().clone());
    let rows = entries
        .iter()
        .map(|entry| {
            let (directory, file) = cells::split(entry.get_path());
            let mut row = cells::row(
                Tool::BadExtensions,
                &[
                    (Column::FileName, file),
                    (Column::Path, directory),
                    (Column::CurrentExtension, entry.current_extension.clone()),
                    (Column::ProperExtension, entry.proper_extensions_group.clone()),
                ],
            );
            row.set_hidden(Hidden::ProperExtension(entry.proper_extension.clone()));
            row
        })
        .collect();
    finish(context, tool, rows, "files with invalid extension", None)
}

pub fn bad_names(context: &Context<'_>) -> ScanOutput {
    let request = context.request;
    let on = |check| request.on(Switch::Sub(Tool::BadNames, check));
    let issues = NameIssues {
        uppercase_extension: on(SubCheck::UppercaseExtension),
        emoji_used: on(SubCheck::Emoji),
        space_at_start_or_end: on(SubCheck::Spaces),
        non_ascii_graphical: on(SubCheck::NonAscii),
        restricted_charset_allowed: on(SubCheck::LimitedCharset)
            .then(|| request.settings.text(TextField::BadNamesAllowed).chars().collect()),
        remove_duplicated_non_alphanumeric: on(SubCheck::DuplicatedChars),
    };
    let mut tool = BadNames::new(BadNamesParameters::new(issues));
    request.configure(&mut tool);
    context.search(&mut tool);
    let entries = sorted(tool.get_bad_names_files().clone());
    let rows = entries
        .iter()
        .map(|entry| {
            let (directory, file) = cells::split(entry.get_path());
            cells::row(
                Tool::BadNames,
                &[
                    (Column::FileName, file),
                    (Column::NewName, entry.new_name.clone()),
                    (Column::Path, directory),
                ],
            )
        })
        .collect();
    finish(context, tool, rows, "files with bad names", None)
}

pub fn broken_files(context: &Context<'_>) -> ScanOutput {
    let request = context.request;
    let checks = [
        (SubCheck::Audio, CheckedTypes::AUDIO),
        (SubCheck::Pdf, CheckedTypes::PDF),
        (SubCheck::Image, CheckedTypes::IMAGE),
        (SubCheck::Archive, CheckedTypes::ARCHIVE),
        (SubCheck::VideoProbe, CheckedTypes::VIDEO_STRUCTURE),
        (SubCheck::VideoDecode, CheckedTypes::VIDEO_FULL),
        (SubCheck::Font, CheckedTypes::FONT),
        (SubCheck::Markup, CheckedTypes::MARKUP),
    ];
    let mut types = CheckedTypes::NONE;
    for (check, flag) in checks {
        if request.on(Switch::Sub(Tool::BrokenFiles, check)) {
            types |= flag;
        }
    }
    if types == CheckedTypes::NONE {
        return ScanOutput::failed(crate::widgets::i18n::fl(
            "rust_no_file_type_selected",
            &[],
            "Cannot find broken files without any selected file type.".to_owned(),
        ));
    }
    let mut parameters = BrokenFilesParameters::new(types);
    if request.on(Switch::Sub(Tool::BrokenFiles, SubCheck::Repairable)) {
        let defaults = AssessParameters::default();
        parameters = parameters
            .with_repair_assessment(AssessParameters {
                max_file_size: request
                    .settings
                    .number::<u64>(TextField::RepairMaxSize)
                    .map_or(defaults.max_file_size, |megabytes| megabytes.saturating_mul(MEBIBYTE)),
                time_budget: request
                    .settings
                    .number::<u64>(TextField::RepairTime)
                    .map_or(defaults.time_budget, Duration::from_secs),
            })
            .with_only_repairable(request.on(Switch::Sub(Tool::BrokenFiles, SubCheck::OnlyRepairable)));
    }
    let mut tool = BrokenFiles::new(parameters);
    request.configure(&mut tool);
    context.search(&mut tool);
    let entries = sorted(tool.get_broken_files().clone());
    let rows = entries
        .iter()
        .map(|entry| {
            named_row(
                Tool::BrokenFiles,
                entry,
                vec![
                    (Column::ErrorType, entry.get_error_string()),
                    (Column::Repairable, repairability_text(entry.repairability)),
                    (Column::Size, cells::size(entry.size)),
                ],
            )
        })
        .collect();
    let total: u64 = entries.iter().map(|entry| entry.size).sum();
    finish(context, tool, rows, "broken files", Some(cells::size(total)))
}

const MEBIBYTE: u64 = 1024 * 1024;

fn repairability_text(repairability: Option<Repairability>) -> String {
    let (key, english) = match repairability {
        Some(Repairability::Repairable(RepairPreset::Safe, _)) => ("repairable_safe", "Safe"),
        Some(Repairability::Repairable(RepairPreset::Balanced, _)) => ("repairable_balanced", "Balanced"),
        Some(Repairability::Repairable(RepairPreset::Aggressive, _)) => ("repairable_aggressive", "Aggressive"),
        Some(Repairability::TimedOut) => ("repairable_timed_out", "Timeout"),
        Some(Repairability::TooLarge) => ("repairable_too_large", "Too large"),
        Some(Repairability::NotRepairable) | None => return String::new(),
    };
    crate::widgets::i18n::fl(key, &[], english.to_owned())
}
