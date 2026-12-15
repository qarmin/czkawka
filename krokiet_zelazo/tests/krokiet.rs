use krokiet_zelazo::{
    Bottom, Krokiet, Msg, Popup, Screen,
    data::Tool,
    harness,
    options::{General, Pick, Selector, SubCheck, Switch},
    run, still,
};
use krokiet_zelazo_widgets::table_drag::ResizeStep;

/// Steps the application's clock tick by tick: each stage of the made-up scan schedules the next from its own time.
fn run_for(h: &mut zelazo::test::Harness<Krokiet>, milliseconds: u64) {
    for _ in 0..milliseconds / 50 {
        h.advance(50);
    }
}

#[test]
fn every_tool_after_a_scan_is_clean_with_its_columns() {
    for tool in Tool::ALL {
        let mut h = harness(still(tool), (1100, 760));
        h.assert_clean();
        assert!(
            h.rect(format!("tool-{}", tool.key()).as_str()).is_ok(),
            "{tool:?} in the list on the left"
        );
    }
}

#[test]
fn scanning_fills_the_list_and_checking_a_row_enables_the_destructive_buttons() {
    let mut h = harness(Krokiet::mock(), (1100, 760));
    assert!(
        h.rect("results-duplicate_files-row-0").is_err(),
        "nothing before a scan"
    );
    h.click("scan").unwrap();
    assert_eq!(h.text("summary-text").as_deref(), Some("Searching..."));
    assert!(h.rect("progress").is_ok(), "the progress panel while the stages run");
    run_for(&mut h, 2000);
    h.rect("progress").unwrap_err();
    assert_eq!(
        h.text("summary-text").as_deref(),
        Some("Found 5 duplicate files in 3 groups taking 585.94 KiB in 161ms")
    );
    let delete = h
        .tree()
        .unwrap()
        .nodes
        .iter()
        .find(|n| n.key.as_str() == "delete")
        .unwrap()
        .clone();
    assert!(delete.state.disabled, "nothing checked yet");
    h.click("results-duplicate_files-row-2-checkbox").unwrap();
    assert_eq!(h.app().checked(), 1);
    let delete = h
        .tree()
        .unwrap()
        .nodes
        .iter()
        .find(|n| n.key.as_str() == "delete")
        .unwrap()
        .clone();
    assert!(!delete.state.disabled);
    h.click("results-duplicate_files-row-1").unwrap();
    assert!(h.app().rows()[1].selected);
    h.assert_clean();
}

#[test]
fn tools_settings_about_and_the_bottom_panel_switch() {
    let mut h = harness(still(Tool::DuplicateFiles), (1100, 760));
    h.click("tool-big_files").unwrap();
    assert_eq!(h.app().screen, Screen::Tool(Tool::BigFiles));
    h.click("show-messages").unwrap();
    assert_eq!(h.app().bottom, Bottom::Messages);
    h.rect("messages").unwrap();
    h.click("show-messages").unwrap();
    assert_eq!(h.app().bottom, Bottom::Hidden);
    h.click("settings").unwrap();
    assert_eq!(h.app().popup, Some(Popup::Settings));
    h.rect("settings-popup").unwrap();
    h.click("settings-ok").unwrap();
    assert_eq!(h.app().popup, None);
    h.send(Msg::Show(Screen::About));
    assert!(h.rect("settings").is_err(), "the gear hides on the about screen");
    assert!(h.rect("actions").is_err(), "the about screen has no action buttons");
    h.click("left-toggle").unwrap();
    assert!(h.app().left_collapsed);
    h.assert_clean();
}

#[test]
fn the_command_line_writes_a_picture() {
    let dir = std::env::temp_dir().join(format!("zelazo-krokiet-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("k.png");
    let args = ["--png", path.to_str().unwrap(), "--tool", "2"].map(String::from);
    assert!(run(args).unwrap().starts_with("wrote"));
    assert!(std::fs::metadata(&path).unwrap().len() > 10_000);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn every_state_of_the_screenshots_is_clean() {
    for state in krokiet_zelazo::states::State::ALL {
        let app = state.build();
        harness(app, (1100, 760)).assert_clean();
    }
}

#[test]
fn the_select_menu_checks_all_but_one_per_group_and_delete_removes_after_ok() {
    let mut h = harness(still(Tool::DuplicateFiles), (1100, 760));
    h.click("select").unwrap();
    h.rect("select-menu").unwrap();
    h.click("select-menu-1").unwrap();
    assert!(h.rect("select-menu").is_err(), "the menu closes after a choice");
    assert_eq!(h.app().checked(), 5);
    h.click("delete").unwrap();
    assert_eq!(h.text("dialog-count").as_deref(), Some("5 items selected in 3 groups."));
    h.click("dialog-cancel").unwrap();
    assert_eq!(h.app().checked(), 5, "cancel keeps everything");
    h.click("delete").unwrap();
    h.click("dialog-ok").unwrap();
    assert!(h.app().rows().is_empty(), "one file left per group: no group is left");
    h.assert_clean();
}

#[test]
fn the_delete_dialog_warns_only_when_a_whole_group_is_checked() {
    let mut h = harness(still(Tool::DuplicateFiles), (1100, 760));
    h.click("select").unwrap();
    h.click("select-menu-1").unwrap();
    h.click("delete").unwrap();
    assert_eq!(h.text("dialog-all-in-group"), None, "one file per group stays");
    h.click("dialog-cancel").unwrap();
    h.click("select").unwrap();
    h.click("select-menu-9").unwrap();
    h.click("delete").unwrap();
    let warning = h.text("dialog-all-in-group").unwrap();
    assert!(warning.starts_with("All items selected in "), "{warning}");
}

#[test]
fn the_trash_dialog_notes_unsupported_volumes() {
    let mut h = harness(still(Tool::DuplicateFiles), (1100, 760));
    h.click("select").unwrap();
    h.click("select-menu-1").unwrap();
    h.click("trash").unwrap();
    let note = (0..4)
        .filter_map(|index| h.text(&format!("dialog-question-{index}")))
        .find(|line| line.starts_with("Note: not all volumes"));
    assert!(note.is_some(), "the trash dialog lacks the unsupported volumes note");
}

#[test]
fn the_move_dialog_counts_the_selected_items() {
    let mut h = harness(still(Tool::DuplicateFiles), (1100, 760));
    h.click("select").unwrap();
    h.click("select-menu-1").unwrap();
    h.click("move").unwrap();
    let count = (0..4)
        .filter_map(|index| h.text(&format!("dialog-question-{index}")))
        .find(|line| line.contains(" items selected"));
    assert!(count.is_some(), "the move dialog lacks the selected items line");
}

#[test]
fn the_context_menu_opens_where_the_row_was_pressed_and_acts_on_that_row() {
    let mut h = harness(still(Tool::BigFiles), (1100, 760));
    h.context_click("results-big_files-row-0").unwrap();
    assert!(h.app().rows()[0].selected, "the pressed row is focused");
    let menu = h.rect("context-menu").unwrap();
    let row = h.rect("results-big_files-row-0").unwrap();
    assert!(menu.x > row.x && menu.y > row.y);
    h.click("context-1-0").unwrap();
    assert_eq!(h.app().rows().len(), 8, "removed from the results");
    h.click("sort").unwrap();
    h.click("sort-menu-1").unwrap();
    assert_eq!(h.app().rows()[0].value(1), "IMG_0001.jpg", "reversed");
    h.assert_clean();
}

#[test]
fn settings_sections_and_options_switch_and_about_has_its_links() {
    let mut h = harness(still(Tool::DuplicateFiles), (1100, 760));
    h.click("settings").unwrap();
    assert!(h.app().settings.is_on(Switch::General(General::DarkTheme)));
    h.click("setting-general-dark-theme-box").unwrap();
    assert!(!h.app().settings.is_on(Switch::General(General::DarkTheme)));
    h.click("section-cache").unwrap();
    assert_eq!(h.app().settings.section, krokiet_zelazo::settings::Section::Cache);
    assert_eq!(h.text("cache-header").as_deref(), Some("Cache Settings"));
    h.click("section-selection").unwrap();
    h.click("setting-search-size-one-smallest-box").unwrap();
    assert!(h.app().settings.is_on(Switch::Select(Selector::Size, Pick::First)));
    h.click("settings-ok").unwrap();
    h.click("logo").unwrap();
    assert_eq!(h.app().screen, Screen::About);
    h.rect("about-diagnostic-info").unwrap();
    h.assert_clean();
}

#[test]
fn the_tool_settings_popup_picks_from_its_combo_lists_and_closes_with_ok() {
    let mut h = harness(still(Tool::DuplicateFiles), (1100, 760));
    h.click("tool-settings").unwrap();
    assert_eq!(h.text("subsetting-check-method-combo-value").as_deref(), Some("Hash"));
    h.click("subsetting-check-method-combo").unwrap();
    h.click("subsetting-check-method-combo-item-1").unwrap();
    assert_eq!(h.text("subsetting-check-method-combo-value").as_deref(), Some("Size"));
    h.rect("subsetting-check-method-combo-list").unwrap_err();
    h.click("subsetting-case-sensitive-only-name-modes--box").unwrap();
    assert!(
        h.app()
            .settings
            .is_on(Switch::Sub(Tool::DuplicateFiles, SubCheck::CaseSensitive))
    );
    h.click("subsettings-ok").unwrap();
    h.rect("subsettings").unwrap_err();
    h.click("tool-similar_images").unwrap();
    h.click("tool-settings").unwrap();
    assert_eq!(
        h.text("subsettings-title-text").as_deref(),
        Some("Subsettings - Similar Images")
    );
    h.assert_clean();
}

#[test]
fn a_scan_shows_its_stages_and_stop_ends_it_without_results() {
    let mut h = harness(Krokiet::mock(), (1100, 760));
    h.click("scan").unwrap();
    run_for(&mut h, 150);
    assert_eq!(h.text("progress-stage").as_deref(), Some("Scanning size of 8 file"));
    assert_eq!(h.text("progress-all-percent").as_deref(), Some("12%"));
    assert!(
        h.rect("scan").is_err() && h.rect("stop").is_ok(),
        "Stop takes the place of Scan"
    );
    h.click("stop").unwrap();
    assert_eq!(h.text("summary-text").as_deref(), Some("Stopping scan, please wait..."));
    run_for(&mut h, 100);
    assert_eq!(h.text("summary-text").as_deref(), Some("Scan was stopped"));
    assert!(h.app().rows().is_empty() && h.app().scanning().is_none());
    h.assert_clean();
}

#[test]
fn a_hundred_thousand_duplicates_scroll_select_and_delete_with_only_the_visible_rows_built() {
    let mut app = Krokiet::mock();
    app.mock_results = 100_000;
    let mut h = harness(app, (1100, 760));
    h.click("scan").unwrap();
    run_for(&mut h, 1300);
    assert_eq!(h.app().rows().len(), 125_000, "100 000 files and 25 000 group headers");
    let built = h
        .tree()
        .unwrap()
        .nodes
        .iter()
        .filter(|n| n.key.as_str().contains("-row-") && n.key.as_str().ends_with("-checkbox"))
        .count();
    assert!(built < 60, "only the rows on screen are nodes: {built}");
    h.scroll("results-duplicate_files-list", 0.0, 2_874_977.0).unwrap();
    assert!(
        h.rect("results-duplicate_files-row-124999").is_ok(),
        "the last row after scrolling to the end"
    );
    h.click("select").unwrap();
    h.click("select-menu-0").unwrap();
    assert_eq!(h.app().checked(), 75_000, "all but one file of every group");
    h.click("delete").unwrap();
    h.click("dialog-ok").unwrap();
    assert!(h.app().rows().is_empty());
    h.assert_clean();
}

#[test]
fn disk_usage_measures_into_a_treemap_and_shows_rings_on_demand() {
    let mut h = harness(Krokiet::mock(), (1100, 760));
    h.click("tool-disk_usage").unwrap();
    assert!(h.rect("disk-tile-0").is_err(), "nothing before a scan");
    h.click("scan").unwrap();
    run_for(&mut h, 800);
    assert_eq!(h.text("disk-tile-0-label").as_deref(), Some("data  5.68 MiB"));
    assert_eq!(
        h.text("summary-text").as_deref(),
        Some("Measured 12 files in 20ms, 5.68 MiB in total")
    );
    h.click("disk-rings").unwrap();
    assert!(h.rect("disk-sunburst").is_ok() && h.rect("disk-sector-0").is_ok());
    assert_eq!(h.text("disk-center-size").as_deref(), Some("5.68 MiB"));
    h.assert_clean();
}

/// A step of dragging a separator; the tests turn the fill off first, so the widths are pixels (scale 1).
fn resize(index: usize, dx: f32, ctrl: bool) -> Msg {
    resize_in(index, dx, ctrl, true)
}

fn resize_in(index: usize, dx: f32, ctrl: bool, fill: bool) -> Msg {
    Msg::ResizeColumn(ResizeStep {
        index,
        dx,
        ctrl,
        started: true,
        scale: 1.0,
        fill,
    })
}

#[test]
fn a_locked_column_keeps_its_width_against_the_window_but_its_own_separator_moves_it() {
    let mut h = harness(still(Tool::DuplicateFiles), (1100, 760));
    h.send(Msg::Switch(Switch::General(General::FillColumnWidths)));
    let width = |h: &mut zelazo::test::Harness<Krokiet>, at: usize| {
        h.rect(format!("results-duplicate_files-column-{at}").as_str())
            .unwrap()
            .width
    };
    h.rect("results-duplicate_files-column-2-lock").unwrap_err();
    h.send(Msg::LockColumn(2, None));
    h.rect("results-duplicate_files-column-2-lock").unwrap();
    let (before, next) = (width(&mut h, 2), width(&mut h, 3));
    h.send(resize(2, 40.0, false));
    assert!(
        (width(&mut h, 2) - before - 40.0).abs() < 0.5,
        "a locked column can be dragged"
    );
    assert!(
        (next - width(&mut h, 3) - 40.0).abs() < 0.5,
        "the neighbour pays for it"
    );
    h.assert_clean();
}

#[test]
fn without_fill_a_drag_changes_only_the_dragged_column_and_every_column_has_a_handle() {
    let mut h = harness(still(Tool::DuplicateFiles), (1100, 760));
    h.send(Msg::Switch(Switch::General(General::FillColumnWidths)));
    let width = |h: &mut zelazo::test::Harness<Krokiet>, at: usize| {
        h.rect(format!("results-duplicate_files-column-{at}").as_str())
            .unwrap()
            .width
    };
    for at in 1..5 {
        h.rect(format!("results-duplicate_files-column-{at}-grip").as_str())
            .unwrap();
    }
    h.rect("results-duplicate_files-column-0-grip").unwrap_err();
    let (before, next) = (width(&mut h, 4), width(&mut h, 3));
    h.send(resize_in(4, 25.0, false, false));
    assert!((width(&mut h, 4) - before - 25.0).abs() < 0.5);
    assert!((width(&mut h, 3) - next).abs() < 0.5);
}

#[test]
fn in_fill_mode_the_last_column_has_no_handle_and_the_checkbox_column_cannot_be_locked() {
    let mut h = harness(still(Tool::DuplicateFiles), (1100, 760));
    h.rect("results-duplicate_files-column-4-grip").unwrap_err();
    h.rect("results-duplicate_files-column-3-grip").unwrap();
    h.middle_click("results-duplicate_files-column-0-title-box").unwrap();
    assert_ne!(h.app().columns_locked(Tool::DuplicateFiles).first(), Some(&true));
}

#[test]
fn a_middle_click_on_a_column_title_locks_and_unlocks_it_as_in_krokiet() {
    let mut h = harness(still(Tool::DuplicateFiles), (1100, 760));
    let lock = "results-duplicate_files-column-2-lock";
    h.rect(lock).unwrap_err();
    h.middle_click("results-duplicate_files-column-2-title-box").unwrap();
    h.rect(lock).unwrap();
    h.middle_click("results-duplicate_files-column-2-title-box").unwrap();
    h.rect(lock).unwrap_err();
    h.assert_clean();
}

#[test]
fn locking_a_column_with_the_middle_button_changes_no_width_in_fill_mode() {
    let mut h = harness(still(Tool::DuplicateFiles), (1500, 760));
    let widths = |h: &mut zelazo::test::Harness<Krokiet>| -> Vec<f32> {
        (0..5)
            .map(|index| {
                h.rect(format!("results-duplicate_files-column-{index}").as_str())
                    .unwrap()
                    .width
            })
            .collect()
    };
    let before = widths(&mut h);
    for _ in 0..2 {
        h.middle_click("results-duplicate_files-column-2-title-box").unwrap();
        let after = widths(&mut h);
        for (index, (a, b)) in before.iter().zip(&after).enumerate() {
            assert!((a - b).abs() < 0.6, "column {index} went from {a} to {b}");
        }
    }
    h.assert_clean();
}

#[test]
fn the_manual_scale_zooms_the_window_only_while_it_is_on() {
    let mut h = harness(still(Tool::DuplicateFiles), (1100, 760));
    h.send(Msg::Scale(1.5));
    assert_eq!(
        h.runtime_mut().take_zoom(),
        None,
        "off: the slider alone changes nothing"
    );
    h.send(Msg::Switch(Switch::General(General::ManualScale)));
    assert_eq!(h.runtime_mut().take_zoom(), Some(1.5));
    h.send(Msg::Scale(2.0));
    assert_eq!(h.runtime_mut().take_zoom(), Some(2.0));
    h.send(Msg::Switch(Switch::General(General::ManualScale)));
    assert_eq!(h.runtime_mut().take_zoom(), Some(1.0));
}

#[test]
fn the_window_size_is_known_after_the_first_frame_and_follows_a_resize() {
    let mut h = harness(still(Tool::DuplicateFiles), (1100, 760));
    h.display_list().unwrap();
    assert_eq!(h.app().window, Some((1100, 760)));
    h.resize(900, 700);
    h.display_list().unwrap();
    assert_eq!(h.app().window, Some((900, 700)));
}

#[test]
fn a_drag_with_ctrl_squeezes_the_columns_right_of_the_separator() {
    let mut h = harness(still(Tool::DuplicateFiles), (1300, 760));
    h.send(Msg::Switch(Switch::General(General::FillColumnWidths)));
    let width = |h: &mut zelazo::test::Harness<Krokiet>, at: usize| {
        h.rect(format!("results-duplicate_files-column-{at}").as_str())
            .unwrap()
            .width
    };
    h.send(Msg::LockColumn(1, None));
    h.send(Msg::LockColumn(4, None));
    let before: Vec<f32> = (1..=4).map(|at| width(&mut h, at)).collect();
    h.send(resize(1, 30.0, true));
    let after: Vec<f32> = (1..=4).map(|at| width(&mut h, at)).collect();
    assert!((after[0] - before[0] - 30.0).abs() < 0.5, "{before:?} {after:?}");
    assert!(
        (after.iter().sum::<f32>() - before.iter().sum::<f32>()).abs() < 1.0,
        "total stays"
    );
    assert!(after[1] < before[1]);
    h.assert_clean();
}

#[test]
fn fill_mode_spreads_the_columns_over_the_window_and_off_keeps_their_widths() {
    let mut h = harness(still(Tool::DuplicateFiles), (1300, 760));
    let list = |h: &mut zelazo::test::Harness<Krokiet>| h.rect("results-duplicate_files-list").unwrap().width;
    let last = |h: &mut zelazo::test::Harness<Krokiet>| {
        let rect = h.rect("results-duplicate_files-column-4").unwrap();
        rect.x + rect.width
    };
    h.advance(50);
    let list_width = list(&mut h);
    let (end, left) = (last(&mut h), h.rect("results-duplicate_files-list").unwrap().x);
    assert!(
        (end - (left + list_width)).abs() < 40.0,
        "the last column ends at the edge: {end} {left} {list_width}"
    );
    h.send(Msg::Switch(Switch::General(General::FillColumnWidths)));
    h.advance(50);
    assert!(
        last(&mut h) < left + list_width - 100.0,
        "without fill the columns keep their widths"
    );
}

#[test]
fn the_crop_popup_greys_the_codec_until_re_encode_is_checked() {
    let mut h = harness(still(Tool::VideoOptimizer), (1100, 760));
    h.send(Msg::Choose(krokiet_zelazo::options::Combo::OptimizerMode, 0));
    h.send(Msg::Open(krokiet_zelazo::Popup::Optimize));
    let _ = h.click("optimize-codec-combo");
    assert!(
        h.rect("optimize-codec-combo-list").is_err(),
        "a greyed combo does not open"
    );
    h.send(Msg::Switch(Switch::Dialog(
        krokiet_zelazo::options::DialogOption::CropReencode,
    )));
    h.click("optimize-codec-combo").unwrap();
    h.rect("optimize-codec-combo-list").unwrap();
}

#[test]
fn a_table_wider_than_the_window_is_squeezed_to_fit_it() {
    let mut h = harness(still(Tool::VideoOptimizer), (1100, 760));
    h.advance(50);
    let last = h.rect("results-video_optimizer-column-9").unwrap();
    let list = h.rect("results-video_optimizer-list").unwrap();
    assert!(
        last.x + last.width <= list.x + list.width + 1.0,
        "the last column ends inside the list: {last:?} {list:?}"
    );
}

#[test]
fn the_similarity_of_similar_images_is_a_slider_in_the_tool_settings() {
    let mut h = harness(still(Tool::SimilarImages), (1100, 760));
    h.click("tool-settings").unwrap();
    h.rect("subsetting-max-difference-slider").unwrap();
    assert_eq!(h.text("subsetting-max-difference-value").as_deref(), Some("(10/40)"));
    h.send(Msg::SettingText(
        krokiet_zelazo::options::TextField::ImagesMaxDifference,
        "12".to_owned(),
    ));
    assert_eq!(h.text("subsetting-max-difference-value").as_deref(), Some("(12/40)"));
    h.assert_clean();
}

#[test]
fn clean_cache_asks_over_the_settings_and_other_apps_opens_from_about() {
    let mut h = harness(still(Tool::DuplicateFiles), (1100, 760));
    h.click("settings").unwrap();
    h.click("section-cache").unwrap();
    h.click("clean-cache").unwrap();
    assert_eq!(h.app().popup, Some(Popup::CleanCache));
    h.rect("settings-popup").unwrap();
    h.click("dialog-cancel").unwrap();
    assert_eq!(h.app().popup, Some(Popup::Settings), "cancel returns to the settings");
    h.click("clean-cache").unwrap();
    h.click("dialog-ok").unwrap();
    assert_eq!(h.app().popup, Some(Popup::Settings));
    assert!(
        h.app()
            .messages
            .last()
            .is_some_and(|note| note.starts_with("Cleaned the outdated cache"))
    );
    h.click("settings-ok").unwrap();
    h.click("logo").unwrap();
    h.click("about-other-apps").unwrap();
    assert_eq!(h.app().popup, Some(Popup::OtherApps));
    h.rect("other-app-5").unwrap();
    h.assert_clean();
}

#[test]
fn sizes_and_dates_start_locked_as_in_krokiet() {
    let mut h = harness(still(Tool::DuplicateFiles), (1300, 760));
    h.rect("results-duplicate_files-column-1-lock").unwrap();
    assert_eq!(
        h.app().columns_locked(Tool::DuplicateFiles),
        [false, true, false, false, true]
    );
    h.rect("results-duplicate_files-column-2-lock").unwrap_err();
    h.assert_clean();
}

#[test]
fn a_plain_drag_of_a_separator_moves_it_between_two_columns() {
    let mut h = harness(still(Tool::DuplicateFiles), (1100, 760));
    let width = |h: &mut zelazo::test::Harness<Krokiet>, column: usize| {
        h.rect(format!("results-duplicate_files-column-{column}").as_str())
            .unwrap()
            .width
    };
    let (left, right) = (width(&mut h, 2), width(&mut h, 3));
    let grip = h.rect("results-duplicate_files-column-2-grip").unwrap();
    let (x, y) = (grip.x + grip.width / 2.0, grip.y + grip.height / 2.0);
    h.drag("results-duplicate_files-column-2-grip", (x + 25.0, y)).unwrap();
    let (new_left, new_right) = (width(&mut h, 2), width(&mut h, 3));
    assert!(new_left > left + 20.0, "left column grows");
    assert!(new_right < right - 20.0, "right neighbour shrinks");
    assert!(
        (new_left + new_right - left - right).abs() < 0.5,
        "the pair keeps its width"
    );
    h.assert_clean();
}

fn collecting() -> krokiet_zelazo::scan::Stage {
    krokiet_zelazo::scan::Stage {
        label: "Scanning size of 1523 file".to_owned(),
        indeterminate: true,
        count: 8,
        ..krokiet_zelazo::scan::Stage::idle()
    }
}

#[test]
fn a_stage_without_a_measure_hides_the_current_bar_as_krokiet_does() {
    let mut h = harness(Krokiet::mock(), (1100, 760));
    h.click("scan").unwrap();
    let id = h.app().scanning().unwrap().id;
    h.send(Msg::ScanProgress(Tool::DuplicateFiles, id, collecting()));
    h.advance(1);
    assert!(
        h.rect("progress-current-bar").is_err(),
        "no current bar while indeterminate"
    );
    h.rect("progress-current-percent").unwrap_err();
    h.rect("progress-all-bar").unwrap();
    let measured = krokiet_zelazo::scan::Stage {
        current_percent: Some(37),
        indeterminate: false,
        ..collecting()
    };
    h.send(Msg::ScanProgress(Tool::DuplicateFiles, id, measured));
    h.advance(1);
    assert_eq!(h.text("progress-current-percent").as_deref(), Some("37%"));
}

#[test]
fn a_late_report_of_an_older_scan_is_dropped_and_the_slide_keeps_moving() {
    let mut h = harness(Krokiet::mock(), (1100, 760));
    h.click("scan").unwrap();
    let id = h.app().scanning().unwrap().id;
    h.send(Msg::ScanProgress(Tool::DuplicateFiles, id + 1, collecting()));
    assert_ne!(h.app().scanning().unwrap().stage.label, "Scanning size of 1523 file");
    let before = h.app().scanning().unwrap().stage.slide;
    h.advance(100);
    assert!(
        (h.app().scanning().unwrap().stage.slide - before).abs() > f32::EPSILON,
        "the slide moves with time"
    );
}
