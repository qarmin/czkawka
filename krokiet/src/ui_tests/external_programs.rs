use std::{cell::RefCell, rc::Rc, thread, time::Duration};

use i_slint_backend_testing::ElementHandle;
use slint::{
    ComponentHandle, LogicalPosition, Model, ModelRc, SharedString,
    platform::{Key, PointerEventButton, WindowEvent},
};

use super::{center, rows, start_window, visible_sort_areas};
use crate::{
    ActiveTab, Callabler, ExternalProgram, GuiState, MainWindow, Settings, SettingsSection, ShortcutConflict,
    SingleMainListModel,
    external_program_changes::tests::{describe, groups, opened, update_as_after_program},
    settings::external_programs::set_external_programs_model,
};

const EXTERNAL_PROGRAM_BUTTON_ID: &str = "ActionButtons::external-program-button";
const ROW_AREA_ID: &str = "SelectableTableView::touch-area";

pub(super) async fn all_scenarios() {
    external_program_button_follows_highlighted_rows();
    menu_key_opens_list_of_programs_with_shortcuts().await;
    shortcuts_work_without_the_list_when_enabled().await;
    enter_opens_one_file_and_starts_program_with_two().await;
    list_has_only_programs_for_the_number_of_highlighted_rows().await;
    pressed_keys_become_shortcuts();
    programs_are_reordered_by_dragging().await;
    keys_pressed_in_other_window_do_not_change_results().await;
    files_changed_by_program_leave_results_when_rows_are_not_in_use().await;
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

// Sets what the real window remembers before every key press
fn press_shortcut(app: &MainWindow, shortcut: &str, text: impl Into<SharedString>) {
    app.global::<GuiState>().set_pressed_shortcut(shortcut.into());
    press_key(app, text);
}

fn program(command: &str, shortcut: &str) -> ExternalProgram {
    ExternalProgram {
        command: command.into(),
        shortcut: shortcut.into(),
        ..Default::default()
    }
}

// The programs do not exist, so error messages tell which ones were started
struct StartedPrograms(Rc<RefCell<Vec<SharedString>>>);

impl StartedPrograms {
    fn connect(app: &MainWindow) -> Self {
        let messages = Rc::new(RefCell::new(Vec::new()));
        let messages_in_callback = Rc::clone(&messages);
        app.on_show_error_popup(move |message| messages_in_callback.borrow_mut().push(message));
        Self(messages)
    }

    fn assert(&self, expected: &[&str], context: &str) {
        let messages = self.0.take();
        assert_eq!(messages.len(), expected.len(), "{context}: {messages:?}");
        // Translations mark both ends of an inserted text
        for (message, program) in messages.iter().zip(expected) {
            assert!(
                message.contains(&format!("\"\u{2068}{program}\u{2069}\":")),
                "{context}: {message}"
            );
        }
    }
}

// Results with one highlighted row
async fn start_window_with_results() -> (MainWindow, StartedPrograms) {
    let app = start_window();
    crate::connect_row_selection::connect_row_selections(&app);
    crate::connect_external_programs::connect_external_programs(&app);
    app.global::<GuiState>().set_active_tab(ActiveTab::DuplicateFiles);
    app.set_duplicate_files_model(grouped_rows(false));
    crate::connect_row_selection::reset_selection(&app, ActiveTab::DuplicateFiles, true);
    visible_row_areas(&app)[1].single_click(PointerEventButton::Left).await;
    let started = StartedPrograms::connect(&app);
    (app, started)
}

async fn menu_key_opens_list_of_programs_with_shortcuts() {
    let (app, started) = start_window_with_results().await;
    let mut programs = (0..12)
        .map(|i| program(&format!("missing-{i}"), ""))
        .collect::<Vec<_>>();
    programs[3].shortcut = "Space".into();
    set_external_programs_model(&app, programs);

    press_shortcut(&app, "F8", Key::F8);
    press_shortcut(&app, "1", "1");
    started.assert(&[], "one row without a reference");

    app.global::<Callabler>().invoke_row_reverse_item_selection(2);
    app.set_processing(true);
    press_shortcut(&app, "F8", Key::F8);
    press_shortcut(&app, "1", "1");
    started.assert(&[], "files are processed");
    app.set_processing(false);

    let checked = || app.get_duplicate_files_model().iter().filter(|row| row.checked).count();
    for (shortcut, text, expected) in [
        ("1", "1", "missing-0"),
        // It would check rows without the list
        ("Space", " ", "missing-3"),
        ("4", "4", "missing-4"),
        ("0", "0", "missing-10"),
        ("Alt+1", "1", "missing-11"),
        // What a shifted digit types depends on the layout
        ("1", "&", "missing-0"),
    ] {
        press_shortcut(&app, "F8", Key::F8);
        press_shortcut(&app, "X", "x");
        press_shortcut(&app, "Ctrl+1", "1");
        press_shortcut(&app, shortcut, text);
        started.assert(&[expected], shortcut);
        assert_eq!(checked(), 0, "{shortcut}");
    }
    press_shortcut(&app, "1", "1");
    started.assert(&[], "list is closed after choosing");

    press_shortcut(&app, "F8", Key::F8);
    press_shortcut(&app, "Escape", Key::Escape);
    press_shortcut(&app, "1", "1");
    started.assert(&[], "list is closed after Escape");

    app.global::<Settings>().set_external_programs_menu_key("Ctrl+O".into());
    press_shortcut(&app, "F8", Key::F8);
    press_shortcut(&app, "1", "1");
    started.assert(&[], "other key is set");
    press_shortcut(&app, "Ctrl+O", "o");
    press_shortcut(&app, "1", "1");
    started.assert(&["missing-0"], "other key is set");
}

async fn shortcuts_work_without_the_list_when_enabled() {
    let (app, started) = start_window_with_results().await;
    let settings = app.global::<Settings>();
    let callabler = app.global::<Callabler>();
    set_external_programs_model(
        &app,
        vec![
            program("missing-a", ""),
            program("missing-b -x", "Ctrl+Shift+B"),
            program("missing-c", "Space"),
        ],
    );
    settings.set_external_programs_direct_shortcuts(true);
    callabler.invoke_external_programs_changed();
    let programs = settings.get_external_programs().iter().collect::<Vec<_>>();
    let conflicts = programs.iter().map(|p| p.shortcut_conflict).collect::<Vec<_>>();
    assert_eq!(
        conflicts,
        [ShortcutConflict::None, ShortcutConflict::None, ShortcutConflict::Full]
    );

    press_shortcut(&app, "1", "1");
    started.assert(&[], "one row without a reference");
    callabler.invoke_row_reverse_item_selection(2);
    app.set_processing(true);
    press_shortcut(&app, "1", "1");
    started.assert(&[], "files are processed");
    app.set_processing(false);

    press_shortcut(&app, "1", "1");
    press_shortcut(&app, "Ctrl+Shift+B", "B");
    press_shortcut(&app, "B", "b");
    started.assert(&["missing-a", "missing-b -x"], "without the list");
    press_shortcut(&app, "Space", " ");
    started.assert(&[], "key of the results");
    assert_eq!(
        app.get_duplicate_files_model().iter().filter(|row| row.checked).count(),
        2
    );
    press_shortcut(&app, "1", Key::End);
    started.assert(&["missing-a"], "digit of the numeric keypad with other text");
    press_shortcut(&app, "F8", Key::F8);
    press_shortcut(&app, "Ctrl+Shift+B", "B");
    started.assert(&["missing-b -x"], "with the list");
}

async fn enter_opens_one_file_and_starts_program_with_two() {
    let (app, started) = start_window_with_results().await;
    let settings = app.global::<Settings>();
    let callabler = app.global::<Callabler>();
    // Without pressing it, because then the results would open the file
    let is_left_to_results = || {
        app.global::<GuiState>().set_pressed_shortcut("Enter".into());
        !callabler.invoke_external_programs_key_pressed()
    };

    for direct in [true, false] {
        // The second time Enter is the key of the list, which starts the only program
        let shortcut = if direct { "Enter" } else { "" };
        settings.set_external_programs_direct_shortcuts(direct);
        settings.set_external_programs_menu_key(if direct { "F8" } else { "Enter" }.into());
        set_external_programs_model(&app, vec![program("missing", shortcut)]);

        // Row 1 has a reference file, which would be enough for F8
        app.set_duplicate_files_model(grouped_rows(true));
        crate::connect_row_selection::reset_selection(&app, ActiveTab::DuplicateFiles, true);
        visible_row_areas(&app)[1].single_click(PointerEventButton::Left).await;
        assert!(app.global::<GuiState>().get_external_programs_available());
        assert!(is_left_to_results(), "one row");

        callabler.invoke_row_reverse_item_selection(2);
        press_shortcut(&app, "Enter", Key::Return);
        started.assert(&["missing"], "two rows");

        app.set_processing(true);
        assert!(is_left_to_results(), "files are processed");
        app.set_processing(false);

        let mut images_only = program("missing", shortcut);
        images_only.files = crate::ExternalProgramFiles::Images;
        set_external_programs_model(&app, vec![images_only]);
        assert!(is_left_to_results(), "no program for these files");
    }
}

async fn list_has_only_programs_for_the_number_of_highlighted_rows() {
    let (app, started) = start_window_with_results().await;
    let callabler = app.global::<Callabler>();
    let programs = ["pair", "all-a %*", "all-b %*", "from-two %2 %*"].map(|command| program(command, ""));
    set_external_programs_model(&app, programs.to_vec());
    app.global::<Settings>().set_external_programs_direct_shortcuts(true);
    callabler.invoke_external_programs_changed();

    // Row 1 is highlighted
    for (added_row, names, first_started) in [
        (None, vec!["all-a", "all-b"], &["all-a %*"][..]),
        (
            Some(2),
            vec!["pair", "all-a", "all-b", "from-two"],
            &["pair", "all-a %*"],
        ),
        (Some(4), vec!["all-a", "all-b", "from-two"], &["all-a %*"]),
    ] {
        if let Some(row) = added_row {
            callabler.invoke_row_reverse_item_selection(row);
        }
        assert!(callabler.invoke_open_in_external_program());
        let model = app.global::<GuiState>().get_matching_external_programs();
        assert_eq!(
            model.iter().map(|item| item.name.to_string()).collect::<Vec<_>>(),
            names
        );
        press_shortcut(&app, "1", "1");
        press_shortcut(&app, "2", "2");
        started.assert(first_started, &format!("{names:?}"));
    }
}

fn pressed_keys_become_shortcuts() {
    let app = start_window();
    crate::connect_external_programs::connect_external_programs(&app);
    let settings = app.global::<Settings>();
    let callabler = app.global::<Callabler>();
    set_external_programs_model(&app, vec![program("a", ""), program("b", "")]);
    let shortcuts = || {
        let programs = settings.get_external_programs();
        programs
            .iter()
            .map(|p| p.active_shortcut.to_string())
            .collect::<Vec<_>>()
    };
    assert_eq!(shortcuts(), ["1", "2"]);

    let press = |shortcut: &str| app.global::<GuiState>().set_pressed_shortcut(shortcut.into());
    press("");
    assert!(!callabler.invoke_record_external_program_shortcut(1), "only a modifier");
    assert!(!callabler.invoke_record_external_programs_menu_key(), "only a modifier");
    press("1");
    assert!(callabler.invoke_record_external_program_shortcut(1));
    assert_eq!(shortcuts(), ["2", "1"]);
    assert!(callabler.invoke_record_external_programs_menu_key());
    assert_eq!(settings.get_external_programs_menu_key(), "1");

    callabler.invoke_reset_external_program_shortcut(1);
    callabler.invoke_reset_external_programs_menu_key();
    assert_eq!(shortcuts(), ["1", "2"]);
    assert_eq!(settings.get_external_programs_menu_key(), "F8");
}

async fn programs_are_reordered_by_dragging() {
    let app = start_window();
    crate::connect_external_programs::connect_external_programs(&app);
    let settings = app.global::<Settings>();
    settings.set_settings_section(SettingsSection::ExternalPrograms);
    app.invoke_shot_open("settings".into());
    let commands = || {
        let programs = settings.get_external_programs();
        programs.iter().map(|p| p.command.to_string()).collect::<String>()
    };

    // Rows in units of the distance between them, so 0.4 is not enough to change the place
    for (from, rows, expected) in [
        (0, 1.0, "bacd"),
        (0, 2.0, "bcad"),
        (3, -3.0, "dabc"),
        (1, 0.4, "abcd"),
        (2, 50.0, "abdc"),
        (2, -50.0, "cabd"),
    ] {
        set_external_programs_model(&app, ["a", "b", "c", "d"].map(|name| program(name, "")).to_vec());
        slint::platform::update_timers_and_animations();
        let handles = ElementHandle::find_by_element_id(&app, "DragHandle::touch-area").collect::<Vec<_>>();
        assert_eq!(handles.len(), 4);
        let step = handles[1].absolute_position().y - handles[0].absolute_position().y;
        let start = center(&handles[from]);
        let end = LogicalPosition::new(start.x, start.y + rows * step);
        handles[from].drag(end, PointerEventButton::Left).await;
        assert_eq!(commands(), expected, "{from} by {rows}");
    }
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
        update_as_after_program(&app, vec![opened("c", 3), opened("e", 5)]);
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

    set_external_programs_model(&app, vec![program("meld", "")]);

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

        set_external_programs_model(&app, vec![program("meld", ""), program("tool %*", "")]);
        assert_eq!(
            external_program_button_enabled(&app),
            Some(true),
            "all rows, after a change of programs"
        );
        callabler.invoke_row_reverse_single_unique_item(1);
        assert_eq!(
            external_program_button_enabled(&app),
            Some(true),
            "one row of any number"
        );
        callabler.invoke_row_reverse_item_selection(1);
        assert_eq!(
            external_program_button_enabled(&app),
            Some(false),
            "no rows of any number"
        );
        set_external_programs_model(&app, vec![program("meld", "")]);
    }
}
