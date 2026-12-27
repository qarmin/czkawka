use std::{cell::RefCell, rc::Rc, thread, time::Duration};

use i_slint_backend_testing::ElementHandle;
use slint::{
    ComponentHandle, LogicalPosition, Model, ModelRc, PhysicalSize, SharedString, VecModel,
    platform::{Key, PointerEventButton, WindowEvent},
};

use crate::{
    ActiveTab, Callabler, ExternalProgram, ExternalProgramFiles, GuiState, MainWindow, Settings, SingleMainListModel,
    external_program_changes::tests::{describe, groups, opened, update_as_after_program},
    settings::external_programs::set_external_programs_model,
    test_common::get_main_list_model,
};

const WINDOW_SIZE: PhysicalSize = PhysicalSize::new(1400, 850);
const SORT_AREA_ID: &str = "TableHeader::sort-area";
const HANDLE_ID: &str = "TableHeader::resize-handle";
const EXTERNAL_PROGRAM_BUTTON_ID: &str = "ActionButtons::external-program-button";
const ROW_AREA_ID: &str = "SelectableTableView::touch-area";
const DRAG_DISTANCE: f32 = 60.0;

fn rows(count: usize) -> ModelRc<SingleMainListModel> {
    let items = (0..count)
        .map(|i| {
            let mut row = get_main_list_model();
            row.val_str = ModelRc::new(VecModel::from(vec![
                format!("{i} MiB").into(),
                format!("file_{i}").into(),
                "/some/path".into(),
                "2026-01-01".into(),
            ]));
            row
        })
        .collect::<Vec<_>>();
    ModelRc::new(VecModel::from(items))
}

// Unexplained: the first press on a column resize handle is dropped until some other press hit the table (sort area or row)
async fn warm_up_table(app: &MainWindow) {
    let sort_areas = ElementHandle::find_by_element_id(app, SORT_AREA_ID).collect::<Vec<_>>();
    sort_areas[0].single_click(PointerEventButton::Left).await;
}

fn start_window() -> MainWindow {
    let app = MainWindow::new().unwrap();
    crate::connect_column_drag::connect_column_drag(&app);
    app.set_duplicate_files_model(rows(20));
    app.window().set_size(WINDOW_SIZE);
    app.show().unwrap();
    app
}

fn unlock_all_columns(app: &MainWindow) {
    app.global::<Settings>()
        .set_duplicates_column_locked(ModelRc::new(VecModel::from(vec![false; 5])));
}

fn visible_sort_areas(app: &MainWindow) -> Vec<ElementHandle> {
    let mut areas = ElementHandle::find_by_element_id(app, SORT_AREA_ID)
        .filter(|h| h.size().width > 0.0)
        .collect::<Vec<_>>();
    areas.sort_by(|a, b| a.absolute_position().x.total_cmp(&b.absolute_position().x));
    areas
}

fn visible_handles(app: &MainWindow) -> Vec<ElementHandle> {
    let mut handles = ElementHandle::find_by_element_id(app, HANDLE_ID)
        .filter(|h| h.size().width > 0.0)
        .collect::<Vec<_>>();
    handles.sort_by(|a, b| a.absolute_position().x.total_cmp(&b.absolute_position().x));
    handles
}

fn center(handle: &ElementHandle) -> LogicalPosition {
    let (pos, size) = (handle.absolute_position(), handle.size());
    LogicalPosition::new(pos.x + size.width / 2.0, pos.y + size.height / 2.0)
}

async fn fill_mode_drag_resizes_only_two_neighbours(app: &MainWindow) {
    unlock_all_columns(app);
    let settings = app.global::<Settings>();
    assert!(settings.get_fill_column_widths());
    let before = settings.get_duplicates_column_weights().iter().collect::<Vec<_>>();

    let handles = visible_handles(app);
    assert!(!handles.is_empty(), "no resize handles found");
    let start = center(&handles[0]);
    handles[0]
        .drag(
            LogicalPosition::new(start.x + DRAG_DISTANCE, start.y),
            PointerEventButton::Left,
        )
        .await;

    let after = settings.get_duplicates_column_weights().iter().collect::<Vec<_>>();
    assert!(
        after[1] > before[1],
        "left column did not grow: {before:?} -> {after:?}"
    );
    assert!(
        after[2] < before[2],
        "right column did not shrink: {before:?} -> {after:?}"
    );
    assert_eq!(after[3..], before[3..], "other columns changed");
    assert_eq!(after[0], before[0]);
}

async fn ctrl_drag_squeezes_columns_proportionally(app: &MainWindow) {
    unlock_all_columns(app);
    let settings = app.global::<Settings>();
    settings.set_fill_column_widths(true);
    settings.set_duplicates_column_weights(ModelRc::new(VecModel::from(vec![35.0, 100.0, 100.0, 200.0, 100.0])));
    let handles = visible_handles(app);
    let start = center(&handles[1]);
    let window = app.window();
    window.dispatch_event(WindowEvent::KeyPressed {
        text: Key::Control.into(),
    });
    handles[1]
        .drag(
            LogicalPosition::new(start.x + DRAG_DISTANCE, start.y),
            PointerEventButton::Left,
        )
        .await;
    window.dispatch_event(WindowEvent::KeyReleased {
        text: Key::Control.into(),
    });

    let after = settings.get_duplicates_column_weights().iter().collect::<Vec<_>>();
    assert_eq!(after[1], 100.0, "columns left of the divider changed: {after:?}");
    assert!(after[2] > 100.0, "dragged column did not grow: {after:?}");
    let (third, fourth) = (after[3] / 200.0, after[4] / 100.0);
    assert!(
        third < 1.0 && (third - fourth).abs() < 1e-2,
        "right columns not squeezed proportionally: {after:?}"
    );
}

async fn middle_click_locks_column_width_in_fill_mode(app: &MainWindow) {
    unlock_all_columns(app);
    let settings = app.global::<Settings>();
    settings.set_fill_column_widths(true);
    settings.set_duplicates_column_weights(ModelRc::new(VecModel::from(vec![35.0, 100.0, 100.0, 200.0, 100.0])));
    app.window().set_size(WINDOW_SIZE);
    let size_area = || visible_sort_areas(app)[1].size().width;
    let path_area = || visible_sort_areas(app)[3].size().width;

    visible_sort_areas(app)[1]
        .single_click(PointerEventButton::Middle)
        .await;
    assert!(
        settings.get_duplicates_column_locked().row_data(1).unwrap(),
        "middle click did not lock the column"
    );
    let (locked_before, path_before) = (size_area(), path_area());

    app.window().set_size(PhysicalSize::new(1000, 850));
    assert!(
        (size_area() - locked_before).abs() < 0.5,
        "locked column changed with the window size"
    );
    assert!(
        path_area() < path_before,
        "flexible column did not shrink with the window"
    );

    visible_sort_areas(app)[1]
        .single_click(PointerEventButton::Middle)
        .await;
    assert!(
        !settings.get_duplicates_column_locked().row_data(1).unwrap(),
        "second middle click did not unlock the column"
    );
    app.window().set_size(WINDOW_SIZE);
}

fn fixed_mode_drag_follows_the_mouse(app: &MainWindow) {
    let settings = app.global::<Settings>();
    settings.set_fill_column_widths(false);
    let before = settings.get_duplicates_column_size().iter().collect::<Vec<_>>();

    let handles = visible_handles(app);
    assert!(!handles.is_empty(), "no resize handles found");
    let start = center(&handles[0]);
    let button = PointerEventButton::Left;
    app.window().dispatch_event(WindowEvent::PointerPressed {
        position: start,
        button,
    });
    // Many moves in both directions, because the width must depend only on the last position
    let mut position = start;
    for distance in [5.0, 20.0, 60.0, 35.0, DRAG_DISTANCE] {
        position = LogicalPosition::new(start.x + distance, start.y);
        app.window().dispatch_event(WindowEvent::PointerMoved { position });
        let after = settings.get_duplicates_column_size().iter().collect::<Vec<_>>();
        assert!(
            (after[1] - before[1] - distance).abs() < 0.5,
            "mouse moved by {distance}, but column changed from {} to {}",
            before[1],
            after[1]
        );
        assert_eq!(after[2..], before[2..], "other columns changed");
    }
    app.window()
        .dispatch_event(WindowEvent::PointerReleased { position, button });
}

fn scroll_with_shift(app: &MainWindow, distance: f32) {
    let shift = || Key::Shift.into();
    app.window().dispatch_event(WindowEvent::KeyPressed { text: shift() });
    app.window().dispatch_event(WindowEvent::PointerScrolled {
        position: LogicalPosition::new(700.0, 200.0),
        delta_x: 0.0,
        delta_y: -distance,
    });
    app.window().dispatch_event(WindowEvent::KeyReleased { text: shift() });
    slint::platform::update_timers_and_animations();
}

// The end of a column wider than the window must be reachable, and follow the mouse when it is made narrower
fn wide_columns_can_be_scrolled_and_narrowed(app: &MainWindow) {
    let settings = app.global::<Settings>();
    settings.set_fill_column_widths(false);
    settings.set_duplicates_column_size(ModelRc::new(VecModel::from(vec![35.0, 100.0, 100.0, 200.0, 3000.0])));
    // Handles outside of the window are not found
    let last_edge = || center(visible_handles(app).last().unwrap()).x;
    let window_width = WINDOW_SIZE.width as f32;
    assert!(last_edge() < window_width / 2.0, "the last column fits in the window");

    scroll_with_shift(app, 10_000.0);
    let start = center(visible_handles(app).last().unwrap());
    assert!(
        start.x > window_width - 100.0,
        "end of the last column is not visible, the last visible is at {}",
        start.x
    );

    let button = PointerEventButton::Left;
    app.window().dispatch_event(WindowEvent::PointerPressed {
        position: start,
        button,
    });
    let mut position = start;
    for distance in [50.0, 400.0, 300.0] {
        position = LogicalPosition::new(start.x - distance, start.y);
        app.window().dispatch_event(WindowEvent::PointerMoved { position });
        slint::platform::update_timers_and_animations();
        assert!(
            (last_edge() - position.x).abs() < 0.5,
            "mouse is at {}, but the edge of the column at {}",
            position.x,
            last_edge()
        );
    }
    app.window()
        .dispatch_event(WindowEvent::PointerReleased { position, button });
    slint::platform::update_timers_and_animations();
    assert!(
        (last_edge() - start.x).abs() < 0.5,
        "empty space is left after the last column"
    );
}

// Rows of `rows()` split into groups of a header and two files
fn grouped_rows(with_reference: bool) -> ModelRc<SingleMainListModel> {
    let model = rows(6);
    for header in [0, 3] {
        let mut row = model.row_data(header).unwrap();
        row.header_row = true;
        row.filled_header_row = with_reference;
        model.set_row_data(header, row);
    }
    model
}

fn press_key(app: &MainWindow, key: impl Into<SharedString>) {
    let text = key.into();
    app.window()
        .dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
    app.window().dispatch_event(WindowEvent::KeyReleased { text });
    // Runs the handlers of changed properties
    slint::platform::update_timers_and_animations();
}

// An external program can close on a key press, and then only the release of that key reaches the window
async fn keys_pressed_in_other_window_do_not_change_results() {
    let app = start_window();
    crate::connect_row_selection::connect_row_selections(&app);
    app.global::<GuiState>().set_active_tab(ActiveTab::DuplicateFiles);
    app.set_duplicate_files_model(grouped_rows(false));
    crate::connect_row_selection::reset_selection(&app, ActiveTab::DuplicateFiles, true);
    let rows_where = |is_set: fn(&SingleMainListModel) -> bool| {
        let model = app.get_duplicate_files_model();
        (0..model.row_count())
            .filter(|idx| is_set(&model.row_data(*idx).unwrap()))
            .collect::<Vec<_>>()
    };
    let checked = || rows_where(|row| row.checked);
    let highlighted = || rows_where(|row| row.focused_row);

    visible_row_areas(&app)[1].single_click(PointerEventButton::Left).await;
    assert_eq!((highlighted(), checked()), (vec![1], vec![]));

    for key in [" ".into(), SharedString::from(Key::DownArrow)] {
        app.window()
            .dispatch_event(WindowEvent::KeyPressRepeated { text: key.clone() });
        app.window().dispatch_event(WindowEvent::KeyReleased { text: key });
        assert_eq!((highlighted(), checked()), (vec![1], vec![]));
    }

    press_key(&app, Key::DownArrow);
    press_key(&app, " ");
    assert_eq!((highlighted(), checked()), (vec![2], vec![2]));
}

fn external_program_button_enabled(app: &MainWindow) -> Option<bool> {
    ElementHandle::find_by_element_id(app, EXTERNAL_PROGRAM_BUTTON_ID)
        .next()
        .map(|button| button.accessible_enabled().unwrap())
}

async fn f8_opens_numbered_menu_of_programs() {
    let app = start_window();
    crate::connect_row_selection::connect_row_selections(&app);
    crate::connect_external_programs::connect_external_programs(&app);
    app.global::<GuiState>().set_active_tab(ActiveTab::DuplicateFiles);
    let chosen = Rc::new(RefCell::new(Vec::new()));
    let chosen_in_callback = Rc::clone(&chosen);
    // The programs do not exist, so the error message tells which one was started
    app.on_show_error_popup(move |message| chosen_in_callback.borrow_mut().push(message));

    let programs = (0..11).map(|i| ExternalProgram {
        path: format!("missing-program-{i}-").into(),
        arguments: "".into(),
        files: ExternalProgramFiles::Any,
    });
    set_external_programs_model(&app, programs.collect());
    app.set_duplicate_files_model(grouped_rows(false));
    crate::connect_row_selection::reset_selection(&app, ActiveTab::DuplicateFiles, true);

    visible_row_areas(&app)[1].single_click(PointerEventButton::Left).await;

    press_key(&app, Key::F8);
    press_key(&app, "1");
    assert!(
        chosen.borrow().is_empty(),
        "menu opened for one row without a reference"
    );

    app.global::<Callabler>().invoke_row_reverse_item_selection(2);
    app.set_processing(true);
    press_key(&app, Key::F8);
    press_key(&app, "1");
    assert!(chosen.borrow().is_empty(), "menu opened while files are processed");
    app.set_processing(false);

    for (key, idx) in [("1", 0), ("9", 8), ("0", 9)] {
        press_key(&app, Key::F8);
        press_key(&app, "x");
        press_key(&app, key);
        let messages = chosen.take();
        assert!(
            messages.len() == 1 && messages[0].contains(&format!("missing-program-{idx}-")),
            "key {key}: {messages:?}"
        );
        press_key(&app, key);
        assert!(chosen.borrow().is_empty(), "menu still open after key {key}");
    }

    press_key(&app, Key::F8);
    press_key(&app, Key::Escape);
    press_key(&app, "1");
    assert!(chosen.borrow().is_empty(), "menu still open after Escape");
}

fn visible_row_areas(app: &MainWindow) -> Vec<ElementHandle> {
    let mut row_areas = ElementHandle::find_by_element_id(app, ROW_AREA_ID)
        .filter(|h| h.size().width > 0.0)
        .collect::<Vec<_>>();
    row_areas.sort_by(|a, b| a.absolute_position().y.total_cmp(&b.absolute_position().y));
    row_areas
}

async fn files_changed_by_program_leave_results_when_rows_are_not_in_use() {
    let app = start_window();
    crate::connect_row_selection::connect_row_selections(&app);
    let gui_state = app.global::<GuiState>();
    gui_state.set_active_tab(ActiveTab::DuplicateFiles);
    let shown_files = || describe(&app.get_duplicate_files_model().iter().collect::<Vec<_>>());
    let wait_for_retry = || {
        thread::sleep(Duration::from_millis(250));
        slint::platform::update_timers_and_animations();
    };
    let all_files = ["-", "a1", "b2", "c3", "-", "d4", "e5"];

    for in_use in ["processing", "row menu", "rename popup", "compare"] {
        app.set_duplicate_files_model(groups(false));
        crate::connect_row_selection::reset_selection(&app, ActiveTab::DuplicateFiles, true);
        slint::platform::update_timers_and_animations();
        let mut checked = app.get_duplicate_files_model().row_data(3).unwrap();
        checked.checked = true;
        app.get_duplicate_files_model().set_row_data(3, checked);
        gui_state.set_selected_results_duplicates2(1);

        match in_use {
            "processing" => app.set_processing(true),
            "row menu" => visible_row_areas(&app)[1].single_click(PointerEventButton::Right).await,
            "rename popup" => app.invoke_show_rename_single_file_popup(1, "a".into()),
            _ => gui_state.set_compare_visible(true),
        }
        slint::platform::update_timers_and_animations();
        update_as_after_program(&app, [opened("c", 3), opened("e", 5)], [true, true]);
        wait_for_retry();
        assert_eq!(shown_files(), all_files, "rows removed under open {in_use}");

        match in_use {
            "processing" => app.set_processing(false),
            // The menu covers rows, so the click that closes it goes to the table header
            "row menu" => visible_sort_areas(&app)[0].single_click(PointerEventButton::Left).await,
            "rename popup" => {
                let cancel = ElementHandle::find_by_accessible_label(&app, "Cancel").next().unwrap();
                cancel.single_click(PointerEventButton::Left).await;
            }
            _ => gui_state.set_compare_visible(false),
        }
        slint::platform::update_timers_and_animations();
        wait_for_retry();
        assert_eq!(shown_files(), ["-", "a1", "b2"], "rows still there after {in_use}");
        assert_eq!(gui_state.get_selected_results_duplicates2(), 0, "{in_use}");
        assert!(app.get_text_summary_text().contains("c, e"), "{in_use}");
        // Panics when the remembered highlighted rows do not match the new list
        app.global::<Callabler>().invoke_row_reverse_single_unique_item(1);
    }
}

fn external_program_button_follows_highlighted_rows() {
    let app = start_window();
    crate::connect_row_selection::connect_row_selections(&app);
    crate::connect_external_programs::connect_external_programs(&app);
    app.global::<GuiState>().set_active_tab(ActiveTab::DuplicateFiles);
    let callabler = app.global::<Callabler>();

    set_external_programs_model(&app, Vec::new());
    assert_eq!(app.global::<Settings>().get_external_programs().row_count(), 1);
    assert_eq!(external_program_button_enabled(&app), None, "shown without any program");

    let program = ExternalProgram {
        path: "meld".into(),
        arguments: "".into(),
        files: ExternalProgramFiles::Any,
    };
    set_external_programs_model(&app, vec![program]);

    for (with_reference, one_is_enough) in [(true, true), (false, false)] {
        app.set_duplicate_files_model(grouped_rows(with_reference));
        crate::connect_row_selection::reset_selection(&app, ActiveTab::DuplicateFiles, true);
        assert_eq!(
            external_program_button_enabled(&app),
            Some(false),
            "nothing highlighted"
        );
        callabler.invoke_row_reverse_single_unique_item(1);
        assert_eq!(external_program_button_enabled(&app), Some(one_is_enough), "one row");
        callabler.invoke_row_reverse_item_selection(2);
        assert_eq!(external_program_button_enabled(&app), Some(true), "two rows");
        callabler.invoke_row_reverse_item_selection(4);
        assert_eq!(external_program_button_enabled(&app), Some(false), "three rows");
        callabler.invoke_row_select_items_with_shift(crate::RowSelectItemsWithShiftRequest {
            start_idx: 4,
            end_idx: 5,
        });
        assert_eq!(external_program_button_enabled(&app), Some(true), "range of two rows");
        callabler.invoke_row_select_all();
        assert_eq!(external_program_button_enabled(&app), Some(false), "all rows");
    }
}

#[test]
fn table_view_scenarios() {
    i_slint_backend_testing::init_integration_test_with_system_time();
    slint::spawn_local(async move {
        let app = start_window();
        warm_up_table(&app).await;
        fill_mode_drag_resizes_only_two_neighbours(&app).await;
        ctrl_drag_squeezes_columns_proportionally(&app).await;
        middle_click_locks_column_width_in_fill_mode(&app).await;
        fixed_mode_drag_follows_the_mouse(&app);
        wide_columns_can_be_scrolled_and_narrowed(&app);
        external_program_button_follows_highlighted_rows();
        f8_opens_numbered_menu_of_programs().await;
        keys_pressed_in_other_window_do_not_change_results().await;
        files_changed_by_program_leave_results_when_rows_are_not_in_use().await;
        slint::quit_event_loop().unwrap();
    })
    .unwrap();
    slint::run_event_loop().unwrap();
}
