mod actions;
mod model;
mod scan;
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
        Info,
        entry::EntryTable,
        filter::{CategorySet, FilterParams, TextMode},
        sort::{SortKey, SortOrder},
    },
};
use log::error;
pub(crate) use scan::scan_file_search;
use slint::{ComponentHandle, ModelRc, VecModel};

use crate::{
    FileSearchChip, FileSearchState, MainWindow,
    file_search::{
        actions::PendingDelete,
        model::{FileSearchModel, category_color},
        worker::{Job, Outcome},
    },
    flc,
    scan_runner::fmt_size,
};

const SORT_NAME: i32 = 0;
const SORT_SIZE: i32 = 1;
const SORT_MODIFIED: i32 = 2;
const SORT_PATH: i32 = 3;

struct FileSearchView {
    model: Rc<FileSearchModel>,
    chips: Rc<VecModel<FileSearchChip>>,
    jobs: Sender<Job>,
    generation: Arc<AtomicU64>,
    categories: Cell<CategorySet>,
    category_counts: Cell<[usize; CATEGORY_COUNT]>,
    total_entries: Cell<usize>,
    files_found: Cell<usize>,
    pending_delete: RefCell<Option<PendingDelete>>,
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

pub(crate) fn file_count() -> usize {
    VIEW.with(|view| view.borrow().as_ref().map_or(0, |view| view.files_found.get()))
}

pub(crate) fn show_results(win: &MainWindow, table: EntryTable, info: &Info) {
    with_view(|view| {
        view.files_found.set(info.number_of_files);
        view.total_entries.set(count_alive(&table));
        view.model.set_table(Arc::new(RwLock::new(table)));
        view.refilter(win);
    });
}

pub(crate) fn clear_results(win: &MainWindow) {
    with_view(|view| {
        view.generation.fetch_add(1, Ordering::AcqRel);
        view.files_found.set(0);
        view.total_entries.set(0);
        view.category_counts.set([0; CATEGORY_COUNT]);
        view.model.clear();
        view.rebuild_chips();
    });
    let state = win.global::<FileSearchState>();
    state.set_has_results(false);
    state.set_has_selected(false);
    state.set_status_text("".into());
}

pub(crate) fn wire_file_search(win: &MainWindow) {
    let (jobs, receiver) = channel();
    let generation = Arc::new(AtomicU64::new(0));
    worker::spawn(receiver, Arc::clone(&generation), win.as_weak());

    let view = Rc::new(FileSearchView {
        model: Rc::new(FileSearchModel::default()),
        chips: Rc::new(VecModel::default()),
        jobs,
        generation,
        categories: Cell::new(CategorySet::default()),
        category_counts: Cell::new([0; CATEGORY_COUNT]),
        total_entries: Cell::new(0),
        files_found: Cell::new(0),
        pending_delete: RefCell::new(None),
    });
    let state = win.global::<FileSearchState>();
    state.set_rows(ModelRc::from(Rc::clone(&view.model)));
    state.set_chips(ModelRc::from(Rc::clone(&view.chips)));
    view.rebuild_chips();
    VIEW.with(|slot| *slot.borrow_mut() = Some(view));

    connect_filter_callbacks(win);
    connect_selection_callbacks(win);
}

fn apply_outcome(win: &MainWindow, generation: u64, outcome: Outcome) {
    with_view(|view| {
        if generation != view.generation.load(Ordering::Acquire) {
            return;
        }
        let state = win.global::<FileSearchState>();
        match outcome {
            Outcome::InvalidPattern => state.set_regex_invalid(true),
            Outcome::Ready(result) => {
                state.set_regex_invalid(false);
                state.set_has_results(true);
                view.category_counts.set(result.category_counts);
                view.model.set_indices(result.indices);
                view.rebuild_chips();
                view.update_status(win);
            }
        }
    });
}

fn count_alive(table: &EntryTable) -> usize {
    table.iter().filter(|(_, entry)| !entry.removed).count()
}

fn sort_key(key: i32) -> SortKey {
    match key {
        SORT_NAME => SortKey::Name,
        SORT_MODIFIED => SortKey::Modified,
        SORT_PATH => SortKey::Path,
        _ => SortKey::Size,
    }
}

const fn sorts_descending_first(key: i32) -> bool {
    matches!(key, SORT_SIZE | SORT_MODIFIED)
}

impl FileSearchView {
    fn recount_entries(&self) {
        if let Some(table) = self.model.table() {
            self.total_entries
                .set(count_alive(&table.read().expect("Table lock poisoned")));
        }
    }

    fn refilter(&self, win: &MainWindow) {
        let Some(table) = self.model.table() else {
            return;
        };
        let state = win.global::<FileSearchState>();
        let params = FilterParams {
            text: state.get_query().to_string(),
            text_mode: if state.get_regex() {
                TextMode::Regex
            } else {
                TextMode::Plain
            },
            case_sensitive: state.get_case_sensitive(),
            match_full_path: state.get_full_path(),
            exact_match: false,
            categories: self.categories.get(),
        };
        let order = SortOrder {
            key: sort_key(state.get_sort_key()),
            descending: state.get_sort_descending(),
        };
        let generation = self.generation.fetch_add(1, Ordering::AcqRel) + 1;
        if let Err(e) = self.jobs.send(Job {
            generation,
            params,
            order,
            table,
        }) {
            error!("File search: the filter thread is gone: {e}");
        }
    }

    fn rebuild_chips(&self) {
        let counts = self.category_counts.get();
        let selected = self.categories.get();
        let chips = FileCategory::ALL
            .iter()
            .map(|&category| FileSearchChip {
                count_text: counts
                    .get(category as usize)
                    .copied()
                    .unwrap_or_default()
                    .to_string()
                    .into(),
                color: category_color(category),
                active: selected.contains(category),
            })
            .collect::<Vec<_>>();
        self.chips.set_vec(chips);
    }

    fn update_status(&self, win: &MainWindow) {
        let state = win.global::<FileSearchState>();
        let shown = slint::Model::row_count(&*self.model);
        state.set_status_text(flc!("file_search_status", shown = shown, total = self.total_entries.get()).into());
        let summary = self.model.summary();
        state.set_has_selected(summary.count > 0);
        state.set_selected_text(
            flc!(
                "file_search_selected",
                count = summary.count,
                size = fmt_size(summary.bytes)
            )
            .into(),
        );
    }
}

fn connect_filter_callbacks(win: &MainWindow) {
    let state = win.global::<FileSearchState>();

    let weak = win.as_weak();
    state.on_filter_changed(move || {
        let win = weak.upgrade().expect("MainWindow dropped in on_filter_changed");
        with_view(|view| view.refilter(&win));
    });

    let weak = win.as_weak();
    state.on_chip_toggled(move |index| {
        let win = weak.upgrade().expect("MainWindow dropped in on_chip_toggled");
        with_view(|view| {
            if let Some(&category) = usize::try_from(index)
                .ok()
                .and_then(|index| FileCategory::ALL.get(index))
            {
                view.categories.set(view.categories.get().toggled(category));
                view.rebuild_chips();
                view.refilter(&win);
            }
        });
    });

    let weak = win.as_weak();
    state.on_sort_selected(move |key| {
        let win = weak.upgrade().expect("MainWindow dropped in on_sort_selected");
        let state = win.global::<FileSearchState>();
        if state.get_sort_key() == key {
            state.set_sort_descending(!state.get_sort_descending());
        } else {
            state.set_sort_key(key);
            state.set_sort_descending(sorts_descending_first(key));
        }
        with_view(|view| view.refilter(&win));
    });
}

fn connect_selection_callbacks(win: &MainWindow) {
    let state = win.global::<FileSearchState>();

    let weak = win.as_weak();
    state.on_row_tapped(move |row| {
        let win = weak.upgrade().expect("MainWindow dropped in on_row_tapped");
        let row = usize::try_from(row).unwrap_or_default();
        with_view(|view| {
            if win.global::<FileSearchState>().get_has_selected() {
                view.model.toggle(row);
                view.update_status(&win);
            } else {
                view.show_menu(&win, row);
            }
        });
    });

    let weak = win.as_weak();
    state.on_row_long_pressed(move |row| {
        let win = weak.upgrade().expect("MainWindow dropped in on_row_long_pressed");
        with_view(|view| {
            view.model.toggle(usize::try_from(row).unwrap_or_default());
            view.update_status(&win);
        });
    });

    let weak = win.as_weak();
    state.on_select_all_visible(move || {
        let win = weak.upgrade().expect("MainWindow dropped in on_select_all_visible");
        with_view(|view| {
            view.model.select_all();
            view.update_status(&win);
        });
    });

    let weak = win.as_weak();
    state.on_clear_selection(move || {
        let win = weak.upgrade().expect("MainWindow dropped in on_clear_selection");
        with_view(|view| {
            view.model.unselect_all();
            view.update_status(&win);
        });
    });

    let weak = win.as_weak();
    state.on_request_delete(move || {
        let win = weak.upgrade().expect("MainWindow dropped in on_request_delete");
        with_view(|view| view.request_delete(&win));
    });

    let weak = win.as_weak();
    state.on_confirm_delete(move || {
        let win = weak.upgrade().expect("MainWindow dropped in on_confirm_delete");
        with_view(|view| view.confirm_delete(&win));
    });

    let weak = win.as_weak();
    state.on_cancel_delete(move || {
        let win = weak.upgrade().expect("MainWindow dropped in on_cancel_delete");
        with_view(|view| view.cancel_delete(&win));
    });
}
