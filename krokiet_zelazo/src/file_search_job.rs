//! The work behind File Search's list, off the window's thread: a million entries make a filter, a count and a list of
//! rows that must never stop the typing. What it keeps between queries is what makes the next one cheap:
//! - the whole table sorted once (by size), so a filter over it gives the list already sorted;
//! - the entries matching the last few texts, so a longer text looks only at the matches of a shorter one and going
//!   back (backspace, undo) costs nothing;
//! - the rows are small (a table and a number) and made on every core.

use std::sync::Arc;

use czkawka_core::tools::{
    disk_usage::category::CATEGORY_COUNT,
    file_search::{
        entry::EntryTable,
        filter::{CategorySet, Filter, FilterParams, TextMode},
        sort::{SortOrder, sort_indices},
    },
};
use rayon::prelude::*;

use crate::{
    backend::SharedTable,
    data::{Row, Values},
};

/// How many texts keep their matches.
const CACHED_TEXTS: usize = 8;

/// What decides which entries match the text, whatever the categories.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TextKey {
    text: String,
    mode: TextMode,
    case_sensitive: bool,
    full_path: bool,
    exact: bool,
}

impl TextKey {
    fn of(params: &FilterParams) -> Self {
        Self {
            text: params.text.clone(),
            mode: params.text_mode,
            case_sensitive: params.case_sensitive,
            full_path: params.match_full_path,
            exact: params.exact_match,
        }
    }

    /// Whether everything matching `self` also matches `shorter`'s text, so that `self` may search its matches only.
    fn refines(&self, shorter: &Self) -> bool {
        self.mode == TextMode::Plain
            && shorter.mode == TextMode::Plain
            && !self.exact
            && !shorter.exact
            && self.case_sensitive == shorter.case_sensitive
            && self.full_path == shorter.full_path
            && self.text.contains(&shorter.text)
    }
}

/// The entries matching one text, in the order of the table sorted by size, and how many match in each category.
#[derive(Debug, PartialEq, Eq)]
pub struct Matches {
    key: TextKey,
    indices: Vec<u32>,
    counts: [usize; CATEGORY_COUNT],
}

/// What one job hands back.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Computed {
    pub table: SharedTable,
    pub generation: u64,
    pub order: Arc<Vec<u32>>,
    pub cache: Vec<Arc<Matches>>,
    pub error: Option<String>,
    pub counts: [usize; CATEGORY_COUNT],
    pub rows: Vec<Row>,
}

fn sorted_by_size(table: &EntryTable) -> Vec<u32> {
    let mut order: Vec<u32> = (0..u32::try_from(table.len()).unwrap_or(u32::MAX)).collect();
    sort_indices(table, &mut order, SortOrder::default());
    order
}

fn matches_of(
    table: &EntryTable,
    order: &[u32],
    cache: &[Arc<Matches>],
    params: &FilterParams,
) -> Result<Arc<Matches>, String> {
    let key = TextKey::of(params);
    if let Some(known) = cache.iter().find(|known| known.key == key) {
        return Ok(Arc::clone(known));
    }
    let every_category = FilterParams {
        categories: CategorySet::default(),
        ..params.clone()
    };
    let filter = Filter::new(&every_category).map_err(|error| format!("Invalid pattern: {error}"))?;
    let narrowest = cache
        .iter()
        .filter(|known| key.refines(&known.key))
        .min_by_key(|known| known.indices.len());
    let result = filter.apply_among(table, narrowest.map_or(order, |known| &known.indices));
    Ok(Arc::new(Matches {
        key,
        indices: result.indices,
        counts: result.category_counts,
    }))
}

/// The list for `params`: the sorted table (made when `order` is `None`), the matches (from `cache` when known) and
/// the rows of the selected categories.
pub fn compute(
    table: &SharedTable,
    order: Option<Arc<Vec<u32>>>,
    mut cache: Vec<Arc<Matches>>,
    params: &FilterParams,
    generation: u64,
) -> Computed {
    let order = order.unwrap_or_else(|| Arc::new(sorted_by_size(&table.0)));
    let matches = match matches_of(&table.0, &order, &cache, params) {
        Ok(matches) => matches,
        Err(error) => {
            return Computed {
                table: table.clone(),
                generation,
                order,
                cache,
                error: Some(error),
                counts: [0; CATEGORY_COUNT],
                rows: Vec::new(),
            };
        }
    };
    cache.retain(|known| known.key != matches.key);
    cache.push(Arc::clone(&matches));
    if cache.len() > CACHED_TEXTS {
        cache.remove(0);
    }
    let categories = params.categories;
    let rows = if categories.is_empty() {
        matches.indices.par_iter().map(|&index| row_of(table, index)).collect()
    } else {
        matches
            .indices
            .par_iter()
            .filter(|&&index| {
                table
                    .0
                    .get(index)
                    .is_some_and(|entry| categories.contains(entry.category))
            })
            .map(|&index| row_of(table, index))
            .collect()
    };
    Computed {
        table: table.clone(),
        generation,
        order,
        counts: matches.counts,
        cache,
        error: None,
        rows,
    }
}

pub fn row_of(table: &SharedTable, index: u32) -> Row {
    Row {
        header: false,
        checked: false,
        selected: false,
        values: Values::Entry(table.clone(), index),
        crop: None,
    }
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use czkawka_core::tools::{
        disk_usage::category::FileCategory,
        file_search::entry::{Entry, EntryKind, NO_PARENT},
    };

    use super::*;

    fn table(count: usize) -> SharedTable {
        let mut entries = vec![Entry {
            name: "/root".into(),
            parent: NO_PARENT,
            kind: EntryKind::Directory,
            category: FileCategory::Folder,
            size: 0,
            modified: 1,
            removed: false,
        }];
        entries.extend((0..count).map(|i| Entry {
            name: format!("Alpha_{i}.txt").into(),
            parent: 0,
            kind: EntryKind::File,
            category: if i % 3 == 0 {
                FileCategory::Document
            } else {
                FileCategory::Image
            },
            size: (i as u64 * 7919) % 100_000,
            modified: 1_700_000_000 + i as u64,
            removed: false,
        }));
        SharedTable(Arc::new(EntryTable::new(entries)))
    }

    fn params(text: &str) -> FilterParams {
        FilterParams {
            text: text.to_owned(),
            ..FilterParams::default()
        }
    }

    fn names(table: &SharedTable, done: &Computed) -> Vec<String> {
        done.rows
            .iter()
            .map(|row| row.value(1).into_owned())
            .chain(std::iter::once(table.0.len().to_string()))
            .collect()
    }

    #[test]
    fn a_refined_text_gives_what_a_filter_of_the_whole_table_gives_and_comes_sorted_by_size() {
        let table = table(5000);
        let first = compute(&table, None, Vec::new(), &params("pha_1"), 1);
        let refined = compute(
            &table,
            Some(Arc::clone(&first.order)),
            first.cache.clone(),
            &params("pha_12"),
            2,
        );
        let direct = compute(&table, None, Vec::new(), &params("pha_12"), 3);
        assert_eq!(names(&table, &refined), names(&table, &direct));
        let sizes: Vec<u64> = refined
            .rows
            .iter()
            .filter_map(|row| match &row.values {
                Values::Entry(table, index) => table.0.get(*index).map(|entry| entry.size),
                _ => None,
            })
            .collect();
        assert!(sizes.windows(2).all(|pair| pair[0] >= pair[1]));
        let back = compute(&table, Some(first.order), refined.cache, &params("pha_1"), 4);
        assert_eq!(
            back.rows.len(),
            first.rows.len(),
            "the shorter text comes from the cache"
        );
    }

    #[test]
    fn categories_cut_the_rows_but_not_the_counts() {
        let table = table(300);
        let mut only_documents = params("");
        only_documents.categories = CategorySet::default().toggled(FileCategory::Document);
        let done = compute(&table, None, Vec::new(), &only_documents, 1);
        assert_eq!(done.rows.len(), 100);
        assert_eq!(done.counts[FileCategory::Image as usize], 200);
    }

    #[test]
    #[expect(clippy::print_stderr, reason = "the measurement is printed")]
    #[ignore = "a measurement: cargo test --profile rdebug --lib measure -- --ignored --nocapture"]
    fn measure_three_million_entries() {
        let table = table(3_000_000);
        let start = Instant::now();
        let mut done = compute(&table, None, Vec::new(), &params("a"), 1);
        eprintln!("first filter (sorts the table): {:?}", start.elapsed());
        for text in [
            "al", "alp", "alph", "alpha_1", "alpha_12", "alpha_1", "al", "a", "alpha_12",
        ] {
            let start = Instant::now();
            done = compute(
                &table,
                Some(Arc::clone(&done.order)),
                done.cache.clone(),
                &params(text),
                2,
            );
            eprintln!("{text:10} {:?} rows {}", start.elapsed(), done.rows.len());
        }
    }
}
