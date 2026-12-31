//! What the Select and Sort popups and the context menu do to a result list, on the made-up rows. Groups are the
//! runs of rows between header rows; a tool without groups is one group.

use std::ops::Range;

use rayon::slice::ParallelSliceMut;

use crate::{
    data::{Column, Hidden, Row, Tool},
    options::{Pick, Selector},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SelectMode {
    /// Checks one file of a group by an end of a comparison, or all but that one.
    Pick(Selector, Pick),
    InvertInGroup,
    Invert,
    DeselectAll,
    SelectAll,
}

impl SelectMode {
    pub fn label(self) -> &'static str {
        match self {
            Self::Pick(selector, pick) => match (selector, pick) {
                (Selector::Size, Pick::First) => "Select the smallest size",
                (Selector::Size, Pick::Second) => "Select the biggest size",
                (Selector::Size, Pick::ExceptFirst) => "Select all except smallest size",
                (Selector::Size, Pick::ExceptSecond) => "Select all except biggest size",
                (Selector::Resolution, Pick::First) => "Select the smallest resolution",
                (Selector::Resolution, Pick::Second) => "Select the biggest resolution",
                (Selector::Resolution, Pick::ExceptFirst) => "Select all except smallest resolution",
                (Selector::Resolution, Pick::ExceptSecond) => "Select all except biggest resolution",
                (Selector::Date, Pick::First) => "Select oldest",
                (Selector::Date, Pick::Second) => "Select newest",
                (Selector::Date, Pick::ExceptFirst) => "Select all except oldest",
                (Selector::Date, Pick::ExceptSecond) => "Select all except newest",
                (Selector::Path, Pick::First) => "Select the shortest path",
                (Selector::Path, Pick::Second) => "Select the longest path",
                (Selector::Path, Pick::ExceptFirst) => "Select all except shortest path",
                (Selector::Path, Pick::ExceptSecond) => "Select all except longest path",
            },
            Self::InvertInGroup => "Invert selection in group",
            Self::Invert => "Invert selection",
            Self::DeselectAll => "Deselect all",
            Self::SelectAll => "Select all",
        }
    }

    /// What the Select popup offers for `tool`, top to bottom as Krokiet lists them: the comparisons the settings
    /// show (the resolution ones for Similar Images only) where there are groups, then the ones for any list.
    pub fn offered(tool: Tool, shown: impl Fn(Selector, Pick) -> bool) -> Vec<Self> {
        let mut modes = Vec::new();
        if tool.has_groups() {
            let selectors: &[Selector] = if tool == Tool::SimilarImages {
                &[Selector::Date, Selector::Size, Selector::Resolution, Selector::Path]
            } else {
                &[Selector::Date, Selector::Size, Selector::Path]
            };
            let mut picks = Vec::new();
            for pair in [[Pick::First, Pick::Second], [Pick::ExceptFirst, Pick::ExceptSecond]] {
                for selector in selectors {
                    picks.extend(pair.iter().map(|pick| Self::Pick(*selector, *pick)));
                }
            }
            picks.retain(|mode| matches!(mode, Self::Pick(selector, pick) if shown(*selector, *pick)));
            picks.reverse();
            modes.extend(picks);
            modes.push(Self::InvertInGroup);
        }
        modes.extend([Self::Invert, Self::DeselectAll, Self::SelectAll]);
        modes
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SortMode {
    ByFocus,
    Reverse,
    ByFullName,
}

impl SortMode {
    pub const ALL: [Self; 3] = [Self::ByFocus, Self::Reverse, Self::ByFullName];

    pub fn label(self) -> &'static str {
        match self {
            Self::ByFocus => "Sort by focus",
            Self::Reverse => "Reverse order",
            Self::ByFullName => "Sort by full name",
        }
    }
}

/// The ranges of result rows of each group.
pub(crate) fn groups(rows: &[Row]) -> Vec<Range<usize>> {
    let mut found = Vec::new();
    let mut start = None;
    for (index, row) in rows.iter().enumerate() {
        match (row.header, start) {
            (true, Some(begin)) => {
                found.push(begin..index);
                start = None;
            }
            (false, None) => start = Some(index),
            _ => {}
        }
    }
    if let Some(begin) = start {
        found.push(begin..rows.len());
    }
    found
}

pub fn column(tool: Tool, wanted: Column) -> Option<usize> {
    tool.columns().iter().position(|(column, _)| *column == wanted)
}

pub fn value(row: &Row, at: Option<usize>) -> std::borrow::Cow<'_, str> {
    at.map_or(std::borrow::Cow::Borrowed(""), |index| row.value(index))
}

/// "117.19 KiB" in bytes, for the rows that have no exact size.
fn bytes(text: &str) -> u64 {
    let mut parts = text.split_whitespace();
    let number: f64 = parts.next().and_then(|n| n.parse().ok()).unwrap_or(0.0);
    let unit = match parts.next() {
        Some("KiB") => 1024.0,
        Some("MiB") => 1024.0 * 1024.0,
        Some("GiB") => 1024.0 * 1024.0 * 1024.0,
        _ => 1.0,
    };
    (number * unit) as u64
}

/// The size of a row: the exact one of the scan, so files that differ by a few bytes are not tied by the rounded cell.
fn size_of(tool: Tool, row: &Row) -> u64 {
    match row.bytes() {
        0 => bytes(&value(row, column(tool, Column::Size))),
        exact => exact,
    }
}

pub fn full_path(tool: Tool, row: &Row) -> String {
    format!(
        "{}{}{}",
        value(row, column(tool, Column::Path)),
        std::path::MAIN_SEPARATOR,
        value(row, column(tool, Column::FileName))
    )
}

/// The index of the row `better` prefers over all others; the first of equals wins.
fn pick<K>(members: &[Row], key: impl Fn(&Row) -> K, better: impl Fn(&K, &K) -> bool) -> usize {
    let mut best: Option<(usize, K)> = None;
    for (index, row) in members.iter().enumerate() {
        let score = key(row);
        if best.as_ref().is_none_or(|(_, chosen)| better(&score, chosen)) {
            best = Some((index, score));
        }
    }
    best.map_or(0, |(index, _)| index)
}

/// Checks every row of a group but the one a "select all except" mode keeps, or changes checks as `mode` says.
pub fn select(tool: Tool, rows: &mut [Row], mode: SelectMode) {
    let path = |row: &Row| {
        (
            value(row, column(tool, Column::Path)).len(),
            value(row, column(tool, Column::FileName)).len(),
        )
    };
    let size = |row: &Row| size_of(tool, row);
    let date = |row: &Row| value(row, column(tool, Column::ModificationDate)).into_owned();
    let resolution = |row: &Row| pixels(&value(row, column(tool, Column::Dimensions)));
    for group in groups(rows) {
        let Some(members) = rows.get_mut(group) else {
            continue;
        };
        if mode == SelectMode::InvertInGroup && !members.iter().any(|row| row.checked) {
            continue;
        }
        if matches!(
            mode,
            SelectMode::Pick(Selector::Resolution, Pick::ExceptFirst | Pick::ExceptSecond)
        ) && members
            .first()
            .is_some_and(|first| members.iter().all(|row| resolution(row) == resolution(first)))
        {
            for row in members.iter_mut() {
                row.checked = false;
            }
            continue;
        }
        let (kept, only) = match mode {
            SelectMode::Pick(selector, pick) => {
                let smallest = matches!(pick, Pick::First | Pick::ExceptFirst);
                let index = match selector {
                    Selector::Size => extreme(members, size, smallest),
                    Selector::Date => extreme(members, date, smallest),
                    Selector::Resolution => extreme(members, resolution, smallest),
                    Selector::Path => extreme(members, path, smallest),
                };
                (Some(index), matches!(pick, Pick::First | Pick::Second))
            }
            _ => (None, false),
        };
        for (index, row) in members.iter_mut().enumerate() {
            row.checked = match (mode, kept) {
                (_, Some(kept)) if only => index == kept,
                (_, Some(kept)) => index != kept,
                (SelectMode::InvertInGroup | SelectMode::Invert, None) => !row.checked,
                (SelectMode::DeselectAll, None) => false,
                _ => true,
            };
        }
    }
}

/// "1920x1080" as a number of pixels.
fn pixels(text: &str) -> u64 {
    text.split_once('x')
        .and_then(|(width, height)| Some(width.trim().parse::<u64>().ok()? * height.trim().parse::<u64>().ok()?))
        .unwrap_or(0)
}

fn extreme<K: PartialOrd>(members: &[Row], key: impl Fn(&Row) -> K, smallest: bool) -> usize {
    if smallest {
        pick(members, key, |a, b| a < b)
    } else {
        pick(members, key, |a, b| a > b)
    }
}

/// Reorders the rows inside every group; group headers stay where they are.
/// A group this long is sorted on all cores: the keys of a million rows are strings made one by one.
const PARALLEL_SORT: usize = 20_000;

pub fn sort(tool: Tool, rows: &mut [Row], mode: SortMode) {
    for group in groups(rows) {
        let Some(members) = rows.get_mut(group) else {
            continue;
        };
        match mode {
            SortMode::ByFocus => members.sort_by_key(|row| !row.selected),
            SortMode::Reverse => members.reverse(),
            SortMode::ByFullName if members.len() >= PARALLEL_SORT => {
                members.par_sort_by_cached_key(|row| full_path(tool, row));
            }
            SortMode::ByFullName => members.sort_by_cached_key(|row| full_path(tool, row)),
        }
    }
}

/// What a value sorts by: a size, number, dimensions or duration by its amount, anything else as text.
fn sort_key(value: &str) -> (Option<u64>, String) {
    (numeric_key(value), value.to_owned())
}

fn numeric_key(value: &str) -> Option<u64> {
    if value.contains(':') {
        return value
            .split(':')
            .try_fold(0_u64, |total, part| Some(total * 60 + part.trim().parse::<u64>().ok()?));
    }
    if let Some((width, height)) = value.split_once('x') {
        return Some(width.trim().parse::<u64>().ok()? * height.trim().parse::<u64>().ok()?);
    }
    let mut parts = value.split_whitespace();
    let amount = parts.next()?.parse::<f64>().ok()?;
    let unit = match parts.next() {
        Some("KiB") => 1024.0,
        Some("MiB") => 1024.0 * 1024.0,
        Some("GiB") => 1024.0 * 1024.0 * 1024.0,
        Some("B") | None => 1.0,
        Some(_) => return None,
    };
    Some((amount * unit) as u64)
}

fn column_at(tool: Tool, index: usize) -> Option<Column> {
    tool.columns().get(index).map(|(column, _)| *column)
}

/// Sorts each group by column `index` of the table (0 is the checkbox column), descending first as Krokiet does.
pub fn sort_by_column(tool: Tool, rows: &mut [Row], index: usize, descending: bool) {
    let by_difference = index
        .checked_sub(1)
        .is_some_and(|column| column_at(tool, column) == Some(Column::Similarity));
    for group in groups(rows) {
        let Some(members) = rows.get_mut(group) else {
            continue;
        };
        match index.checked_sub(1) {
            None => members.sort_by_key(|row| row.checked),
            Some(_) if by_difference => members.sort_by_cached_key(|row| match row.hidden() {
                Hidden::Difference(difference) => (Some(u64::from(*difference)), String::new()),
                _ => (None, String::new()),
            }),
            Some(column) if column_at(tool, column) == Some(Column::Size) => {
                members.sort_by_cached_key(|row| size_of(tool, row));
            }
            Some(column) if members.len() >= PARALLEL_SORT => {
                members.par_sort_by_cached_key(|row| sort_key(&row.value(column)));
            }
            Some(column) => members.sort_by_cached_key(|row| sort_key(&row.value(column))),
        }
        if descending {
            members.reverse();
        }
    }
}

/// Removes the given rows, then group headers left with fewer than two results under them.
pub fn remove(rows: &mut Vec<Row>, gone: impl Fn(&Row) -> bool, grouped: bool) {
    rows.retain(|row| row.header || !gone(row));
    if grouped {
        let mut result = Vec::with_capacity(rows.len());
        for group in groups(rows) {
            let reference = group
                .start
                .checked_sub(1)
                .and_then(|at| rows.get(at))
                .filter(|row| row.is_reference());
            match reference {
                Some(original) => result.push(original.clone()),
                None if group.len() >= 2 => result.push(Row::header()),
                None => continue,
            }
            result.extend(rows.get(group).unwrap_or_default().iter().cloned());
        }
        *rows = result;
    }
}

/// Whether `path` is the folder itself, or inside it when `recursive`.
pub(crate) fn in_folder(path: &str, folder: &str, recursive: bool) -> bool {
    path == folder
        || (recursive
            && path
                .strip_prefix(folder)
                .is_some_and(|rest| rest.starts_with(std::path::MAIN_SEPARATOR)))
}

/// Removes the rows of a folder, never those of a reference group.
pub(crate) fn remove_in_folder(
    rows: &mut Vec<Row>,
    path_of: impl Fn(&Row) -> String,
    folder: &str,
    recursive: bool,
    grouped: bool,
) {
    let mut reference = false;
    let doomed: Vec<bool> = rows
        .iter()
        .map(|row| {
            if row.header {
                reference = row.is_reference();
                false
            } else {
                !reference && in_folder(&path_of(row), folder, recursive)
            }
        })
        .collect();
    let mut flags = doomed.iter();
    rows.retain(|_| !flags.next().copied().unwrap_or(false));
    remove(rows, |_| false, grouped);
}

/// Checks the rows of a folder; in a group that would end up fully checked one row stays unchecked.
pub(crate) fn select_in_folder(
    rows: &mut [Row],
    path_of: impl Fn(&Row) -> String,
    folder: &str,
    recursive: bool,
    grouped: bool,
) {
    let matches = |row: &Row| !row.header && in_folder(&path_of(row), folder, recursive);
    if !grouped {
        for row in rows.iter_mut().filter(|row| matches(row)) {
            row.checked = true;
        }
        return;
    }
    for group in groups(rows) {
        let reference = group
            .start
            .checked_sub(1)
            .and_then(|at| rows.get(at))
            .is_some_and(Row::is_reference);
        let Some(members) = rows.get(group.clone()) else {
            continue;
        };
        let pending: Vec<usize> = members
            .iter()
            .enumerate()
            .filter(|(_, row)| matches(row) && !row.checked)
            .map(|(offset, _)| group.start + offset)
            .collect();
        let checked_now = members.iter().filter(|row| row.checked).count();
        let fills_group = !reference && checked_now < members.len() && checked_now + pending.len() == members.len();
        let spare = usize::from(fills_group);
        for &index in pending.iter().take(pending.len().saturating_sub(spare)) {
            if let Some(row) = rows.get_mut(index) {
                row.checked = true;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    fn file(path: &str) -> Row {
        Row::from_values(vec![path.to_owned()])
    }

    fn first_value(row: &Row) -> String {
        row.value(0).into_owned()
    }

    #[test]
    fn numeric_keys_order_dimensions_durations_and_sizes() {
        let sorted = |mut values: Vec<&'static str>| {
            values.sort_by_cached_key(|value| sort_key(value));
            values
        };
        assert_eq!(sorted(vec!["1:00:00", "10:05", "02:00"]), ["02:00", "10:05", "1:00:00"]);
        assert_eq!(sorted(vec!["2000x1000", "800x600"]), ["800x600", "2000x1000"]);
        assert_eq!(sorted(vec!["5 MiB", "900 KiB"]), ["900 KiB", "5 MiB"]);
        assert_eq!(sorted(vec!["box", "10"]), ["box", "10"]);
    }

    #[test]
    fn invert_in_group_skips_groups_without_a_checked_row() {
        let mut rows = vec![
            Row::header(),
            file("/a"),
            file("/b"),
            Row::header(),
            file("/c"),
            file("/d"),
        ];
        rows[1].checked = true;
        select(Tool::DuplicateFiles, &mut rows, SelectMode::InvertInGroup);
        let checked: Vec<bool> = rows.iter().map(|row| row.checked).collect();
        assert_eq!(checked, [false, false, true, false, false, false]);
    }

    #[test]
    fn folder_matching_respects_separators() {
        assert!(in_folder("/a/b", "/a/b", false));
        assert!(!in_folder("/a/bc", "/a/b", true));
        let inside = format!("/a/b{}c", std::path::MAIN_SEPARATOR);
        assert!(!in_folder(&inside, "/a/b", false));
        assert!(in_folder(&inside, "/a/b", true));
    }

    #[test]
    fn selecting_a_folder_leaves_one_row_unchecked_and_removing_keeps_references() {
        let mut rows = vec![
            Row::header(),
            file("/a"),
            file("/a"),
            Row::header(),
            file("/a"),
            file("/b"),
        ];
        select_in_folder(&mut rows, first_value, "/a", false, true);
        let checked: Vec<bool> = rows.iter().map(|row| row.checked).collect();
        assert_eq!(checked, [false, true, false, false, true, false]);

        let mut rows = vec![file("/orig").into_header(), file("/a"), file("/a")];
        remove_in_folder(&mut rows, first_value, "/a", false, true);
        assert_eq!(rows.len(), 3, "a reference group is untouched");

        let mut rows = vec![
            Row::header(),
            file("/a"),
            file("/a"),
            Row::header(),
            file("/a"),
            file("/b"),
        ];
        remove_in_folder(&mut rows, first_value, "/a", false, true);
        assert!(
            rows.is_empty(),
            "the second group left with one file is dropped, the first emptied"
        );
    }

    use super::*;
    use crate::data::results;

    #[test]
    fn selecting_keeps_one_file_per_group_and_removing_drops_lone_groups() {
        let mut rows = results(Tool::DuplicateFiles);
        select(
            Tool::DuplicateFiles,
            &mut rows,
            SelectMode::Pick(Selector::Path, Pick::ExceptFirst),
        );
        assert_eq!(
            rows.iter().filter(|row| row.checked).count(),
            5,
            "8 files in 3 groups, one kept in each"
        );
        assert!(
            !rows[3].checked,
            "Projects/report.pdf has the shortest path of the first group"
        );
        remove(&mut rows, |row| row.checked, true);
        assert!(rows.is_empty(), "every group is down to one file, so no group is left");

        let mut rows = results(Tool::DuplicateFiles);
        select(Tool::DuplicateFiles, &mut rows, SelectMode::SelectAll);
        select(Tool::DuplicateFiles, &mut rows, SelectMode::InvertInGroup);
        assert_eq!(rows.iter().filter(|row| row.checked).count(), 0);
        sort(Tool::DuplicateFiles, &mut rows, SortMode::Reverse);
        assert_eq!(rows[1].value(1), "report.pdf");
        assert_eq!(
            rows[3].value(1),
            "report.pdf",
            "the group's rows reversed, the header still first"
        );
    }

    #[test]
    fn removing_keeps_the_original_of_a_reference_group_even_with_one_file_left() {
        let original = Row::of(&["1 KiB", "o.bin", "/ref", "d"]).into_header();
        let mut rows = vec![
            original.clone(),
            Row::of(&["1 KiB", "a.bin", "/x", "d"]),
            Row::of(&["1 KiB", "b.bin", "/x", "d"]),
            Row::header(),
            Row::of(&["2 KiB", "c.bin", "/x", "d"]),
            Row::of(&["2 KiB", "d.bin", "/x", "d"]),
        ];
        rows[2].checked = true;
        rows[4].checked = true;
        remove(&mut rows, |row| row.checked, true);
        assert_eq!(rows.len(), 2, "{rows:?}");
        assert_eq!(rows[0], original);
        assert_eq!(rows[1].value(1), "a.bin");
    }

    #[test]
    fn except_biggest_resolution_leaves_nothing_selected_when_every_file_has_the_same_resolution() {
        let tool = Tool::SimilarImages;
        let mut rows = vec![Row::header()];
        for name in ["a", "b", "c"] {
            rows.push(cells_of(tool, name, "1 KiB", "1920x1080"));
        }
        select(
            tool,
            &mut rows,
            SelectMode::Pick(Selector::Resolution, Pick::ExceptSecond),
        );
        let checked: Vec<bool> = rows.iter().map(|row| row.checked).collect();
        assert_eq!(
            checked,
            [false, false, false, false],
            "with no resolution smaller than the biggest, none should be selected"
        );
    }

    #[test]
    fn except_smallest_resolution_leaves_nothing_selected_when_every_file_has_the_same_resolution() {
        let tool = Tool::SimilarImages;
        let mut rows = vec![Row::header()];
        for name in ["a", "b", "c"] {
            rows.push(cells_of(tool, name, "1 KiB", "800x600"));
        }
        select(
            tool,
            &mut rows,
            SelectMode::Pick(Selector::Resolution, Pick::ExceptFirst),
        );
        let checked: Vec<bool> = rows.iter().map(|row| row.checked).collect();
        assert_eq!(
            checked,
            [false, false, false, false],
            "with no resolution larger than the smallest, none should be selected"
        );
    }

    #[test]
    fn a_pick_checks_one_file_by_an_end_of_the_comparison() {
        let tool = Tool::SimilarImages;
        let mut rows = vec![Row::header()];
        for (name, size, dimensions) in [
            ("a", "1 KiB", "100x100"),
            ("b", "3 KiB", "50x50"),
            ("c", "2 KiB", "200x100"),
        ] {
            rows.push(cells_of(tool, name, size, dimensions));
        }
        let checked = |rows: &[Row]| rows.iter().map(|row| row.checked).collect::<Vec<_>>();
        select(tool, &mut rows, SelectMode::Pick(Selector::Resolution, Pick::Second));
        assert_eq!(checked(&rows), [false, false, false, true]);
        select(tool, &mut rows, SelectMode::Pick(Selector::Size, Pick::ExceptSecond));
        assert_eq!(checked(&rows), [false, true, false, true]);
        select(tool, &mut rows, SelectMode::Pick(Selector::Resolution, Pick::First));
        assert_eq!(checked(&rows), [false, false, true, false]);
    }

    #[test]
    fn files_of_the_same_rounded_size_are_told_apart_by_their_exact_size() {
        let tool = Tool::DuplicateFiles;
        let row = |name: &str, bytes: u64| cells_of(tool, name, "1.00 MiB", "").with_bytes(bytes);
        let mut rows = vec![
            Row::header(),
            row("a", 1_048_576),
            row("b", 1_048_580),
            row("c", 1_048_570),
        ];
        let checked = |rows: &[Row]| rows.iter().map(|row| row.checked).collect::<Vec<_>>();
        select(tool, &mut rows, SelectMode::Pick(Selector::Size, Pick::Second));
        assert_eq!(checked(&rows), [false, false, true, false]);
        select(tool, &mut rows, SelectMode::Pick(Selector::Size, Pick::First));
        assert_eq!(checked(&rows), [false, false, false, true]);
        sort_by_column(tool, &mut rows, 1 + column(tool, Column::Size).unwrap(), false);
        let order: Vec<_> = rows.iter().skip(1).map(Row::bytes).collect();
        assert_eq!(order, [1_048_570, 1_048_576, 1_048_580]);
    }

    fn cells_of(tool: Tool, name: &str, size: &str, dimensions: &str) -> Row {
        crate::backend::cells::row(
            tool,
            &[
                (Column::FileName, name.to_owned()),
                (Column::Path, "/x".to_owned()),
                (Column::Size, size.to_owned()),
                (Column::Dimensions, dimensions.to_owned()),
            ],
        )
    }

    #[test]
    fn the_popup_follows_the_settings_and_only_similar_images_have_resolutions() {
        let all = |_: Selector, _: Pick| true;
        let images = SelectMode::offered(Tool::SimilarImages, all);
        let videos = SelectMode::offered(Tool::SimilarVideos, all);
        assert_eq!(images.len(), videos.len() + 4);
        assert_eq!(SelectMode::offered(Tool::BigFiles, all).len(), 3);
        let only_except = SelectMode::offered(Tool::DuplicateFiles, |_, pick| {
            matches!(pick, Pick::ExceptFirst | Pick::ExceptSecond)
        });
        assert_eq!(only_except.len(), 6 + 1 + 3);
    }

    #[test]
    fn similarity_sorts_by_the_difference_not_the_word() {
        let row = |word: &str, difference: u32| {
            let mut row = Row::of(&["", word]);
            row.set_hidden(Hidden::Difference(difference));
            row
        };
        let mut rows = vec![Row::header(), row("Very High", 9), row("High", 2), row("Medium", 5)];
        sort_by_column(Tool::SimilarImages, &mut rows, 1, false);
        let order: Vec<_> = rows.iter().skip(1).map(|row| row.hidden().clone()).collect();
        assert_eq!(
            order,
            [Hidden::Difference(2), Hidden::Difference(5), Hidden::Difference(9)]
        );
    }
}

#[cfg(test)]
mod order_tests {
    use super::*;

    #[test]
    fn the_select_popup_lists_the_except_modes_first_and_pairs_per_comparison_as_krokiet_does() {
        let labels: Vec<&str> = SelectMode::offered(Tool::DuplicateFiles, |_, _| true)
            .into_iter()
            .map(SelectMode::label)
            .collect();
        assert_eq!(
            &labels[..6],
            [
                "Select all except longest path",
                "Select all except shortest path",
                "Select all except biggest size",
                "Select all except smallest size",
                "Select all except newest",
                "Select all except oldest",
            ]
        );
    }
}
