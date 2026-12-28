//! The tools whose result is groups of files, each group under a header row.

use czkawka_core::{
    common::{
        model::{CheckingMethod, HashType},
        split_path_compare,
        tool_data::CommonData,
        traits::{PrintResults, ResultEntry},
    },
    re_exported::{FilterType, HashAlg},
    tools::{
        duplicate::{DuplicateEntry, DuplicateFinder, DuplicateFinderParameters},
        similar_images::{
            GeometricInvariance, ImagesEntry, SimilarImages, SimilarImagesParameters, core::get_string_from_similarity,
        },
    },
};

use super::{Context, Saver, ScanOutput, cells, messages_of};
use crate::{
    data::{Column, Hidden, Row, Tool},
    options::{Combo, SubCheck, Switch, TextField, ToolOption},
};

const DEFAULT_HASH_SIZE: u8 = 16;
/// Krokiet hands this field to `czkawka_core` as it is typed (its label says KB, the engine counts bytes).
const MINIMUM_CACHE_SIZE: u64 = 256;

pub(super) fn grouped(groups: Vec<Vec<Row>>) -> Vec<Row> {
    groups
        .into_iter()
        .flat_map(|members| std::iter::once(Row::header()).chain(members))
        .collect()
}

pub(super) fn finish<T: PrintResults + Send + 'static>(
    context: &Context<'_>,
    tool: T,
    rows: Vec<Row>,
    size: Option<String>,
    summary: impl FnOnce(usize, usize) -> (usize, String),
) -> ScanOutput {
    let (critical, messages) = messages_of(&tool);
    let failed = critical.is_some();
    let stopped = tool.get_stopped_search();
    let groups = rows.iter().filter(|row| row.header).count();
    let files = rows.len() - groups;
    let kind = context.request.tool;
    let summary = critical.unwrap_or_else(|| {
        let (items, english) = summary(files, groups);
        let english = format!("{english} in {}", context.elapsed());
        let key = match (kind, &size) {
            (Tool::DuplicateFiles, None) => "rust_found_duplicate_files_no_lost_space",
            _ => super::flat_key(kind),
        };
        context.found(key, (items, Some(groups)), size, english, stopped)
    });
    ScanOutput {
        rows,
        summary,
        messages,
        stopped,
        failed,
        table: None,
        tree: None,
        saver: Some(Saver::new(tool, context.request.tool)),
    }
}

fn duplicate_row(entry: &DuplicateEntry) -> Row {
    let (directory, file) = cells::split(entry.get_path());
    cells::row(
        Tool::DuplicateFiles,
        &[
            (Column::Size, cells::size(entry.size)),
            (Column::FileName, file),
            (Column::Path, directory),
            (Column::ModificationDate, cells::date(entry.get_modified_date())),
        ],
    )
    .with_bytes(entry.size)
}

pub fn duplicates(context: &Context<'_>) -> ScanOutput {
    let request = context.request;
    let method = request
        .settings
        .pick(
            Combo::CheckMethod,
            [
                CheckingMethod::Hash,
                CheckingMethod::Size,
                CheckingMethod::Name,
                CheckingMethod::SizeName,
            ],
        )
        .unwrap_or(CheckingMethod::Hash);
    let hash = request
        .settings
        .pick(
            Combo::DuplicateHash,
            [HashType::Blake3, HashType::Crc32, HashType::Xxh3],
        )
        .unwrap_or_default();
    let params = DuplicateFinderParameters::new(
        method,
        hash,
        request.on(Switch::Tools(ToolOption::UsePrehash)),
        request
            .settings
            .number(TextField::HashMinimum)
            .unwrap_or(MINIMUM_CACHE_SIZE),
        request
            .settings
            .number(TextField::PrehashMinimum)
            .unwrap_or(MINIMUM_CACHE_SIZE),
        request.on(Switch::Sub(Tool::DuplicateFiles, SubCheck::CaseSensitive)),
    );
    let mut tool = DuplicateFinder::new(params);
    request.configure(&mut tool);
    context.search(&mut tool);
    let referenced = tool.get_use_reference_folders();
    let mut originals: Vec<(DuplicateEntry, Vec<DuplicateEntry>)> = Vec::new();
    if referenced {
        originals = match method {
            CheckingMethod::Hash => tool
                .get_files_with_identical_hashes_referenced()
                .values()
                .flatten()
                .cloned()
                .collect(),
            CheckingMethod::Name => tool
                .get_files_with_identical_name_referenced()
                .values()
                .cloned()
                .collect(),
            CheckingMethod::Size => tool
                .get_files_with_identical_size_referenced()
                .values()
                .cloned()
                .collect(),
            _ => tool
                .get_files_with_identical_size_names_referenced()
                .values()
                .cloned()
                .collect(),
        };
        for (_, group) in &mut originals {
            group.sort_unstable_by(|a, b| split_path_compare(a.get_path(), b.get_path()));
        }
        originals.reverse();
    }
    let mut groups: Vec<Vec<DuplicateEntry>> = match method {
        CheckingMethod::Hash => tool.get_files_sorted_by_hash().values().flatten().cloned().collect(),
        CheckingMethod::Name => tool.get_files_sorted_by_names().values().cloned().collect(),
        CheckingMethod::Size => tool.get_files_sorted_by_size().values().cloned().collect(),
        _ => tool.get_files_sorted_by_size_name().values().cloned().collect(),
    };
    for group in &mut groups {
        group.sort_unstable_by(|a, b| split_path_compare(a.get_path(), b.get_path()));
    }
    let info = tool.get_information();
    let lost = match method {
        CheckingMethod::Hash => info.lost_space_by_hash,
        CheckingMethod::Name => 0,
        _ => info.lost_space_by_size,
    };
    let rows = if referenced {
        originals
            .iter()
            .flat_map(|(original, group)| {
                std::iter::once(duplicate_row(original).into_header()).chain(group.iter().map(duplicate_row))
            })
            .collect()
    } else {
        grouped(
            groups
                .iter()
                .rev()
                .map(|group| group.iter().map(duplicate_row).collect())
                .collect(),
        )
    };
    let size = (lost > 0).then(|| cells::size(lost));
    finish(context, tool, rows, size.clone(), |files, groups| {
        let duplicates = if referenced {
            files
        } else {
            files.saturating_sub(groups)
        };
        let english = match &size {
            Some(size) => format!("Found {duplicates} duplicate files in {groups} groups taking {size}"),
            None => format!("Found {duplicates} duplicate files in {groups} groups"),
        };
        (duplicates, english)
    })
}

fn image_row(entry: &ImagesEntry, hash_size: u8) -> Row {
    let (directory, file) = cells::split(entry.get_path());
    let mut row = cells::row(
        Tool::SimilarImages,
        &[
            (
                Column::Similarity,
                get_string_from_similarity(entry.difference, hash_size),
            ),
            (Column::Size, cells::size(entry.size)),
            (Column::Dimensions, format!("{}x{}", entry.width, entry.height)),
            (Column::FileName, file),
            (Column::Path, directory),
            (Column::ModificationDate, cells::date(entry.get_modified_date())),
        ],
    );
    row.set_hidden(Hidden::Difference(entry.difference));
    row.with_bytes(entry.size)
}

/// The similarity limit when the setting has no number, as Krokiet's default.
const SIMILARITY: u32 = 10;

pub fn similar_images(context: &Context<'_>) -> ScanOutput {
    let request = context.request;
    let settings = &request.settings;
    let hash_size = settings
        .pick(Combo::HashSize, [8_u8, 16, 32, 64])
        .unwrap_or(DEFAULT_HASH_SIZE);
    let filter = settings
        .pick(
            Combo::ResizeAlgorithm,
            [
                FilterType::Lanczos3,
                FilterType::Gaussian,
                FilterType::CatmullRom,
                FilterType::Triangle,
                FilterType::Nearest,
            ],
        )
        .unwrap_or(FilterType::Lanczos3);
    let algorithm = settings
        .pick(
            Combo::ImageHash,
            [
                HashAlg::Mean,
                HashAlg::Gradient,
                HashAlg::Blockhash,
                HashAlg::VertGradient,
                HashAlg::DoubleGradient,
                HashAlg::Median,
            ],
        )
        .unwrap_or(HashAlg::Mean);
    let invariance = settings
        .pick(
            Combo::GeometricInvariance,
            [
                GeometricInvariance::Off,
                GeometricInvariance::MirrorFlip,
                GeometricInvariance::MirrorFlipRotate90,
            ],
        )
        .unwrap_or(GeometricInvariance::Off);
    let params = SimilarImagesParameters::new(
        settings.number(TextField::ImagesMaxDifference).unwrap_or(SIMILARITY),
        hash_size,
        algorithm,
        filter,
        request.on(Switch::Sub(Tool::SimilarImages, SubCheck::IgnoreSameSize)),
        request.on(Switch::Sub(Tool::SimilarImages, SubCheck::IgnoreSameResolution)),
        invariance,
    );
    let mut tool = SimilarImages::new(params);
    request.configure(&mut tool);
    context.search(&mut tool);
    let referenced = tool.get_use_reference();
    if referenced {
        let mut originals: Vec<(ImagesEntry, Vec<ImagesEntry>)> = tool.get_similar_images_referenced().clone();
        for (_, group) in &mut originals {
            group.sort_unstable_by_key(|entry| (entry.difference, std::cmp::Reverse(entry.size)));
        }
        originals.sort_by_key(|(_, group)| std::cmp::Reverse(group.iter().map(|entry| entry.size).sum::<u64>()));
        let rows = originals
            .iter()
            .flat_map(|(original, group)| {
                std::iter::once(image_row(original, hash_size).into_header())
                    .chain(group.iter().map(|entry| image_row(entry, hash_size)))
            })
            .collect();
        return finish(context, tool, rows, None, |files, groups| {
            (files, format!("Found {files} similar images in {groups} groups"))
        });
    }
    let mut groups: Vec<Vec<ImagesEntry>> = tool.get_similar_images().clone();
    for group in &mut groups {
        group.sort_unstable_by_key(|entry| (entry.difference, std::cmp::Reverse(entry.size)));
    }
    groups.sort_by_key(|group| std::cmp::Reverse(group.iter().map(|entry| entry.size).sum::<u64>()));
    let rows = grouped(
        groups
            .iter()
            .map(|group| group.iter().map(|entry| image_row(entry, hash_size)).collect())
            .collect(),
    );
    finish(context, tool, rows, None, |files, groups| {
        let found = files.saturating_sub(groups);
        (found, format!("Found {found} similar images in {groups} groups"))
    })
}
