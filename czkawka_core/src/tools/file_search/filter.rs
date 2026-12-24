use rayon::prelude::*;
use regex::{Regex, RegexBuilder};

use crate::tools::{
    disk_usage::category::{CATEGORY_COUNT, FileCategory, click_category},
    file_search::entry::EntryTable,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TextMode {
    #[default]
    Plain,
    Regex,
}

/// Set of selected categories; an empty set selects every category.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CategorySet(u16);

impl CategorySet {
    pub const fn contains(self, category: FileCategory) -> bool {
        self.0 == 0 || self.0 & (1 << category as u16) != 0
    }

    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }

    pub const fn toggled(self, category: FileCategory) -> Self {
        Self(self.0 ^ (1 << category as u16))
    }

    /// The set after a click on a category icon, see [`click_category`].
    pub fn clicked(self, category: FileCategory, additive: bool) -> Self {
        let mut enabled = FileCategory::ALL.map(|other| self.contains(other));
        click_category(&mut enabled, category as usize, additive);
        if enabled.iter().all(|on| *on) {
            return Self::default();
        }
        FileCategory::ALL
            .iter()
            .zip(enabled)
            .fold(Self::default(), |set, (other, on)| set.with(*other, on))
    }

    pub const fn with(self, category: FileCategory, enabled: bool) -> Self {
        if enabled {
            Self(self.0 | (1 << category as u16))
        } else {
            Self(self.0 & !(1 << category as u16))
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct FilterParams {
    pub text: String,
    pub text_mode: TextMode,
    pub case_sensitive: bool,
    pub match_full_path: bool,
    /// The whole name must match, so `target` finds only entries named exactly `target`; the folders above are never matched, so it overrides `match_full_path`.
    pub exact_match: bool,
    pub categories: CategorySet,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct FilterResult {
    /// Indices of the matching entries, in scan order.
    pub indices: Vec<u32>,
    /// Entries per category that match the text, whatever categories are selected.
    pub category_counts: [usize; CATEGORY_COUNT],
}

pub struct Filter {
    pattern: Option<Regex>,
    match_full_path: bool,
    categories: CategorySet,
}

impl Filter {
    pub fn new(params: &FilterParams) -> Result<Self, regex::Error> {
        let pattern = if params.text.is_empty() {
            None
        } else {
            let source = match (params.text_mode, params.exact_match) {
                (TextMode::Plain, false) => regex::escape(&params.text),
                (TextMode::Plain, true) => format!("^{}$", regex::escape(&params.text)),
                (TextMode::Regex, false) => params.text.clone(),
                (TextMode::Regex, true) => format!("^(?:{})$", params.text),
            };
            Some(
                RegexBuilder::new(&source)
                    .case_insensitive(!params.case_sensitive)
                    .build()?,
            )
        };
        Ok(Self {
            pattern,
            match_full_path: params.match_full_path && !params.exact_match,
            categories: params.categories,
        })
    }

    pub fn apply(&self, table: &EntryTable) -> FilterResult {
        self.collect(
            table
                .entries
                .par_iter()
                .enumerate()
                .map(|(index, entry)| (index as u32, Some(entry))),
            table,
        )
    }

    /// Like [`apply`](Self::apply), but looks only at `candidates` (entry indices) and keeps their order: a refined query
    /// searches the matches of the shorter one, and candidates sorted by size give results sorted by size without a sort.
    pub fn apply_among(&self, table: &EntryTable, candidates: &[u32]) -> FilterResult {
        self.collect(
            candidates
                .par_iter()
                .map(|&index| (index, table.entries.get(index as usize))),
            table,
        )
    }

    fn collect<'a>(
        &self,
        entries: impl IndexedParallelIterator<Item = (u32, Option<&'a crate::tools::file_search::entry::Entry>)>,
        table: &EntryTable,
    ) -> FilterResult {
        let (indices, category_counts) = entries
            .fold(
                || (Vec::new(), [0_usize; CATEGORY_COUNT]),
                |(mut indices, mut counts), (index, entry)| {
                    let Some(entry) = entry else {
                        return (indices, counts);
                    };
                    if !entry.removed && self.matches_text(table, index) {
                        counts[entry.category as usize] += 1;
                        if self.categories.contains(entry.category) {
                            indices.push(index);
                        }
                    }
                    (indices, counts)
                },
            )
            .reduce(
                || (Vec::new(), [0_usize; CATEGORY_COUNT]),
                |(mut indices, mut counts), (other_indices, other_counts)| {
                    indices.extend(other_indices);
                    counts
                        .iter_mut()
                        .zip(other_counts)
                        .for_each(|(count, other)| *count += other);
                    (indices, counts)
                },
            );
        FilterResult {
            indices,
            category_counts,
        }
    }

    fn matches_text(&self, table: &EntryTable, index: u32) -> bool {
        let Some(pattern) = &self.pattern else {
            return true;
        };
        if self.match_full_path {
            let mut path = String::new();
            table.write_path(index, &mut path);
            pattern.is_match(&path)
        } else {
            pattern.is_match(&table.entries[index as usize].name)
        }
    }
}
