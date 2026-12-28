use std::{cell::RefCell, rc::Rc, time::Duration};

use i_slint_backend_testing::{AccessibleRole, ElementHandle};
use slint::{
    ComponentHandle, LogicalPosition, Model, PhysicalSize, SharedString,
    platform::{Key, PointerEventButton, WindowEvent},
};

use crate::{
    ActiveTab, Callabler, GuiState, MainWindow, SelectItemsCustomColumnsRequest, Settings, Translations,
    shared_models::SharedModels,
};

const WIDE_WINDOW: PhysicalSize = PhysicalSize::new(1400, 850);
const SMALL_WINDOW: PhysicalSize = PhysicalSize::new(300, 300);
const CASE_LABEL: &str = "Match the letter case of filters";
const GROUP_LABEL: &str = "Select all except one file per matching group";
const OVERSIZE_GROUP_LABEL: &str =
    "Select every matching file except one file in each group from the displayed selection";
const SAVE_LABEL: &str = "Save and restore filters";
const SELECT_LABEL: &str = "Select matching items";
const UNSELECT_LABEL: &str = "Unselect matching items";
const CANCEL_LABEL: &str = "Cancel";

fn start_window(tab: ActiveTab) -> MainWindow {
    i_slint_backend_testing::init_no_event_loop();
    let app = MainWindow::new().unwrap();
    app.global::<GuiState>().set_active_tab(tab);
    app.global::<Settings>().set_popup_custom_select_save_restore(false);
    crate::connect_select::connect_select(&app, &SharedModels::new_shared());
    let translations = app.global::<Translations>();
    translations.set_popup_custom_case_sensitive_text(CASE_LABEL.into());
    translations.set_popup_custom_leave_one_in_group_text(GROUP_LABEL.into());
    translations.set_popup_custom_save_restore_text(SAVE_LABEL.into());
    translations.set_popup_custom_select_button_text(SELECT_LABEL.into());
    translations.set_popup_custom_unselect_button_text(UNSELECT_LABEL.into());
    translations.set_cancel_button_text(CANCEL_LABEL.into());
    app.window().set_size(WIDE_WINDOW);
    app.show().unwrap();
    app
}

fn settle() {
    i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(500));
    slint::platform::update_timers_and_animations();
}

fn resize(app: &MainWindow, size: PhysicalSize) {
    app.window().set_size(size);
    settle();
}

fn open_popup(app: &MainWindow) {
    app.invoke_shot_open("custom_select".into());
    settle();
}

fn press_key(app: &MainWindow, text: impl Into<SharedString>) {
    let text = text.into();
    app.window()
        .dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
    app.window().dispatch_event(WindowEvent::KeyReleased { text });
    settle();
}

fn by_label(app: &MainWindow, label: &str, role: AccessibleRole) -> Option<ElementHandle> {
    let mut matches =
        ElementHandle::find_by_accessible_label(app, label).filter(|handle| handle.accessible_role() == Some(role));
    let element = matches.next();
    assert!(matches.next().is_none(), "duplicate accessible control for {label}");
    element
}

fn checkbox(app: &MainWindow, label: &str) -> ElementHandle {
    by_label(app, label, AccessibleRole::Checkbox).unwrap_or_else(|| panic!("missing visible checkbox {label}"))
}

fn by_id(app: &MainWindow, id: &str) -> ElementHandle {
    ElementHandle::find_by_element_id(app, id)
        .next()
        .unwrap_or_else(|| panic!("missing element {id}"))
}

fn assert_inside(inner: &ElementHandle, outer: &ElementHandle) {
    let (inner_pos, inner_size) = (inner.absolute_position(), inner.size());
    let (outer_pos, outer_size) = (outer.absolute_position(), outer.size());
    assert!(
        inner_size.width > 0.0
            && inner_size.height > 0.0
            && inner_pos.x >= outer_pos.x - 0.5
            && inner_pos.y >= outer_pos.y - 0.5
            && inner_pos.x + inner_size.width <= outer_pos.x + outer_size.width + 0.5
            && inner_pos.y + inner_size.height <= outer_pos.y + outer_size.height + 0.5,
        "{:?} at {inner_pos:?}, {inner_size:?} is clipped by {:?} at {outer_pos:?}, {outer_size:?}",
        inner.id(),
        outer.id()
    );
}

// Derive a viewport where each label fits individually but the two cannot share a row.
// Leave room for the popup margin and its horizontal padding at any measured font width.
fn narrower_window(case: &ElementHandle, group: &ElementHandle) -> PhysicalSize {
    let (case_width, group_width) = (case.size().width, group.size().width);
    let width = (case_width.max(group_width) + 52.0).ceil().max(300.0) as u32;
    assert!(
        case_width + group_width > width as f32,
        "the test labels must exceed the narrow viewport together"
    );
    PhysicalSize::new(width, 560)
}

fn assert_options_and_actions_visible(app: &MainWindow) {
    let options = by_id(app, "PopupCustomSelect::options-scroll");
    let panel = by_id(app, "PopupCustomSelect::panel");
    for label in [CASE_LABEL, GROUP_LABEL, SAVE_LABEL] {
        assert_inside(&checkbox(app, label), &options);
    }
    assert_inside(&options, &panel);
    for label in [SELECT_LABEL, UNSELECT_LABEL, CANCEL_LABEL] {
        assert_inside(&by_label(app, label, AccessibleRole::Button).unwrap(), &panel);
    }
}

#[test]
fn custom_select_popup_reflows_options() {
    let app = start_window(ActiveTab::DuplicateFiles);
    open_popup(&app);
    let case = checkbox(&app, CASE_LABEL);
    let group = checkbox(&app, GROUP_LABEL);
    let wide_size = group.size();
    let narrow = narrower_window(&case, &group);

    resize(&app, narrow);
    // The upstream checkbox exists, but its right edge is clipped by the host.
    // Check this before looking up the newer layout IDs.
    let (position, size) = (group.absolute_position(), group.size());
    assert!(
        position.x >= 0.0 && position.x + size.width <= narrow.width as f32 + 0.5,
        "group checkbox extends beyond the window: {position:?}, {size:?}, {narrow:?}"
    );
    assert!(
        size.width + 0.5 >= wide_size.width,
        "group label was compressed instead of moving to a new row"
    );
    assert!(
        position.y >= case.absolute_position().y + case.size().height - 0.5,
        "the two checkboxes overlap vertically instead of reflowing"
    );
    assert_options_and_actions_visible(&app);

    resize(&app, WIDE_WINDOW);
    assert!((group.size().width - wide_size.width).abs() < 0.5);
    assert_options_and_actions_visible(&app);
    app.hide().unwrap();
}

#[test]
fn custom_select_popup_keeps_long_tool_options_visible() {
    let app = start_window(ActiveTab::SimilarMusic);
    for tab in [ActiveTab::SimilarMusic, ActiveTab::SimilarVideos] {
        app.global::<GuiState>().set_active_tab(tab);
        for size in [PhysicalSize::new(800, 600), PhysicalSize::new(640, 560)] {
            resize(&app, size);
            open_popup(&app);
            assert_options_and_actions_visible(&app);
            let filter_rows = by_id(&app, "PopupCustomSelect::filter-rows");
            let filter_view = by_id(&app, "PopupCustomSelect::filter-scroll");
            if size == PhysicalSize::new(640, 560) {
                assert!(
                    filter_rows.size().height > filter_view.size().height,
                    "the filter rows should scroll"
                );
                resize(&app, WIDE_WINDOW);
                assert_options_and_actions_visible(&app);
                let panel = by_id(&app, "PopupCustomSelect::panel");
                assert!(panel.size().height > 540.0 && panel.size().height <= WIDE_WINDOW.height as f32);
                assert_inside(&filter_rows, &filter_view);
            }
            app.invoke_shot_close();
            settle();
        }
    }
    app.hide().unwrap();
}

#[test]
fn custom_select_popup_scrolls_an_oversize_option() {
    let app = start_window(ActiveTab::DuplicateFiles);
    app.global::<Translations>()
        .set_popup_custom_leave_one_in_group_text(OVERSIZE_GROUP_LABEL.into());
    open_popup(&app);
    let group = checkbox(&app, OVERSIZE_GROUP_LABEL);
    let save = checkbox(&app, SAVE_LABEL);
    let wide_width = group.size().width;
    resize(&app, SMALL_WINDOW);
    let filters = by_id(&app, "PopupCustomSelect::filter-scroll");
    let body = by_id(&app, "PopupCustomSelect::body-scroll");
    assert!(
        filters.size().height > 0.0 && filters.absolute_position().y < body.absolute_position().y + body.size().height,
        "no part of the first filter viewport is visible"
    );

    let view = by_id(&app, "PopupCustomSelect::options-scroll");
    let before = group.absolute_position();
    let right_edge = view.absolute_position().x + view.size().width;
    assert!(group.size().width + 0.5 >= wide_width);
    assert!(before.x + group.size().width > right_edge);
    view.scroll(-10_000.0, 0.0);
    settle();
    let after = group.absolute_position();
    assert!(after.x < before.x, "horizontal scroll did not move the checkbox");
    assert!(after.x + group.size().width <= right_edge + 0.5);
    group.invoke_accessible_default_action();
    assert_eq!(group.accessible_checked(), Some(false));
    view.scroll(10_000.0, 0.0);
    settle();
    assert!((group.absolute_position().x - before.x).abs() < 0.5);
    view.scroll(0.0, -10_000.0);
    settle();
    assert_inside(&save, &view);
    let panel = by_id(&app, "PopupCustomSelect::panel");
    for label in [SELECT_LABEL, UNSELECT_LABEL, CANCEL_LABEL] {
        assert_inside(&by_label(&app, label, AccessibleRole::Button).unwrap(), &panel);
    }
    app.hide().unwrap();
}

// The Fluent vertical scrollbar is 14 px wide. Start on its track, below the arrow.
fn drag_vertical_scrollbar(app: &MainWindow, viewport: &ElementHandle, delta: f32) {
    let panel = by_id(app, "PopupCustomSelect::panel").size();
    let host = app.window().size();
    let pos = viewport.absolute_position();
    let start = LogicalPosition::new(
        ((host.width as f32 - panel.width) / 2.0).round() + pos.x + viewport.size().width - 7.0,
        ((host.height as f32 - panel.height) / 2.0).round() + pos.y + 22.0,
    );
    let end = LogicalPosition::new(start.x, start.y + delta);
    let button = PointerEventButton::Left;
    app.window()
        .dispatch_event(WindowEvent::PointerMoved { position: start });
    settle();
    app.window().dispatch_event(WindowEvent::PointerPressed {
        position: start,
        button,
    });
    app.window().dispatch_event(WindowEvent::PointerMoved { position: end });
    app.window()
        .dispatch_event(WindowEvent::PointerReleased { position: end, button });
    settle();
}

#[test]
fn custom_select_popup_drags_filters_in_short_windows() {
    let app = start_window(ActiveTab::DuplicateFiles);
    // Exercise the competing-scrollbar case and the short inner-scrollbar case.
    for (filter_space, delta) in [(20.0, 20.0), (44.0, 6.0)] {
        resize(&app, WIDE_WINDOW);
        open_popup(&app);
        let occupied_height: f32 = ["title-bar", "column-headers", "hint-box", "options-scroll", "footer"]
            .iter()
            .map(|name| by_id(&app, &format!("PopupCustomSelect::{name}")).size().height)
            .sum();
        let height = (occupied_height + filter_space + 20.0).ceil().max(300.0) as u32;
        resize(&app, PhysicalSize::new(800, height));

        let body = by_id(&app, "PopupCustomSelect::body-scroll");
        let body_content = by_id(&app, "PopupCustomSelect::body");
        let filters = by_id(&app, "PopupCustomSelect::filter-scroll");
        let rows = by_id(&app, "PopupCustomSelect::filter-rows");
        let outer_scrolls = body_content.size().height > body.size().height + 0.5;
        let inner_scrolls = rows.size().height > filters.size().height + 0.5;

        let initial_y = rows.absolute_position().y;
        drag_vertical_scrollbar(&app, &filters, delta);
        let scrolled_y = rows.absolute_position().y;
        assert_ne!(
            outer_scrolls, inner_scrolls,
            "exactly one filter/body scrollbar should scroll"
        );
        assert!(
            scrolled_y < initial_y - 0.5,
            "downward drag did not reveal later filters"
        );

        let active = if outer_scrolls { &body } else { &filters };
        drag_vertical_scrollbar(&app, active, -delta);
        assert!(
            rows.absolute_position().y > scrolled_y + 0.5,
            "upward drag did not reveal earlier filters"
        );
        app.invoke_shot_close();
        settle();
    }
    app.hide().unwrap();
}

#[test]
fn custom_select_popup_drags_options_in_short_windows() {
    let app = start_window(ActiveTab::DuplicateFiles);
    // Force both axes of option scrolling and a three-row action footer.
    let translations = app.global::<Translations>();
    translations.set_popup_custom_leave_one_in_group_text(OVERSIZE_GROUP_LABEL.into());
    translations.set_popup_custom_select_button_text("Select matching documents".into());
    translations.set_popup_custom_unselect_button_text("Unselect matching documents".into());
    translations.set_cancel_button_text("Cancel filter modifications".into());
    open_popup(&app);
    let group = checkbox(&app, OVERSIZE_GROUP_LABEL);
    let save = checkbox(&app, SAVE_LABEL);
    resize(&app, SMALL_WINDOW);

    let options = by_id(&app, "PopupCustomSelect::options-scroll");
    assert!(group.size().width > options.size().width);
    let initial_y = save.absolute_position().y;
    assert!(initial_y + save.size().height > options.absolute_position().y + options.size().height - 14.0);
    drag_vertical_scrollbar(&app, &options, 6.0);
    let scrolled_y = save.absolute_position().y;
    assert!(
        scrolled_y < initial_y - 0.5,
        "downward drag did not reveal later options"
    );
    drag_vertical_scrollbar(&app, &options, -6.0);
    assert!(
        save.absolute_position().y > scrolled_y + 0.5,
        "upward drag did not reveal earlier options"
    );
    app.hide().unwrap();
}

fn edit_last_filter(app: &MainWindow, value: &str) -> usize {
    let columns = app.global::<GuiState>().get_custom_select_columns();
    let last = columns.row_count().checked_sub(1).expect("popup has no filters");
    for _ in 0..=last {
        press_key(app, Key::Tab);
    }
    press_key(app, Key::Space);
    press_key(app, Key::Tab);
    for character in value.chars() {
        press_key(app, character.to_string());
    }
    let column = columns.row_data(last).unwrap();
    assert!(column.enabled);
    assert_eq!(column.filter_value.as_str(), value);
    last
}

fn exercise_group_options(app: &MainWindow) {
    let case = checkbox(app, CASE_LABEL);
    let group = checkbox(app, GROUP_LABEL);
    assert_eq!(group.accessible_checked(), Some(true));
    press_key(app, Key::Tab);
    press_key(app, Key::Space);
    assert_eq!(case.accessible_checked(), Some(true));
    press_key(app, Key::Tab);
    press_key(app, Key::Space);
    assert_eq!(group.accessible_checked(), Some(false));
    resize(app, narrower_window(&case, &group));
    press_key(app, Key::Space);
    assert_eq!(group.accessible_checked(), Some(true), "focus was lost during reflow");
    group.mock_single_click(PointerEventButton::Left);
    assert_eq!(group.accessible_checked(), Some(false));
    group.invoke_accessible_default_action();
    assert_eq!(group.accessible_checked(), Some(true));
    group.mock_single_click(PointerEventButton::Left);
    assert_eq!(group.accessible_checked(), Some(false));
    checkbox(app, SAVE_LABEL).mock_single_click(PointerEventButton::Left);
    assert!(app.global::<Settings>().get_popup_custom_select_save_restore());
}

fn click_action(app: &MainWindow, label: &str) {
    by_label(app, label, AccessibleRole::Button)
        .unwrap()
        .mock_single_click(PointerEventButton::Left);
    settle();
    assert!(
        ElementHandle::find_by_element_id(app, "PopupCustomSelect::panel")
            .next()
            .is_none()
    );
}

#[test]
fn custom_select_popup_dispatches_selection_requests() {
    let app = start_window(ActiveTab::DuplicateFiles);
    let requests = Rc::new(RefCell::new(Vec::new()));
    let captured = Rc::clone(&requests);
    let weak_app = app.as_weak();
    // Keep the real populate/update callbacks and capture apply requests without writing persisted settings.
    // The qualified setter marks this registration as a test-only override for the callback check.
    Callabler::on_select_items_custom_columns(&app.global::<Callabler>(), move |request| {
        let app = weak_app.upgrade().unwrap();
        let filters = app
            .global::<GuiState>()
            .get_custom_select_columns()
            .iter()
            .enumerate()
            .filter(|(_, column)| column.enabled)
            .map(|(index, column)| (index, column.filter_value))
            .collect::<Vec<_>>();
        captured.borrow_mut().push((request, filters));
    });

    open_popup(&app);
    let duplicate_filter = edit_last_filter(&app, ">= 2026-12-02 12:00");
    exercise_group_options(&app);
    click_action(&app, SELECT_LABEL);
    assert_eq!(
        *requests.borrow(),
        vec![(
            SelectItemsCustomColumnsRequest {
                select_mode: true,
                case_sensitive: true,
                leave_one_in_group: false,
                save_restore: true,
            },
            vec![(duplicate_filter, ">= 2026-12-02 12:00".into())]
        )]
    );

    app.global::<Settings>().set_popup_custom_select_save_restore(false);
    app.global::<GuiState>().set_active_tab(ActiveTab::EmptyFiles);
    resize(&app, WIDE_WINDOW);
    open_popup(&app);
    assert!(by_label(&app, GROUP_LABEL, AccessibleRole::Checkbox).is_none());
    let empty_filter = edit_last_filter(&app, "< 2025-01-01");
    click_action(&app, UNSELECT_LABEL);
    assert_eq!(requests.borrow().len(), 2);
    assert_eq!(
        requests.borrow()[1],
        (
            SelectItemsCustomColumnsRequest {
                select_mode: false,
                case_sensitive: false,
                leave_one_in_group: true,
                save_restore: false,
            },
            vec![(empty_filter, "< 2025-01-01".into())]
        )
    );

    open_popup(&app);
    edit_last_filter(&app, "2026-01-01");
    click_action(&app, CANCEL_LABEL);
    assert_eq!(requests.borrow().len(), 2, "Cancel dispatched a selection request");
    app.hide().unwrap();
}
