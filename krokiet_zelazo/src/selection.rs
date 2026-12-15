//! What the Select and Sort popups and the context menu do to a result list, on the made-up rows. Groups are the
//! runs of rows between header rows; a tool without groups is one group.

use std::ops::Range;

use crate::data::{Column, Row, Tool};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SelectMode {
    AllExceptLongestPath,
    AllExceptShortestPath,
    AllExceptBiggest,
    AllExceptSmallest,
    AllExceptNewest,
    AllExceptOldest,
    InvertInGroup,
    Invert,
    DeselectAll,
    SelectAll,
}

impl SelectMode {
    pub fn label(self) -> &'static str {
        match self {
            Self::AllExceptLongestPath => "Select all except longest path",
            Self::AllExceptShortestPath => "Select all except shortest path",
            Self::AllExceptBiggest => "Select all except biggest size",
            Self::AllExceptSmallest => "Select all except smallest size",
            Self::AllExceptNewest => "Select all except newest",
            Self::AllExceptOldest => "Select all except oldest",
            Self::InvertInGroup => "Invert selection in group",
            Self::Invert => "Invert selection",
            Self::DeselectAll => "Deselect all",
            Self::SelectAll => "Select all",
        }
    }

    /// What the Select popup offers for `tool`: the ones that keep one file of a group only where there are groups.
    pub fn offered(tool: Tool) -> Vec<Self> {
        let mut modes = Vec::new();
        if tool.has_groups() {
            modes.extend([
                Self::AllExceptLongestPath,
                Self::AllExceptShortestPath,
                Self::AllExceptBiggest,
                Self::AllExceptSmallest,
                Self::AllExceptNewest,
                Self::AllExceptOldest,
                Self::InvertInGroup,
            ]);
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

/// "117.19 KiB" in bytes, for comparing sizes.
fn bytes(text: &str) -> f64 {
    let mut parts = text.split_whitespace();
    let number: f64 = parts.next().and_then(|n| n.parse().ok()).unwrap_or(0.0);
    let unit = match parts.next() {
        Some("KiB") => 1024.0,
        Some("MiB") => 1024.0 * 1024.0,
        Some("GiB") => 1024.0 * 1024.0 * 1024.0,
        _ => 1.0,
    };
    number * unit
}

pub fn full_path(tool: Tool, row: &Row) -> String {
    format!(
        "{}/{}",
        value(row, column(tool, Column::Path)),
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
    let path = |row: &Row| full_path(tool, row).len();
    let size = |row: &Row| bytes(&value(row, column(tool, Column::Size)));
    let date = |row: &Row| value(row, column(tool, Column::ModificationDate)).into_owned();
    for group in groups(rows) {
        let Some(members) = rows.get_mut(group) else {
            continue;
        };
        let kept = match mode {
            SelectMode::AllExceptLongestPath => Some(pick(members, path, |a, b| a > b)),
            SelectMode::AllExceptShortestPath => Some(pick(members, path, |a, b| a < b)),
            SelectMode::AllExceptBiggest => Some(pick(members, size, |a, b| a > b)),
            SelectMode::AllExceptSmallest => Some(pick(members, size, |a, b| a < b)),
            SelectMode::AllExceptNewest => Some(pick(members, date, |a, b| a > b)),
            SelectMode::AllExceptOldest => Some(pick(members, date, |a, b| a < b)),
            _ => None,
        };
        for (index, row) in members.iter_mut().enumerate() {
            row.checked = match (mode, kept) {
                (_, Some(kept)) => index != kept,
                (SelectMode::InvertInGroup | SelectMode::Invert, None) => !row.checked,
                (SelectMode::DeselectAll, None) => false,
                _ => true,
            };
        }
    }
}

/// Reorders the rows inside every group; group headers stay where they are.
pub fn sort(tool: Tool, rows: &mut [Row], mode: SortMode) {
    for group in groups(rows) {
        let Some(members) = rows.get_mut(group) else {
            continue;
        };
        match mode {
            SortMode::ByFocus => members.sort_by_key(|row| !row.selected),
            SortMode::Reverse => members.reverse(),
            SortMode::ByFullName => members.sort_by_key(|row| full_path(tool, row)),
        }
    }
}

/// What a value sorts by: a size or a number by its amount, anything else as text.
fn sort_key(value: &str) -> (Option<u64>, String) {
    let mut parts = value.split_whitespace();
    let amount = parts.next().and_then(|first| first.parse::<f64>().ok());
    let unit = match parts.next() {
        Some("KiB") => 1024.0,
        Some("MiB") => 1024.0 * 1024.0,
        Some("GiB") => 1024.0 * 1024.0 * 1024.0,
        Some("B") | None => 1.0,
        Some(_) => return (None, value.to_owned()),
    };
    (amount.map(|amount| (amount * unit) as u64), value.to_owned())
}

/// Sorts each group by column `index` of the table (0 is the checkbox column), descending first as Krokiet does.
pub fn sort_by_column(rows: &mut [Row], index: usize, descending: bool) {
    for group in groups(rows) {
        let Some(members) = rows.get_mut(group) else {
            continue;
        };
        match index.checked_sub(1) {
            None => members.sort_by_key(|row| row.checked),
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
        for group in groups(rows).into_iter().filter(|group| group.len() >= 2) {
            result.push(Row::header());
            result.extend(rows.get(group).unwrap_or_default().iter().cloned());
        }
        *rows = result;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::results;

    #[test]
    fn selecting_keeps_one_file_per_group_and_removing_drops_lone_groups() {
        let mut rows = results(Tool::DuplicateFiles);
        select(Tool::DuplicateFiles, &mut rows, SelectMode::AllExceptShortestPath);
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
}
