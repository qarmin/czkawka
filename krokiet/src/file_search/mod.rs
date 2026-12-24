mod actions;
mod focus;
mod model;
mod worker;

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    sync::{
        Arc, RwLock,
        atomic::{AtomicU64, Ordering},
        mpsc::{Sender, channel},
    },
};

use czkawka_core::tools::{
    disk_usage::category::{CATEGORY_COUNT, FileCategory},
    file_search::{
        entry::EntryTable,
        filter::{CategorySet, FilterParams, TextMode},
        sort::{SortKey, SortOrder},
    },
};
use humansize::{BINARY, format_size};
use log::error;
use slint::{ComponentHandle, ModelRc, VecModel};

use crate::{
    FileSearchChip, FileSearchColumn, FileSearchState, MainWindow, PopupRequest, SelectMode,
    disk_usage::category_name,
    file_search::{
        model::{ClickMode, FileSearchModel},
        worker::{Job, Outcome},
    },
    flk,
};

pub(crate) struct FileSearchView {
    model: Rc<FileSearchModel>,
    chips: Rc<VecModel<FileSearchChip>>,
    jobs: Sender<Job>,
    generation: Arc<AtomicU64>,
    categories: Cell<CategorySet>,
    category_counts: Cell<[usize; CATEGORY_COUNT]>,
    total_entries: Cell<usize>,
}

thread_local! {
    static VIEW: RefCell<Option<Rc<FileSearchView>>> = const { RefCell::new(None) };
}

fn with_view(action: impl FnOnce(&FileSearchView)) {
    let view = VIEW.with(|view| view.borrow().clone());
    if let Some(view) = view {
        action(&view);
    }
}

pub(crate) fn connect_file_search(app: &MainWindow) {
    let (jobs, receiver) = channel();
    let generation = Arc::new(AtomicU64::new(0));
    worker::spawn(receiver, Arc::clone(&generation), app.as_weak());

    let view = Rc::new(FileSearchView {
        model: Rc::new(FileSearchModel::default()),
        chips: Rc::new(VecModel::default()),
        jobs,
        generation,
        categories: Cell::new(CategorySet::default()),
        category_counts: Cell::new([0; CATEGORY_COUNT]),
        total_entries: Cell::new(0),
    });
    let state = app.global::<FileSearchState>();
    state.set_rows(ModelRc::from(Rc::clone(&view.model)));
    state.set_chips(ModelRc::from(Rc::clone(&view.chips)));
    view.rebuild_chips();
    VIEW.with(|slot| *slot.borrow_mut() = Some(view));

    connect_filter_callbacks(app);
    connect_selection_callbacks(app);
    connect_action_callbacks(app);
}

/// Called on the UI thread when a scan finished.
pub(crate) fn show_results(app: &MainWindow, table: EntryTable) {
    with_view(|view| {
        view.total_entries.set(count_alive(&table));
        view.model.set_table(Arc::new(RwLock::new(table)));
        view.refilter(app);
    });
}

fn apply_outcome(app: &MainWindow, generation: u64, outcome: Outcome) {
    with_view(|view| {
        if generation != view.generation.load(Ordering::Acquire) {
            return;
        }
        let state = app.global::<FileSearchState>();
        match outcome {
            Outcome::InvalidPattern => state.set_regex_invalid(true),
            Outcome::Ready(result) => {
                state.set_regex_invalid(false);
                view.category_counts.set(result.category_counts);
                view.model.set_indices(result.indices);
                view.rebuild_chips();
                view.update_status(app);
            }
        }
    });
}

fn count_alive(table: &EntryTable) -> usize {
    table.iter().filter(|(_, entry)| !entry.removed).count()
}

fn sort_key(column: FileSearchColumn) -> SortKey {
    match column {
        FileSearchColumn::Name => SortKey::Name,
        FileSearchColumn::Path => SortKey::Path,
        FileSearchColumn::Size => SortKey::Size,
        FileSearchColumn::Modified => SortKey::Modified,
        FileSearchColumn::Category => SortKey::Category,
    }
}

const fn sorts_descending_first(column: FileSearchColumn) -> bool {
    matches!(column, FileSearchColumn::Size | FileSearchColumn::Modified)
}

impl FileSearchView {
    fn recount_entries(&self) {
        if let Some(table) = self.model.table() {
            self.total_entries
                .set(count_alive(&table.read().expect("Table lock poisoned")));
        }
    }

    fn refilter(&self, app: &MainWindow) {
        let Some(table) = self.model.table() else {
            return;
        };
        let state = app.global::<FileSearchState>();
        let params = FilterParams {
            text: state.get_query().to_string(),
            text_mode: if state.get_regex() {
                TextMode::Regex
            } else {
                TextMode::Plain
            },
            case_sensitive: state.get_case_sensitive(),
            match_full_path: state.get_full_path(),
            exact_match: state.get_exact_match(),
            categories: self.categories.get(),
        };
        let order = SortOrder {
            key: sort_key(state.get_sort_column()),
            descending: state.get_sort_descending(),
        };
        let generation = self.generation.fetch_add(1, Ordering::AcqRel) + 1;
        state.set_has_results(true);
        if let Err(e) = self.jobs.send(Job {
            generation,
            params,
            order,
            table,
        }) {
            error!("The file search filter thread is gone: {e}");
        }
    }

    fn rebuild_chips(&self) {
        let counts = self.category_counts.get();
        let selected = self.categories.get();
        let chips = FileCategory::ALL
            .iter()
            .map(|&category| FileSearchChip {
                name: category_name(category).into(),
                count_text: counts
                    .get(category as usize)
                    .copied()
                    .unwrap_or_default()
                    .to_string()
                    .into(),
                color: {
                    let [red, green, blue] = category.filter_color();
                    slint::Color::from_rgb_u8(red, green, blue)
                },
                active: selected.contains(category),
            })
            .collect::<Vec<_>>();
        self.chips.set_vec(chips);
    }

    fn update_status(&self, app: &MainWindow) {
        let state = app.global::<FileSearchState>();
        let shown = slint::Model::row_count(&*self.model);
        state.set_status_text(flk!("file_search_status", shown = shown, total = self.total_entries.get()).into());
        let summary = self.model.summary();
        state.set_has_selected(summary.count > 0);
        state.set_selected_text(
            flk!(
                "file_search_selected",
                count = summary.count,
                size = format_size(summary.bytes, BINARY)
            )
            .into(),
        );
    }

    fn click(&self, row: usize, mode: ClickMode) {
        self.model.click(row, mode);
    }

    fn toggle_checked(&self, app: &MainWindow, row: usize) {
        self.model.toggle_checked(row);
        self.update_status(app);
    }

    fn toggle_checked_on_focused(&self, app: &MainWindow) {
        self.model.toggle_checked_on_focused();
        self.update_status(app);
    }
}

fn connect_filter_callbacks(app: &MainWindow) {
    let state = app.global::<FileSearchState>();

    let weak = app.as_weak();
    state.on_filter_changed(move || {
        let app = weak.upgrade().expect("MainWindow dropped while callback is still live");
        with_view(|view| view.refilter(&app));
    });

    let weak = app.as_weak();
    state.on_chip_toggled(move |index, control| {
        let app = weak.upgrade().expect("MainWindow dropped while callback is still live");
        with_view(|view| {
            if let Some(&category) = usize::try_from(index)
                .ok()
                .and_then(|index| FileCategory::ALL.get(index))
            {
                view.categories.set(view.categories.get().clicked(category, control));
                view.rebuild_chips();
                view.refilter(&app);
            }
        });
    });

    let weak = app.as_weak();
    state.on_sort_clicked(move |column| {
        let app = weak.upgrade().expect("MainWindow dropped while callback is still live");
        let state = app.global::<FileSearchState>();
        if state.get_sort_column() == column {
            state.set_sort_descending(!state.get_sort_descending());
        } else {
            state.set_sort_column(column);
            state.set_sort_descending(sorts_descending_first(column));
        }
        with_view(|view| view.refilter(&app));
    });
}

fn connect_selection_callbacks(app: &MainWindow) {
    let state = app.global::<FileSearchState>();

    state.on_row_clicked(move |row, shift, control| {
        let mode = if shift {
            ClickMode::Range
        } else if control {
            ClickMode::Toggle
        } else {
            ClickMode::Replace
        };
        with_view(|view| view.click(usize::try_from(row).unwrap_or_default(), mode));
    });

    state.on_focus_all(|| with_view(|view| view.model.focus_all()));

    let weak = app.as_weak();
    state.on_row_checked_toggled(move |row| {
        let app = weak.upgrade().expect("MainWindow dropped while callback is still live");
        with_view(|view| view.toggle_checked(&app, usize::try_from(row).unwrap_or_default()));
    });

    let weak = app.as_weak();
    state.on_toggle_checked_on_focused(move || {
        let app = weak.upgrade().expect("MainWindow dropped while callback is still live");
        with_view(|view| view.toggle_checked_on_focused(&app));
    });
}

fn connect_action_callbacks(app: &MainWindow) {
    let state = app.global::<FileSearchState>();

    state.on_open_row(|row| with_view(|view| view.open_row(usize::try_from(row).unwrap_or_default(), false)));
    state.on_open_row_parent(|row| with_view(|view| view.open_row(usize::try_from(row).unwrap_or_default(), true)));
    state.on_copy_row_path(|row| with_view(|view| view.copy_row_path(usize::try_from(row).unwrap_or_default())));
}

/// Select, Deselect all and Invert selection of the shared select popup; they act on the checkboxes.
pub(crate) fn select(app: &MainWindow, mode: SelectMode) {
    with_view(|view| {
        match mode {
            SelectMode::SelectAll => view.model.check_all(),
            SelectMode::UnselectAll => view.model.uncheck_all(),
            SelectMode::InvertSelection => view.model.invert_checked(),
            _ => return,
        }
        view.update_status(app);
    });
}

pub(crate) fn prepare_confirmation(app: &MainWindow, request: PopupRequest) {
    with_view(|view| view.prepare_confirmation(app, request));
}

pub(crate) fn delete_selected(app: &MainWindow, remove_to_trash: bool) {
    with_view(|view| view.delete_selected(app, remove_to_trash));
}
