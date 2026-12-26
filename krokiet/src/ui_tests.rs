use i_slint_backend_testing::ElementHandle;
use slint::{
    ComponentHandle, LogicalPosition, Model, ModelRc, PhysicalSize, VecModel,
    platform::{Key, PointerEventButton, WindowEvent},
};

use crate::{MainWindow, Settings, SingleMainListModel, test_common::get_main_list_model};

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

async fn fixed_mode_drag_resizes_one_column(app: &MainWindow) {
    let settings = app.global::<Settings>();
    settings.set_fill_column_widths(false);
    let before = settings.get_duplicates_column_size().iter().collect::<Vec<_>>();

    let handles = visible_handles(app);
    assert!(!handles.is_empty(), "no resize handles found");
    let start = center(&handles[0]);
    handles[0]
        .drag(
            LogicalPosition::new(start.x + DRAG_DISTANCE, start.y),
            PointerEventButton::Left,
        )
        .await;

    let after = settings.get_duplicates_column_size().iter().collect::<Vec<_>>();
    assert!(after[1] > before[1], "column did not grow: {before:?} -> {after:?}");
    assert_eq!(after[2..], before[2..], "other columns changed");
}

fn combo_box_keeps_its_selection_when_items_are_translated(app: &MainWindow) {
    const TRANSLATED: [&str; 4] = ["Hachage", "Taille", "Nom", "Taille et nom"];
    let settings = app.global::<Settings>();
    settings.set_duplicates_sub_check_method_index(2);
    settings.set_duplicates_sub_check_method(ModelRc::new(VecModel::from(
        TRANSLATED.into_iter().map(Into::into).collect::<Vec<_>>(),
    )));

    app.invoke_shot_open("tool_settings".into());
    assert_eq!(settings.get_duplicates_sub_check_method_index(), 2);
    app.invoke_shot_close();
}

#[test]
fn table_view_scenarios() {
    i_slint_backend_testing::init_integration_test_with_system_time();
    slint::spawn_local(async move {
        let app = start_window();
        combo_box_keeps_its_selection_when_items_are_translated(&app);
        warm_up_table(&app).await;
        fill_mode_drag_resizes_only_two_neighbours(&app).await;
        ctrl_drag_squeezes_columns_proportionally(&app).await;
        middle_click_locks_column_width_in_fill_mode(&app).await;
        fixed_mode_drag_resizes_one_column(&app).await;
        slint::quit_event_loop().unwrap();
    })
    .unwrap();
    slint::run_event_loop().unwrap();
}
