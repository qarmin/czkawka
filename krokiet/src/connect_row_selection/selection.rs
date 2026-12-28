use std::{
    collections::HashMap,
    hash::{Hash, Hasher},
    mem,
    sync::{LazyLock, RwLock, RwLockReadGuard, RwLockWriteGuard},
};

use czkawka_core::TOOLS_NUMBER;
use log::trace;
use slint::{ComponentHandle, Model, ModelRc, VecModel};

use crate::{
    ActiveTab, Callabler, GuiState, MainWindow, RowSelectItemsWithShiftRequest, SingleMainListModel,
    connect_external_programs::{refresh_available_state, set_available_state},
    connect_row_selection::checker::change_number_of_enabled_items,
};

const SELECTED_ROWS_LIMIT: usize = 1000;

#[derive(Debug, Default, Clone)]
pub(crate) struct SelectionData {
    // Should be always valid
    number_of_selected_rows: usize,
    // Needs to be empty, when exceeded limit
    selected_rows: Vec<usize>,
    // If exceeded limit, then we need to reload entire model, because it should be faster that changing each row
    exceeded_limit: bool,
}

pub(crate) static TOOLS_SELECTION: LazyLock<RwLock<HashMap<ActiveTab, SelectionData>>> =
    LazyLock::new(|| RwLock::new(HashMap::new()));

// Tabs without their own selection data(e.g. file search) have no highlighted rows here
pub(crate) fn get_number_of_highlighted_rows(active_tab: ActiveTab) -> usize {
    get_read_selection_lock()
        .get(&active_tab)
        .map_or(0, |selection| selection.number_of_selected_rows)
}

// Indexes are sorted
pub(crate) fn get_highlighted_rows(active_tab: ActiveTab, model: &ModelRc<SingleMainListModel>) -> Vec<usize> {
    let lock = get_read_selection_lock();
    let Some(selection) = lock.get(&active_tab) else {
        return Vec::new();
    };
    if !selection.exceeded_limit {
        return selection.selected_rows.clone();
    }
    model
        .iter()
        .enumerate()
        .filter_map(|(idx, e)| e.focused_row.then_some(idx))
        .collect()
}

pub(crate) fn reset_selection(app: &MainWindow, active_tab: ActiveTab, reset_all_selection: bool) {
    if reset_all_selection {
        let mut lock = get_write_selection_lock();
        let keys = lock.keys().copied().collect::<Vec<_>>();
        let selection = lock
            .get_mut(&active_tab)
            .unwrap_or_else(|| panic!("Failed to get selection data for tab {active_tab:?} - {keys:?}"));
        selection.selected_rows.clear();
        selection.number_of_selected_rows = 0;
        selection.exceeded_limit = false;
    }

    app.invoke_reset_selection(active_tab);
    refresh_available_state(app);
}

// E.g. when sorting things, selected rows in vector, may be invalid
// So we need to recalculate them
pub(crate) fn recalculate_small_selection_if_needed(model: &ModelRc<SingleMainListModel>, active_tab: ActiveTab) {
    let mut lock = get_write_selection_lock();
    let keys = lock.keys().copied().collect::<Vec<_>>();
    let selection = lock
        .get_mut(&active_tab)
        .unwrap_or_else(|| panic!("Failed to get selection data for tab {active_tab:?} - {keys:?}"));

    if selection.exceeded_limit || selection.selected_rows.is_empty() {
        return;
    }

    let selection_not_changed = selection.selected_rows.iter().all(|e| {
        let model_data = model.row_data(*e).unwrap_or_else(|| {
            panic!(
                "Failed to get row data with id {}, with model {} items",
                e,
                model.row_count()
            )
        });
        model_data.focused_row
    });

    if selection_not_changed {
        return;
    }

    selection.selected_rows = model
        .iter()
        .enumerate()
        .filter_map(|(idx, e)| if e.focused_row { Some(idx) } else { None })
        .collect();
}

pub(crate) fn initialize_selection_struct() {
    let tools: [ActiveTab; TOOLS_NUMBER] = [
        ActiveTab::DuplicateFiles,
        ActiveTab::EmptyFolders,
        ActiveTab::BigFiles,
        ActiveTab::EmptyFiles,
        ActiveTab::TemporaryFiles,
        ActiveTab::SimilarImages,
        ActiveTab::SimilarVideos,
        ActiveTab::SimilarMusic,
        ActiveTab::InvalidSymlinks,
        ActiveTab::BrokenFiles,
        ActiveTab::BadExtensions,
        ActiveTab::BadNames,
        ActiveTab::ExifRemover,
        ActiveTab::VideoOptimizer,
    ];

    let map: HashMap<_, _> = tools.into_iter().map(|tool| (tool, SelectionData::default())).collect();
    let mut tool = TOOLS_SELECTION.write().expect("Failed to get write selection lock");
    if cfg!(test) {
        // Tests run in parallel and share this map, so one must not clear the selection of another
        if tool.is_empty() {
            *tool = map;
        }
    } else {
        let data = mem::replace(&mut *tool, map);
        assert!(
            data.is_empty(),
            "Selection data is already initialized, but it should be empty"
        );
    }
}

fn get_read_selection_lock() -> RwLockReadGuard<'static, HashMap<ActiveTab, SelectionData>> {
    TOOLS_SELECTION
        .read()
        .expect("Selection data is not initialized or is poisoned")
}
fn get_write_selection_lock() -> RwLockWriteGuard<'static, HashMap<ActiveTab, SelectionData>> {
    TOOLS_SELECTION
        .write()
        .expect("Selection data is not initialized or is poisoned")
}

impl Hash for ActiveTab {
    fn hash<H: Hasher>(&self, state: &mut H) {
        (*self as u8).hash(state);
    }
}
impl Eq for ActiveTab {}

fn validate_selection_and_model(selection: &SelectionData, model: &ModelRc<SingleMainListModel>) {
    assert!(
        selection.number_of_selected_rows == selection.selected_rows.len() || selection.exceeded_limit,
        "Number of selected rows {} should be equal to length of selected rows vector {} if not exceeded limit",
        selection.number_of_selected_rows,
        selection.selected_rows.len()
    );
    assert!(
        model.row_count() >= selection.number_of_selected_rows,
        "Number of model items {} should be bigger than number of selected items {}",
        model.row_count(),
        selection.number_of_selected_rows
    );
}

pub(crate) fn connect_select_all_rows(app: &MainWindow) {
    let a = app.as_weak();
    app.global::<Callabler>().on_row_select_all(move || {
        trace!("Clicked select all");
        let app = a.upgrade().expect("Failed to upgrade app :(");
        let active_tab = app.global::<GuiState>().get_active_tab();

        let mut lock = get_write_selection_lock();
        let selection = lock.get_mut(&active_tab).expect("Failed to get selection data");
        let model = active_tab.get_tool_model(&app);

        validate_selection_and_model(selection, &model);
        if let Some(new_model) = rows_select_all_by_mode(selection, &model) {
            validate_selection_and_model(selection, &new_model);
            active_tab.set_tool_model(&app, new_model);
        }
        set_available_state(&app, active_tab, selection.number_of_selected_rows);
    });
}

pub(crate) fn reverse_single_unique_item(app: &MainWindow) {
    let a = app.as_weak();
    app.global::<Callabler>().on_row_reverse_single_unique_item(move |id| {
        trace!("Clicked reverse single unique item");
        let app = a.upgrade().expect("Failed to upgrade app :(");
        let active_tab = app.global::<GuiState>().get_active_tab();
        let mut lock = get_write_selection_lock();
        let selection = lock.get_mut(&active_tab).expect("Failed to get selection data");

        {
            let model = active_tab.get_tool_model(&app);
            validate_selection_and_model(selection, &model);

            if let Some(new_model) = rows_deselect_all_by_mode(selection, &model) {
                active_tab.set_tool_model(&app, new_model);
            }
        }

        // needs to get model again, because it could be replaced
        let model = active_tab.get_tool_model(&app);
        reverse_selection_of_item_with_id(selection, &model, id as usize);
        validate_selection_and_model(selection, &model);
        set_available_state(&app, active_tab, selection.number_of_selected_rows);
    });
}

pub(crate) fn reverse_checked_on_selection(app: &MainWindow) {
    let a = app.as_weak();
    app.global::<Callabler>().on_row_reverse_checked_selection(move || {
        trace!("Clicked reverse checked on selection");
        let app = a.upgrade().expect("Failed to upgrade app :(");
        let active_tab = app.global::<GuiState>().get_active_tab();
        let mut lock = get_write_selection_lock();
        let selection = lock.get_mut(&active_tab).expect("Failed to get selection data");
        let model = active_tab.get_tool_model(&app);

        validate_selection_and_model(selection, &model);

        let (checked_items, unchecked_items, new_model) = rows_reverse_checked_selection(selection, &model);
        if let Some(new_model) = new_model {
            active_tab.set_tool_model(&app, new_model);
        }

        change_number_of_enabled_items(&app, active_tab, checked_items as i64 - unchecked_items as i64);
        validate_selection_and_model(selection, &active_tab.get_tool_model(&app));
    });
}
pub(crate) fn reverse_selection_on_specific_item(app: &MainWindow) {
    let a = app.as_weak();
    app.global::<Callabler>().on_row_reverse_item_selection(move |id| {
        trace!("Clicked reverse selection on specific item");
        let app = a.upgrade().expect("Failed to upgrade app :(");
        let active_tab = app.global::<GuiState>().get_active_tab();
        let mut lock = get_write_selection_lock();
        let selection = lock.get_mut(&active_tab).expect("Failed to get selection data");
        let model = active_tab.get_tool_model(&app);
        validate_selection_and_model(selection, &model);
        reverse_selection_of_item_with_id(selection, &model, id as usize);
        validate_selection_and_model(selection, &model);
        set_available_state(&app, active_tab, selection.number_of_selected_rows);
    });
}

pub(crate) fn select_items_with_shift(app: &MainWindow) {
    let a = app.as_weak();
    app.global::<Callabler>()
        .on_row_select_items_with_shift(move |request| {
            let RowSelectItemsWithShiftRequest { start_idx, end_idx } = request;
            trace!("Clicked select items with shift");
            let app = a.upgrade().expect("Failed to upgrade app :(");
            let active_tab = app.global::<GuiState>().get_active_tab();
            let mut lock = get_write_selection_lock();
            let selection = lock.get_mut(&active_tab).expect("Failed to get selection data");
            let model = active_tab.get_tool_model(&app);

            assert!(start_idx >= 0);
            assert!(end_idx >= 0);
            assert!((start_idx as usize) < model.row_count());
            assert!((end_idx as usize) < model.row_count());

            validate_selection_and_model(selection, &model);
            if let Some(new_model) =
                row_select_items_with_shift(selection, &model, (start_idx as usize, end_idx as usize))
            {
                validate_selection_and_model(selection, &new_model);
                active_tab.set_tool_model(&app, new_model);
            }
            set_available_state(&app, active_tab, selection.number_of_selected_rows);
        });
}

//
// Deselect
//

fn rows_deselect_all_by_mode(
    selection: &mut SelectionData,
    model: &ModelRc<SingleMainListModel>,
) -> Option<ModelRc<SingleMainListModel>> {
    let new_model = if selection.exceeded_limit {
        Some(rows_deselect_all_selected_by_replacing_models(model))
    } else if !selection.selected_rows.is_empty() {
        rows_deselect_all_selected_one_by_one(model, selection);
        None
    } else {
        assert_ne!(model.row_count(), 0);
        None
    };

    selection.selected_rows.clear();
    selection.exceeded_limit = false;
    selection.number_of_selected_rows = 0;

    new_model
}

fn rows_deselect_all_selected_one_by_one(model: &ModelRc<SingleMainListModel>, selection: &SelectionData) {
    for id in &selection.selected_rows {
        let mut model_data = model.row_data(*id).unwrap_or_else(|| {
            panic!(
                "Failed to get row data with id {id}, with model {} items",
                model.row_count()
            )
        });
        assert!(model_data.focused_row);
        model_data.focused_row = false;
        model.set_row_data(*id, model_data);
    }
}

fn rows_deselect_all_selected_by_replacing_models(
    model: &ModelRc<SingleMainListModel>,
) -> ModelRc<SingleMainListModel> {
    let new_model = model
        .iter()
        .map(|mut row| {
            row.focused_row = false;
            row
        })
        .collect::<Vec<_>>();
    ModelRc::new(VecModel::from(new_model))
}

//
// Select All
//
fn rows_select_all_by_mode(
    selection: &mut SelectionData,
    model: &ModelRc<SingleMainListModel>,
) -> Option<ModelRc<SingleMainListModel>> {
    assert!(
        model.row_count() >= selection.number_of_selected_rows,
        "Number of model items {} should be bigger than number of selected items {}",
        model.row_count(),
        selection.number_of_selected_rows
    );
    let new_model = if model.row_count() - selection.number_of_selected_rows > 100 {
        rows_select_all_by_replacing_models(selection, model)
    } else {
        rows_select_all_one_by_one(model);
        None
    };

    if model.row_count() > SELECTED_ROWS_LIMIT || selection.exceeded_limit {
        selection.exceeded_limit = true;
        selection.selected_rows.clear();
        selection.number_of_selected_rows = new_model
            .as_ref()
            .unwrap_or(model)
            .iter()
            .filter(|e| e.focused_row)
            .count();
    } else {
        selection.selected_rows = new_model
            .as_ref()
            .unwrap_or(model)
            .iter()
            .enumerate()
            .filter_map(|(idx, item)| if item.focused_row { Some(idx) } else { None })
            .collect();
        selection.number_of_selected_rows = selection.selected_rows.len();
    }

    new_model
}

fn rows_select_all_one_by_one(model: &ModelRc<SingleMainListModel>) {
    let items_to_update = model.iter().filter(|e| !e.focused_row && !e.header_row).count();
    trace!(
        "[FAST][ONE_BY_ONE] select all {}/{} items",
        items_to_update,
        model.row_count()
    );
    for id in 0..model.row_count() {
        let mut model_data = model.row_data(id).unwrap_or_else(|| {
            panic!(
                "Failed to get row data with id {id}, with model {} items",
                model.row_count()
            )
        });

        if model_data.header_row {
            continue;
        }

        if model_data.focused_row {
            continue;
        }

        model_data.focused_row = true;
        model.set_row_data(id, model_data);
    }
}

fn rows_select_all_by_replacing_models(
    selection: &SelectionData,
    model: &ModelRc<SingleMainListModel>,
) -> Option<ModelRc<SingleMainListModel>> {
    // May happen with simple models, but for more advanced with header rows, we need something like "selection.all_items_selected"
    if selection.number_of_selected_rows == model.row_count() {
        trace!(
            "[SLOW][REPLACE_MODEL], but no need to replace it - {} items both exists and selected",
            selection.number_of_selected_rows
        );
        return None;
    }
    trace!("[SLOW][REPLACE_MODEL] select all {} items", model.row_count());

    let new_model = model
        .iter()
        .map(|mut row| {
            row.focused_row = !row.header_row;
            row
        })
        .collect::<Vec<_>>();
    Some(ModelRc::new(VecModel::from(new_model)))
}

//
// Reverse selection and selecting
//
fn reverse_selection_of_item_with_id(selection: &mut SelectionData, model: &ModelRc<SingleMainListModel>, id: usize) {
    let mut model_data = model.row_data(id).unwrap_or_else(|| {
        panic!(
            "Failed to get row data with id {id}, with model {} items",
            model.row_count()
        )
    });

    if model_data.header_row {
        assert!(!model_data.focused_row);
        return;
    }

    let was_selected = model_data.focused_row;
    model_data.focused_row = !model_data.focused_row;
    model.set_row_data(id, model_data);

    if was_selected {
        assert!(selection.number_of_selected_rows > 0);
        if !selection.exceeded_limit {
            selection.selected_rows.retain(|&x| x != id);
        }
        selection.number_of_selected_rows -= 1;
    } else {
        if !selection.exceeded_limit {
            selection.selected_rows.push(id);
            selection.selected_rows.sort_unstable();
        }
        selection.number_of_selected_rows += 1;
    }
}

fn row_select_items_with_shift(
    selection: &mut SelectionData,
    model: &ModelRc<SingleMainListModel>,
    indexes: (usize, usize),
) -> Option<ModelRc<SingleMainListModel>> {
    let (smaller_idx, bigger_idx) = if indexes.0 < indexes.1 {
        (indexes.0, indexes.1)
    } else {
        (indexes.1, indexes.0)
    };

    if bigger_idx - smaller_idx > SELECTED_ROWS_LIMIT || selection.exceeded_limit {
        trace!("[SLOW][REPLACE_MODEL] selecting from {} items", model.row_count());
        // To not iterate twice over the same model, which may be slow, we check if we exceeded limit
        // This may not be 100% correct, because we may select only 501 items and 500 headers
        // But gains are bigger than selecting
        selection.exceeded_limit = bigger_idx - smaller_idx > SELECTED_ROWS_LIMIT;
        selection.selected_rows.clear();
        selection.number_of_selected_rows = 0;

        let new_model: Vec<_> = model
            .iter()
            .enumerate()
            .map(|(idx, mut row)| {
                row.focused_row = !row.header_row && (smaller_idx..=bigger_idx).contains(&idx);
                if row.focused_row {
                    selection.number_of_selected_rows += 1;
                    if !selection.exceeded_limit {
                        selection.selected_rows.push(idx);
                    }
                }
                row
            })
            .collect();

        Some(ModelRc::new(VecModel::from(new_model)))
    } else {
        trace!(
            "[FAST][ONE_BY_ONE] deselecting {} items, and later selecting, maybe {}/{} items",
            selection.selected_rows.len(),
            bigger_idx - smaller_idx,
            model.row_count()
        );
        // Deselect all previously selected rows, that are not in the range
        for idx in &selection.selected_rows {
            if !(smaller_idx..=bigger_idx).contains(idx) {
                let mut model_data = model.row_data(*idx).unwrap_or_else(|| {
                    panic!(
                        "Failed to get row data with id {idx}, with model {} items",
                        model.row_count()
                    )
                });
                assert!(model_data.focused_row); // Probably can be removed in future
                model_data.focused_row = false;
                model.set_row_data(*idx, model_data);
            }
        }

        // select new rows
        selection.number_of_selected_rows = 0;
        selection.selected_rows.clear();
        selection.exceeded_limit = false;

        for idx in smaller_idx..=bigger_idx {
            let mut model_data = model.row_data(idx).unwrap_or_else(|| {
                panic!(
                    "Failed to get row data with id {idx}, with model {} items",
                    model.row_count()
                )
            });

            // Every item in range is selected
            // We don't set this in if below, because this doesn't take in to account,
            // already selected items, that we don't deselect in above for loop
            if !model_data.header_row {
                selection.selected_rows.push(idx);
                selection.number_of_selected_rows += 1;
            }

            if !model_data.focused_row && !model_data.header_row {
                model_data.focused_row = true;
                model.set_row_data(idx, model_data);
            }
        }

        None
    }
}

fn rows_reverse_checked_selection(
    selection: &SelectionData,
    model: &ModelRc<SingleMainListModel>,
) -> (u64, u64, Option<ModelRc<SingleMainListModel>>) {
    let (mut checked_items, mut unchecked_items) = (0, 0);

    if selection.exceeded_limit {
        trace!("[SLOW][REPLACE_MODEL] reverse checked selection(SPACE)");
        let new_model = model
            .iter()
            .map(|mut row| {
                if row.focused_row {
                    assert!(!row.header_row); // Header row should not be selected
                    row.checked = !row.checked;
                    if row.checked {
                        checked_items += 1;
                    } else {
                        unchecked_items += 1;
                    }
                }
                row
            })
            .collect::<Vec<_>>();
        return (
            checked_items,
            unchecked_items,
            Some(ModelRc::new(VecModel::from(new_model))),
        );
    } else if !selection.selected_rows.is_empty() {
        trace!("[FAST][ONE_BY_ONE] reverse selection(SPACE)");
        for id in &selection.selected_rows {
            let mut model_data = model.row_data(*id).unwrap_or_else(|| {
                panic!(
                    "Failed to get row data with id {id}, with model {} items",
                    model.row_count()
                )
            });
            assert!(model_data.focused_row);
            assert!(!model_data.header_row);
            model_data.checked = !model_data.checked;
            if model_data.checked {
                checked_items += 1;
            } else {
                unchecked_items += 1;
            }
            model.set_row_data(*id, model_data);
        }
    }
    (checked_items, unchecked_items, None)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{common::create_model_from_model_vec, test_common::get_model_vec};

    #[test]
    fn rows_deselect_all_by_mode_with_exceeded_limit() {
        let mut model = get_model_vec(3);
        model[0].focused_row = true;
        model[1].focused_row = true;
        let model = create_model_from_model_vec(&model);

        let mut selection = SelectionData {
            number_of_selected_rows: 2,
            selected_rows: vec![0, 1],
            exceeded_limit: true,
        };

        let new_model = rows_deselect_all_by_mode(&mut selection, &model);

        assert!(new_model.is_some());
        let new_model = new_model.unwrap();
        assert!(!new_model.row_data(0).unwrap().focused_row);
        assert!(!new_model.row_data(1).unwrap().focused_row);
        assert!(!new_model.row_data(2).unwrap().focused_row);
        assert!(selection.selected_rows.is_empty());
        assert!(!selection.exceeded_limit);
        assert_eq!(selection.number_of_selected_rows, 0);
    }

    #[test]
    fn rows_deselect_all_by_mode_with_selected_rows() {
        let mut model = get_model_vec(3);
        model[0].focused_row = true;
        model[1].focused_row = true;
        let model = create_model_from_model_vec(&model);

        let mut selection = SelectionData {
            number_of_selected_rows: 2,
            selected_rows: vec![0, 1],
            exceeded_limit: false,
        };

        let new_model = rows_deselect_all_by_mode(&mut selection, &model);

        assert!(new_model.is_none());
        assert!(!model.row_data(0).unwrap().focused_row);
        assert!(!model.row_data(1).unwrap().focused_row);
        assert!(!model.row_data(2).unwrap().focused_row);
        assert!(selection.selected_rows.is_empty());
        assert!(!selection.exceeded_limit);
        assert_eq!(selection.number_of_selected_rows, 0);
    }

    #[test]
    fn rows_deselect_all_by_mode_with_no_selected_rows() {
        let model = get_model_vec(3);
        let model = create_model_from_model_vec(&model);

        let mut selection = SelectionData {
            number_of_selected_rows: 0,
            selected_rows: Vec::new(),
            exceeded_limit: false,
        };

        let new_model = rows_deselect_all_by_mode(&mut selection, &model);

        assert!(new_model.is_none());
        assert!(!model.row_data(0).unwrap().focused_row);
        assert!(!model.row_data(1).unwrap().focused_row);
        assert!(!model.row_data(2).unwrap().focused_row);
        assert!(selection.selected_rows.is_empty());
        assert!(!selection.exceeded_limit);
        assert_eq!(selection.number_of_selected_rows, 0);
    }

    #[test]
    fn rows_select_all_by_mode_with_few_selected_rows() {
        let mut model = get_model_vec(3);
        model[0].focused_row = true;

        let model = create_model_from_model_vec(&model);

        let mut selection = SelectionData {
            number_of_selected_rows: 1,
            selected_rows: vec![0],
            exceeded_limit: false,
        };

        let new_model = rows_select_all_by_mode(&mut selection, &model);

        assert!(new_model.is_none());
        assert!(model.row_data(0).unwrap().focused_row);
        assert!(model.row_data(1).unwrap().focused_row);
        assert!(model.row_data(2).unwrap().focused_row);
        assert_eq!(selection.selected_rows, vec![0, 1, 2]);
        assert!(!selection.exceeded_limit);
        assert_eq!(selection.number_of_selected_rows, 3);
    }

    #[test]
    fn rows_select_all_by_mode_with_header_rows() {
        let mut model = get_model_vec(5);
        model[0].header_row = true;
        model[3].header_row = true;
        let model = create_model_from_model_vec(&model);

        let mut selection = SelectionData {
            number_of_selected_rows: 0,
            selected_rows: Vec::new(),
            exceeded_limit: false,
        };

        let new_model = rows_select_all_by_mode(&mut selection, &model);

        assert!(new_model.is_none());
        assert!(!model.row_data(0).unwrap().focused_row); // header row
        assert!(model.row_data(1).unwrap().focused_row);
        assert!(model.row_data(2).unwrap().focused_row);
        assert!(!model.row_data(3).unwrap().focused_row); // header row
        assert!(model.row_data(4).unwrap().focused_row);
        assert_eq!(selection.selected_rows, vec![1, 2, 4]);
        assert!(!selection.exceeded_limit);
        assert_eq!(selection.number_of_selected_rows, 3);
    }

    #[test]
    fn rows_select_all_by_mode_with_exceeded_limit() {
        let mut model = get_model_vec(500);
        model[11].header_row = true;
        let model = create_model_from_model_vec(&model);

        let mut selection = SelectionData {
            number_of_selected_rows: 0,
            selected_rows: Vec::new(),
            exceeded_limit: true,
        };

        let new_model = rows_select_all_by_mode(&mut selection, &model);

        assert!(new_model.is_some());
        let new_model = new_model.unwrap();
        for idx in 0..new_model.row_count() {
            if idx == 11 {
                assert!(!new_model.row_data(idx).unwrap().focused_row, "idx: {idx}");
            } else {
                assert!(new_model.row_data(idx).unwrap().focused_row, "idx: {idx}");
            }
        }

        assert!(selection.selected_rows.is_empty());
        assert!(selection.exceeded_limit);
        assert_eq!(selection.number_of_selected_rows, 499);
    }

    #[test]
    fn reverse_selection_of_item_with_id_select_item() {
        let model = get_model_vec(3);
        let model = create_model_from_model_vec(&model);

        let mut selection = SelectionData {
            number_of_selected_rows: 0,
            selected_rows: Vec::new(),
            exceeded_limit: false,
        };

        reverse_selection_of_item_with_id(&mut selection, &model, 1);

        assert!(!model.row_data(0).unwrap().focused_row);
        assert!(model.row_data(1).unwrap().focused_row);
        assert!(!model.row_data(2).unwrap().focused_row);
        assert_eq!(selection.selected_rows, vec![1]);
        assert_eq!(selection.number_of_selected_rows, 1);
    }

    #[test]
    fn reverse_selection_of_item_with_id_deselect_item() {
        let mut model = get_model_vec(3);
        model[1].header_row = true;
        let model = create_model_from_model_vec(&model);

        let mut selection = SelectionData {
            number_of_selected_rows: 1,
            selected_rows: vec![2],
            exceeded_limit: false,
        };

        reverse_selection_of_item_with_id(&mut selection, &model, 1);

        assert!(!model.row_data(1).unwrap().focused_row);
        assert_eq!(selection.selected_rows, vec![2]);
        assert_eq!(selection.number_of_selected_rows, 1);
    }
    #[test]
    fn row_select_items_with_shift_simple() {
        let model = get_model_vec(5);
        let model = create_model_from_model_vec(&model);

        let mut selection = SelectionData {
            number_of_selected_rows: 0,
            selected_rows: Vec::new(),
            exceeded_limit: false,
        };

        let new_model = row_select_items_with_shift(&mut selection, &model, (1, 3));

        assert!(new_model.is_none());
        assert!(!model.row_data(0).unwrap().focused_row);
        assert!(model.row_data(1).unwrap().focused_row);
        assert!(model.row_data(2).unwrap().focused_row);
        assert!(model.row_data(3).unwrap().focused_row);
        assert!(!model.row_data(4).unwrap().focused_row);
        assert_eq!(selection.selected_rows, vec![1, 2, 3]);
        assert_eq!(selection.number_of_selected_rows, 3);
    }

    #[test]
    fn row_select_items_with_shift_with_header_rows() {
        let mut model = get_model_vec(5);
        model[1].header_row = true;
        model[3].header_row = true;
        let model = create_model_from_model_vec(&model);

        let mut selection = SelectionData {
            number_of_selected_rows: 0,
            selected_rows: Vec::new(),
            exceeded_limit: false,
        };

        let new_model = row_select_items_with_shift(&mut selection, &model, (0, 4));

        assert!(new_model.is_none());
        assert!(model.row_data(0).unwrap().focused_row);
        assert!(!model.row_data(1).unwrap().focused_row); // header row
        assert!(model.row_data(2).unwrap().focused_row);
        assert!(!model.row_data(3).unwrap().focused_row); // header row
        assert!(model.row_data(4).unwrap().focused_row);
        assert_eq!(selection.selected_rows, vec![0, 2, 4]);
        assert_eq!(selection.number_of_selected_rows, 3);
    }

    #[test]
    fn rows_reverse_checked_selection_with_selected_rows() {
        let mut model = get_model_vec(4);
        model[0].focused_row = true;
        model[1].focused_row = true;
        model[2].focused_row = true;
        model[2].checked = true;
        let model = create_model_from_model_vec(&model);

        let selection = SelectionData {
            number_of_selected_rows: 3,
            selected_rows: vec![0, 1, 2],
            exceeded_limit: false,
        };

        let (checked_items, unchecked_items, new_model) = rows_reverse_checked_selection(&selection, &model);

        assert!(new_model.is_none());
        assert!(model.row_data(0).unwrap().checked);
        assert!(model.row_data(1).unwrap().checked);
        assert!(!model.row_data(2).unwrap().checked);
        assert_eq!(checked_items, 2);
        assert_eq!(unchecked_items, 1);
    }

    #[test]
    fn rows_reverse_checked_selection_with_exceeded_limit() {
        let mut model = get_model_vec(3);
        model[0].focused_row = true;
        model[1].focused_row = true;
        let model = create_model_from_model_vec(&model);

        let selection = SelectionData {
            number_of_selected_rows: 2,
            selected_rows: Vec::new(),
            exceeded_limit: true,
        };

        let (checked_items, unchecked_items, new_model) = rows_reverse_checked_selection(&selection, &model);

        assert!(new_model.is_some());
        let new_model = new_model.unwrap();
        assert!(new_model.row_data(0).unwrap().checked);
        assert!(new_model.row_data(1).unwrap().checked);
        assert!(!new_model.row_data(2).unwrap().checked);
        assert_eq!(checked_items, 2);
        assert_eq!(unchecked_items, 0);
    }
}
