use i_slint_backend_testing::ElementHandle;
use slint::{
    ComponentHandle, LogicalPosition, Model, ModelRc, PhysicalSize, VecModel,
    platform::{Key, PointerEventButton, WindowEvent},
};

use crate::{MainWindow, Settings, SingleMainListModel, test_common::get_main_list_model};

mod external_programs;

const WINDOW_SIZE: PhysicalSize = PhysicalSize::new(1400, 850);
const SORT_AREA_ID: &str = "TableHeader::sort-area";
const HANDLE_ID: &str = "TableHeader::resize-handle";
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
        external_programs::all_scenarios().await;
        slint::quit_event_loop().unwrap();
    })
    .unwrap();
    slint::run_event_loop().unwrap();
}
