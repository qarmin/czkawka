//! File Search: a filter bar over the table of every file and folder below the included paths. The scan fills the
//! table; the filter makes the rows of the usual result list from it.

use std::sync::Arc;

use czkawka_core::tools::{
    disk_usage::category::FileCategory,
    file_search::{
        entry::{Entry, EntryKind, EntryTable, NO_PARENT},
        filter::{FilterParams, TextMode},
        removal::RemovalPlan,
    },
};
use krokiet_zelazo_widgets::{
    controls::{colored_icon, field_look, fixed, focus_line, style, text, with_clear_button},
    icons::Icon,
    tokens,
};
use zelazo::{
    app::{Element, Task, ViewCx},
    ir::{
        Align, Cursor, Dimension, Edges, Effects, FlexDirection, Justify, LayoutStyle, Overflow, Role, Size, State,
        Style,
        tokens::{color, radius, typography},
    },
    widgets::{ElementExt, FieldLook, text_input},
};

use crate::{
    Krokiet, Msg,
    backend::{SharedTable, cells},
    data::{Column, Tool, Values},
    disk_tree::Category,
    file_search_job::{self as job, Computed},
    reaper::Handoff,
    results,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Toggle {
    Regex,
    CaseSensitive,
    FullPath,
    Exact,
}

impl Toggle {
    const ALL: [Self; 4] = [Self::Regex, Self::CaseSensitive, Self::Exact, Self::FullPath];

    const fn label(self) -> &'static str {
        match self {
            Self::Regex => "Regex",
            Self::CaseSensitive => "Match case",
            Self::FullPath => "Full path",
            Self::Exact => "Exact name",
        }
    }

    const fn key(self) -> &'static str {
        match self {
            Self::Regex => "regex",
            Self::CaseSensitive => "case",
            Self::FullPath => "full-path",
            Self::Exact => "exact",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FileSearchMsg {
    Query(String),
    Toggle(Toggle),
    /// A click on a file type, and whether Ctrl was held.
    Category(FileCategory, bool),
}

#[derive(Clone, Debug, Default)]
pub struct FileSearchState {
    pub params: FilterParams,
    pub table: Option<SharedTable>,
    /// How many entries match the text, per category: what the category buttons show.
    pub counts: [usize; FileCategory::ALL.len()],
    pub matching: usize,
    /// The whole table sorted by size and the matches of the last texts: what makes the next filter cheap.
    pub order: Option<Arc<Vec<u32>>>,
    pub cache: Vec<Arc<job::Matches>>,
    /// Counts the filters asked for; a job whose number is not the latest is not shown.
    pub generation: u64,
    pub running: bool,
    /// The message of a pattern that does not compile: shown under the filter, the list stays as it was.
    pub error: Option<String>,
    /// Entries deleted from the table's list since the scan; the table itself keeps them.
    pub removed: usize,
    /// Size of the checked rows, counted once after a change as `Krokiet::checked` does.
    pub checked_bytes: std::cell::Cell<Option<(crate::RowsKey, u64)>>,
    /// What a delete of the checked rows covers, counted once after a change: the text of the confirmation.
    pub removal_summary: std::cell::RefCell<Option<(crate::RowsKey, String)>>,
    /// The entries that are checked, hidden ones included: a new filter makes the rows again and must not lose them.
    pub checked: std::collections::HashSet<u32>,
    /// The entries of the delete in flight (the top level of the plan) with their paths.
    pub pending: Vec<(String, u32)>,
}

/// Column `index` (after the checkbox) of the entry, as `Tool::FileSearch` lists its columns.
pub fn cell(table: &EntryTable, index: u32, column: usize) -> String {
    let (Some(entry), Some((column, _))) = (table.get(index), Tool::FileSearch.columns().into_iter().nth(column))
    else {
        return String::new();
    };
    match column {
        Column::Size => cells::size(entry.size),
        Column::FileName => entry.name.to_string(),
        Column::Path => table.parent_path(index).to_string_lossy().into_owned(),
        Column::ModificationDate => cells::date_minutes(entry.modified),
        Column::Category => entry.category.name().to_owned(),
        _ => String::new(),
    }
}

/// A made-up home directory for the mock: the same on every run.
pub fn sample_table() -> SharedTable {
    const DAY: u64 = 86_400;
    let entry = |name: &str, parent: u32, kind: EntryKind, size: u64, age: u64| Entry {
        name: name.into(),
        parent,
        kind,
        category: if kind == EntryKind::Directory {
            FileCategory::Folder
        } else {
            FileCategory::from_path(std::path::Path::new(name))
        },
        size,
        modified: 1_760_000_000 - age * DAY,
        removed: false,
        repeated_hardlink: false,
    };
    let entries = vec![
        entry("/home/user", NO_PARENT, EntryKind::Directory, 31_457_280, 1),
        entry("Documents", 0, EntryKind::Directory, 2_457_600, 3),
        entry("Music", 0, EntryKind::Directory, 18_874_368, 10),
        entry("Photos", 0, EntryKind::Directory, 10_000_000, 20),
        entry("report.pdf", 1, EntryKind::File, 1_200_000, 3),
        entry("notes.txt", 1, EntryKind::File, 5_120, 4),
        entry("main.rs", 1, EntryKind::File, 40_960, 2),
        entry("song.mp3", 2, EntryKind::File, 6_291_456, 10),
        entry("album.flac", 2, EntryKind::File, 12_582_912, 12),
        entry("IMG_0001.jpg", 3, EntryKind::File, 4_000_000, 20),
        entry("holiday.png", 3, EntryKind::File, 6_000_000, 25),
    ];
    SharedTable::new(EntryTable::new(entries))
}

/// `count` made-up entries: folders of a hundred files below a few hundred top folders, like a big disk.
pub fn many_table(count: usize) -> SharedTable {
    const FILES_PER_FOLDER: usize = 100;
    const TOP_FOLDERS: usize = 300;
    const EXTENSIONS: [&str; 6] = ["jpg", "pdf", "mp3", "rs", "txt", "zip"];
    let entry = |name: String, parent: u32, kind: EntryKind, size: u64, modified: u64| Entry {
        category: if kind == EntryKind::Directory {
            FileCategory::Folder
        } else {
            FileCategory::from_path(std::path::Path::new(&name))
        },
        name: name.into(),
        parent,
        kind,
        size,
        modified,
        removed: false,
        repeated_hardlink: false,
    };
    let mut entries = Vec::with_capacity(count + count / FILES_PER_FOLDER + TOP_FOLDERS + 1);
    entries.push(entry("/home/user".to_owned(), NO_PARENT, EntryKind::Directory, 0, 0));
    let mut folders: Vec<u32> = Vec::new();
    let mut parent = 0_u32;
    let mut made = 0_usize;
    while made < count {
        if made.is_multiple_of(FILES_PER_FOLDER) {
            let above = if folders.len() < TOP_FOLDERS {
                0
            } else {
                folders.get(folders.len() % TOP_FOLDERS).copied().unwrap_or(0)
            };
            parent = u32::try_from(entries.len()).unwrap_or(0);
            entries.push(entry(
                format!("folder_{:05}", folders.len()),
                above,
                EntryKind::Directory,
                0,
                0,
            ));
            folders.push(parent);
        }
        let extension = EXTENSIONS.get(made % EXTENSIONS.len()).copied().unwrap_or("txt");
        let modified = 1_700_000_000 + (made as u64 * 7919) % 60_000_000;
        entries.push(entry(
            format!("file_{made:07}.{extension}"),
            parent,
            EntryKind::File,
            1 + (made as u64 * 104_729) % 50_000_000,
            modified,
        ));
        made += 1;
    }
    SharedTable::new(EntryTable::new(entries))
}

/// The line under the buttons after the mock's scan, worded as Krokiet's.
pub fn mock_summary(table: &SharedTable) -> String {
    let files = table
        .read()
        .iter()
        .filter(|(_, entry)| entry.kind == EntryKind::File)
        .count();
    format!(
        "Found {files} files in 0 ms, {} in total",
        cells::size(
            table
                .read()
                .iter()
                .filter(|(_, entry)| entry.kind == EntryKind::File)
                .map(|(_, entry)| entry.size)
                .sum()
        )
    )
}

impl Krokiet {
    /// Starts making the rows of the list from the table with the filter as it is now, on another thread. One job
    /// runs at a time; what is asked meanwhile is done once it ends, from the latest filter only.
    pub(crate) fn refilter(&mut self) -> Task<Msg> {
        let Some(table) = self.file_search.table.clone() else {
            return Task::none();
        };
        self.file_search.generation += 1;
        if self.file_search.running {
            return Task::none();
        }
        self.start_filter(table)
    }

    fn start_filter(&mut self, table: SharedTable) -> Task<Msg> {
        let state = &mut self.file_search;
        state.running = true;
        let (order, cache, params, generation) = (
            state.order.clone(),
            state.cache.clone(),
            state.params.clone(),
            state.generation,
        );
        Task::run(move || Msg::FileSearchReady(Handoff::new(job::compute(&table, order, cache, &params, generation))))
    }

    /// A job ended: its list is shown unless the filter changed meanwhile, in which case the next job starts.
    pub(crate) fn file_search_ready(&mut self, done: Computed) -> Task<Msg> {
        self.file_search.running = false;
        let Some(table) = self.file_search.table.clone() else {
            return Task::none();
        };
        if done.table != table {
            return self.start_filter(table);
        }
        let current = done.generation == self.file_search.generation;
        self.file_search.order = Some(Arc::clone(&done.order));
        self.file_search.cache = done.cache.clone();
        if !current {
            return self.start_filter(table);
        }
        self.show(done);
        Task::none()
    }

    fn show(&mut self, done: Computed) {
        self.file_search.error = done.error;
        if self.file_search.error.is_some() {
            return;
        }
        self.file_search.counts = done.counts;
        self.file_search.matching = done.rows.len();
        let mut checked = std::mem::take(&mut self.file_search.checked);
        for row in self.rows() {
            if let Values::Entry(table, index) = &row.values
                && *table == done.table
            {
                if row.checked {
                    checked.insert(*index);
                } else {
                    checked.remove(index);
                }
            }
        }
        let mut rows = done.rows;
        if !checked.is_empty() {
            for row in &mut rows {
                if let Values::Entry(_, index) = &row.values
                    && checked.contains(index)
                {
                    row.checked = true;
                }
            }
        }
        self.file_search.checked = checked;
        // Millions of rows take their time to free: not on the window's thread.
        if let Some(old) = self.put_rows(Tool::FileSearch, rows)
            && old.len() > BIG_LIST
        {
            crate::reaper::discard(old);
        }
        self.nav = krokiet_zelazo_widgets::navigation::Navigation::default();
    }

    pub(crate) fn file_search_msg(&mut self, msg: FileSearchMsg) -> Task<Msg> {
        let params = &mut self.file_search.params;
        match msg {
            FileSearchMsg::Query(text) => params.text = text,
            FileSearchMsg::Toggle(Toggle::Regex) => {
                params.text_mode = match params.text_mode {
                    TextMode::Plain => TextMode::Regex,
                    TextMode::Regex => TextMode::Plain,
                };
            }
            FileSearchMsg::Toggle(Toggle::CaseSensitive) => params.case_sensitive = !params.case_sensitive,
            FileSearchMsg::Toggle(Toggle::FullPath) => params.match_full_path = !params.match_full_path,
            FileSearchMsg::Toggle(Toggle::Exact) => {
                params.exact_match = !params.exact_match;
                if params.exact_match {
                    params.match_full_path = false;
                }
            }
            FileSearchMsg::Category(category, additive) => {
                params.categories = params.categories.clicked(category, additive);
            }
        }
        self.refilter()
    }

    /// The table of a finished scan replaces the old one and the list is made again, in the background.
    pub(crate) fn set_file_search_table(&mut self, table: &SharedTable) -> Task<Msg> {
        self.forget_file_search_work(table);
        self.refilter()
    }

    /// The same at once, on this thread: the made-up table of the mock and the screenshots are small.
    pub(crate) fn set_file_search_table_now(&mut self, table: &SharedTable) {
        self.forget_file_search_work(table);
        self.file_search.generation += 1;
        let state = &self.file_search;
        let done = job::compute(table, None, Vec::new(), &state.params, state.generation);
        self.file_search.order = Some(Arc::clone(&done.order));
        self.file_search.cache = done.cache.clone();
        self.show(done);
    }

    fn forget_file_search_work(&mut self, table: &SharedTable) {
        self.file_search.table = Some(table.clone());
        self.file_search.removed = 0;
        self.file_search.checked.clear();
        self.file_search.order = None;
        self.file_search.cache.clear();
    }
}

fn is_on(params: &FilterParams, toggle: Toggle) -> bool {
    match toggle {
        Toggle::Regex => params.text_mode == TextMode::Regex,
        Toggle::CaseSensitive => params.case_sensitive,
        Toggle::FullPath => params.match_full_path,
        Toggle::Exact => params.exact_match,
    }
}

/// A list this long is dropped on another thread.
const BIG_LIST: usize = 100_000;
const QUERY_HEIGHT: f32 = 32.0;
const QUERY_PAD: f32 = 10.0;
const TOGGLE_HEIGHT: f32 = 26.0;
const TOGGLE_PAD: f32 = 8.0;
const CATEGORY_BUTTON: f32 = 26.0;
const CATEGORY_ICON: f32 = 18.0;
const ROW_GAP: f32 = 6.0;
/// Krokiet's hint grey at 45%: a category that is filtered out.
const INACTIVE_CATEGORY: &str = "#88888873";

/// The icon of a category by its name in a row's Type column.
pub fn icon_of(name: &str) -> Option<Icon> {
    FileCategory::ALL
        .iter()
        .find(|category| category.name() == name)
        .map(|category| Category::from_file_category(*category).icon())
}

/// Krokiet's `OptionToggle`: a framed word that fills with the accent while on.
fn option_toggle(toggle: Toggle, on: bool, enabled: bool) -> Element<Msg> {
    let key = format!("file-search-{}", toggle.key());
    let (fill, border, corner) = if on {
        (
            Some(tokens::TAB_DONE_BACKGROUND),
            tokens::TAB_DONE_BORDER,
            Some(tokens::HELP_RADIUS),
        )
    } else {
        (None, tokens::HELP_BORDER, Some(tokens::HELP_RADIUS))
    };
    let element = Element::new(key.clone(), Role::Button)
        .named(toggle.label())
        .state(State {
            selected: on,
            disabled: !enabled,
            ..State::default()
        })
        .layout(LayoutStyle {
            align_items: Align::Center,
            padding: Edges::symmetric(0.0, TOGGLE_PAD),
            size: Size {
                width: Dimension::Auto,
                height: Dimension::Px(TOGGLE_HEIGHT),
            },
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .style(style(fill, Some(border), corner))
        .child(text(
            format!("{key}-label"),
            toggle.label(),
            typography::BODY,
            color::ON_SURFACE,
        ));
    if enabled {
        element
            .cursor(Cursor::Pointer)
            .on_press(Msg::FileSearch(FileSearchMsg::Toggle(toggle)))
    } else {
        element.style(Style {
            effects: Effects {
                opacity: Some(40),
                ..Effects::default()
            }
            .into(),
            ..style(fill, Some(border), corner)
        })
    }
}

fn category_toggle(cx: &ViewCx, category: FileCategory, active: bool, count: usize) -> Element<Msg> {
    let key = format!("file-search-category-{}", category.index());
    let icon = Category::from_file_category(category).icon();
    let tint = if active {
        let [red, green, blue] = category.filter_color();
        zelazo::theme::Color::rgb(red, green, blue).to_hex()
    } else {
        INACTIVE_CATEGORY.to_owned()
    };
    let tip = format!("{} ({count})", krokiet_zelazo_widgets::i18n::tr(category.name()));
    let button = Element::new(key.clone(), Role::Button)
        .named(format!("{} ({count})", category.name()))
        .state(State {
            selected: active,
            ..State::default()
        })
        .layout(LayoutStyle {
            align_items: Align::Center,
            justify: Justify::Center,
            size: fixed(CATEGORY_BUTTON, CATEGORY_BUTTON),
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .style(style(None, None, Some(radius::SM)))
        .cursor(Cursor::Pointer)
        .on_pointer_down(move |press| Msg::FileSearch(FileSearchMsg::Category(category, press.modifiers.ctrl)))
        .child(colored_icon(format!("{key}-icon"), icon, tint, CATEGORY_ICON));
    zelazo::widgets::with_tooltip(cx, &key, button, tip).layout(LayoutStyle {
        direction: FlexDirection::Column,
        shrink: 0.0,
        ..LayoutStyle::default()
    })
}

fn bar(app: &Krokiet, cx: &ViewCx) -> Element<Msg> {
    let state = &app.file_search;
    let query = text_input(cx, "file-search-query", "Search", state.params.text.clone())
        .placeholder("Filter files and folders")
        .look(FieldLook {
            height: QUERY_HEIGHT,
            ..field_look(true)
        })
        .build()
        .on_input(|text| Msg::FileSearch(FileSearchMsg::Query(text)))
        .layout(LayoutStyle {
            grow: 1.0,
            basis: Dimension::Px(0.0),
            align_items: Align::Center,
            padding: Edges::symmetric(0.0, QUERY_PAD),
            overflow_x: Overflow::ScrollHidden,
            size: Size {
                width: Dimension::Auto,
                height: Dimension::Px(QUERY_HEIGHT),
            },
            ..LayoutStyle::default()
        })
        .style(style(
            Some(tokens::FIELD),
            Some(tokens::BUTTON_BORDER),
            Some(radius::SM),
        ));
    let toggles = Toggle::ALL.iter().map(|&toggle| {
        let enabled = !(toggle == Toggle::FullPath && state.params.exact_match);
        option_toggle(toggle, is_on(&state.params, toggle), enabled)
    });
    let filter_row = Element::container("file-search-filter")
        .layout(LayoutStyle {
            gap: ROW_GAP,
            align_items: Align::Center,
            size: Size {
                width: Dimension::Auto,
                height: Dimension::Px(TOGGLE_HEIGHT.max(QUERY_HEIGHT)),
            },
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .child(focus_line(
            cx,
            "file-search-query",
            false,
            with_clear_button(
                cx,
                "file-search-query",
                (false, !state.params.text.is_empty()),
                Msg::cleared(
                    "file-search-query",
                    Msg::FileSearch(FileSearchMsg::Query(String::new())),
                ),
                query,
            ),
        ))
        .with_children(toggles);
    let none_chosen = state.params.categories.is_empty();
    let categories = Element::container("file-search-categories")
        .layout(LayoutStyle {
            gap: 2.0,
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .with_children(FileCategory::ALL.iter().map(|&category| {
            let active = none_chosen || state.params.categories.contains(category);
            category_toggle(
                cx,
                category,
                active,
                state.counts.get(category.index()).copied().unwrap_or(0),
            )
        }));
    Element::container("file-search-bar")
        .layout(LayoutStyle {
            direction: FlexDirection::Column,
            gap: 5.0,
            padding: Edges {
                bottom: 5.0,
                ..Edges::all(0.0)
            },
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .child(filter_row)
        .with_children(invalid_pattern(app))
        .child(categories)
}

impl Krokiet {
    /// The indices of the checked rows of the list.
    fn file_search_checked(&self) -> Vec<u32> {
        self.rows()
            .iter()
            .filter(|row| row.checked)
            .filter_map(|row| match &row.values {
                Values::Entry(_, index) => Some(*index),
                _ => None,
            })
            .collect()
    }

    /// What deleting the checked rows removes: the selected folders go with everything inside, so a selected
    /// descendant of a selected folder is not removed on its own, as in Krokiet. Each entry comes with its path.
    pub(crate) fn file_search_removal_plan(&self) -> Option<(Vec<(String, u32)>, RemovalPlan)> {
        let table = self.file_search.table.as_ref()?.read();
        let plan = table.removal_plan(&self.file_search_checked());
        let top_level = plan
            .top_level
            .iter()
            .map(|&index| (table.path(index).to_string_lossy().into_owned(), index))
            .collect();
        Some((top_level, plan))
    }

    /// The line the delete and trash confirmations add in File Search.
    pub(crate) fn file_search_removal_summary(&self) -> Option<String> {
        let key = self.rows_key();
        if let Some((made_for, text)) = &*self.file_search.removal_summary.borrow()
            && *made_for == key
        {
            return Some(text.clone());
        }
        let table = self.file_search.table.as_ref()?.read();
        let plan = table.removal_plan(&self.file_search_checked());
        let size = cells::size(plan.bytes);
        let english = format!(
            "{} files and {} folders ({size}) are selected. A selected folder is removed with everything inside.",
            plan.files, plan.directories
        );
        let text = krokiet_zelazo_widgets::i18n::fl(
            "file_search_confirm_summary",
            &[
                ("files", plan.files.to_string()),
                ("directories", plan.directories.to_string()),
                ("size", size),
            ],
            english,
        );
        *self.file_search.removal_summary.borrow_mut() = Some((key, text.clone()));
        Some(text)
    }

    /// The delete finished: the entries it removed leave the table too, so a later filter does not bring them back.
    pub(crate) fn file_search_removed(&mut self, done: &std::collections::HashSet<&str>) {
        let pending = std::mem::take(&mut self.file_search.pending);
        let Some(table) = self.file_search.table.clone() else {
            return;
        };
        let indices: Vec<u32> = pending
            .iter()
            .filter(|(path, _)| done.contains(path.as_str()))
            .map(|(_, index)| *index)
            .collect();
        if indices.is_empty() {
            return;
        }
        let covered = {
            let plan = table.read().removal_plan(&indices);
            plan.files + plan.directories
        };
        table.remove(&indices);
        self.file_search.removed += covered;
    }
}

/// The size of the checked rows; counted once after a change.
fn checked_bytes(app: &Krokiet) -> u64 {
    let cache = &app.file_search.checked_bytes;
    let key = app.rows_key();
    if let Some((made_for, bytes)) = cache.get()
        && made_for == key
    {
        return bytes;
    }
    let bytes: u64 = app
        .rows()
        .iter()
        .filter(|row| row.checked)
        .filter_map(|row| match &row.values {
            Values::Entry(table, index) => table.read().get(*index).map(|entry| entry.size),
            _ => None,
        })
        .sum();
    cache.set(Some((key, bytes)));
    bytes
}

/// "Showing 12 of 185 entries  |  Selected: 3 entries, 4 KiB": how many match the filter out of all, and what is
/// checked; nothing before the first scan.
fn caption(app: &Krokiet, cx: &ViewCx) -> Option<Element<Msg>> {
    let total = app
        .file_search
        .table
        .as_ref()
        .map(|table| table.read().len().saturating_sub(app.file_search.removed))?;
    let shown = krokiet_zelazo_widgets::i18n::fl(
        "file_search_status",
        &[
            ("shown", app.file_search.matching.to_string()),
            ("total", total.to_string()),
        ],
        format!("Showing {} of {total} entries", app.file_search.matching),
    );
    let checked = app.checked();
    let line = if checked > 0 {
        let size = cells::size(checked_bytes(app));
        let selected = krokiet_zelazo_widgets::i18n::fl(
            "file_search_selected",
            &[("count", checked.to_string()), ("size", size.clone())],
            format!("Selected: {checked} entries, {size}"),
        );
        format!("{shown}  |  {selected}")
    } else {
        shown
    };
    let room = cx.viewport("file-search").map_or(f32::MAX, |size| size.width);
    let line = krokiet_zelazo_widgets::table::elide(cx, &line, room, typography::BODY);
    let caption = text("file-search-caption", line, typography::BODY, color::ON_SURFACE);
    if !app.file_search.running {
        return Some(caption);
    }
    Some(
        Element::container("file-search-caption-row")
            .layout(LayoutStyle {
                direction: FlexDirection::Row,
                align_items: Align::Center,
                gap: BUSY_GAP,
                ..LayoutStyle::default()
            })
            .child(zelazo::widgets::spinner(BUSY_KEY, "Filtering", BUSY_SIZE))
            .child(caption),
    )
}

/// The list is being made again on another thread: the old rows stay until it ends.
const BUSY_KEY: &str = "file-search-busy";
const BUSY_SIZE: f32 = 16.0;
const BUSY_GAP: f32 = 6.0;

fn invalid_pattern(app: &Krokiet) -> Option<Element<Msg>> {
    app.file_search.error.as_ref()?;
    Some(text(
        "file-search-invalid",
        "Invalid regular expression, the list was not changed",
        tokens::SMALL,
        tokens::ERROR_TEXT,
    ))
}

pub fn view(app: &Krokiet, cx: &ViewCx) -> Element<Msg> {
    Element::container("file-search")
        .layout(LayoutStyle {
            direction: FlexDirection::Column,
            grow: 1.0,
            size: Size {
                width: Dimension::Auto,
                height: Dimension::Px(0.0),
            },
            ..LayoutStyle::default()
        })
        .child(bar(app, cx))
        .child(results::view(app, cx, Tool::FileSearch))
        .with_children(caption(app, cx))
}
