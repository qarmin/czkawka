//! File Search: a filter bar over the table of every file and folder below the included paths. The scan fills the
//! table; the filter makes the rows of the usual result list from it.

use std::sync::Arc;

use czkawka_core::tools::{
    disk_usage::category::FileCategory,
    file_search::{
        entry::{Entry, EntryKind, EntryTable, NO_PARENT},
        filter::{FilterParams, TextMode},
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
    data::{Column, Tool},
    disk_tree::Category,
    file_search_job::{self as job, Computed},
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
    Category(FileCategory),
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
    SharedTable(Arc::new(EntryTable::new(entries)))
}

/// The line under the buttons after the mock's scan, worded as Krokiet's.
pub fn mock_summary(table: &SharedTable) -> String {
    let files = table
        .0
        .iter()
        .filter(|(_, entry)| entry.kind == EntryKind::File)
        .count();
    format!(
        "Found {files} files in 0 ms, {} in total",
        cells::size(table.0.total_size())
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
        Task::run(move || Msg::FileSearchReady(Box::new(job::compute(&table, order, cache, &params, generation))))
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
        if let Some(error) = done.error {
            self.messages.push(error);
            return;
        }
        self.file_search.counts = done.counts;
        self.file_search.matching = done.rows.len();
        // Three million rows take their time to free: not on the window's thread.
        if let Some(old) = self
            .results
            .insert(Tool::FileSearch, done.rows)
            .filter(|old| old.len() > BIG_LIST)
        {
            std::thread::spawn(move || drop(old));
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
            FileSearchMsg::Toggle(Toggle::Exact) => params.exact_match = !params.exact_match,
            FileSearchMsg::Category(category) => params.categories = params.categories.toggled(category),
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

fn category_toggle(category: FileCategory, active: bool, count: usize) -> Element<Msg> {
    let key = format!("file-search-category-{}", category.index());
    let icon = Category::from_file_category(category).icon();
    let tint = if active {
        Category::from_file_category(category).color().to_hex()
    } else {
        INACTIVE_CATEGORY.to_owned()
    };
    Element::new(key.clone(), Role::Button)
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
        .on_press(Msg::FileSearch(FileSearchMsg::Category(category)))
        .child(colored_icon(format!("{key}-icon"), icon, tint, CATEGORY_ICON))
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
        .child(categories)
}

/// "Showing 12 of 185 entries": how many match the filter out of all; nothing before the first scan.
fn caption(app: &Krokiet) -> Option<Element<Msg>> {
    let total = app.file_search.table.as_ref().map(|table| table.0.len())?;
    Some(text(
        "file-search-caption",
        format!("Showing {} of {total} entries", app.file_search.matching),
        typography::BODY,
        color::ON_SURFACE,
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
        .with_children(caption(app))
}
