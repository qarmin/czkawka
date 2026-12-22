use krokiet::{
    Bottom, Krokiet, Msg, Popup, Screen,
    data::Tool,
    harness,
    options::{General, Pick, Selector, SubCheck, Switch},
    run, still,
    widgets::table_drag::ResizeStep,
};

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
    run_for(&mut h, 3000);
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
    assert!(h.rect("settings").is_ok(), "the gear stays on the about screen");
    assert!(h.rect("logo").is_err(), "the small logo hides on the about screen");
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
    for state in krokiet::states::State::ALL {
        let app = state.build();
        harness(app, (1100, 760)).assert_clean();
    }
}

#[test]
fn every_state_is_clean_in_the_light_theme() {
    for state in krokiet::states::State::ALL {
        let mut h = harness(state.build(), (1100, 760));
        h.set_theme(krokiet::widgets::theme(false));
        h.assert_clean();
    }
}

/// The size the real application opens with when no preset saved one.
#[test]
fn every_state_is_clean_in_the_default_window_of_the_real_application() {
    for state in krokiet::states::State::ALL {
        harness(state.build(), (800, 600)).assert_clean();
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
fn the_options_of_the_move_dialog_line_up_on_one_left_edge() {
    let mut h = harness(still(Tool::DuplicateFiles), (1100, 760));
    h.click("select").unwrap();
    h.click("select-menu-1").unwrap();
    h.click("move").unwrap();
    let lefts: Vec<f32> = ["copy", "preserve", "rename"]
        .iter()
        .filter_map(|word| {
            let option = krokiet::options::DialogOption::MOVE
                .iter()
                .find(|option| option.label().to_lowercase().contains(word))?;
            let key = format!(
                "dialog-option-{}-box",
                krokiet::settings::slug(&Switch::Dialog(*option).path())
            );
            h.rect(key.as_str()).ok().map(|rect| rect.x)
        })
        .collect();
    assert_eq!(lefts.len(), 3, "all three options are shown");
    assert!(
        lefts.windows(2).all(|pair| (pair[0] - pair[1]).abs() < 0.5),
        "{lefts:?}"
    );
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
    assert_eq!(h.app().settings.section, krokiet::settings::Section::Cache);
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
    assert_eq!(h.text("progress-all-percent").as_deref(), Some("6%"));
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
    run_for(&mut h, 2600);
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
fn the_tree_list_of_the_rings_expands_folders_and_picks_rows() {
    let mut h = harness(Krokiet::mock(), (1100, 760));
    h.click("tool-disk_usage").unwrap();
    h.click("scan").unwrap();
    run_for(&mut h, 800);
    h.click("disk-rings").unwrap();
    assert!(h.rect("disk-row-1").is_ok(), "the root lists its children");
    let before = (0..40)
        .take_while(|index| h.rect(format!("disk-row-{index}").as_str()).is_ok())
        .count();
    h.click("disk-row-1-chevron-hit").unwrap();
    assert_eq!(h.app().disk.expanded.len(), 1);
    let after = (0..40)
        .take_while(|index| h.rect(format!("disk-row-{index}").as_str()).is_ok())
        .count();
    assert!(after > before, "the folder shows its content: {before} -> {after}");
    h.click("disk-row-2").unwrap();
    assert!(h.app().disk.selected.is_some());
    h.click("disk-row-1-chevron-hit").unwrap();
    assert!(h.app().disk.expanded.is_empty());
    h.click("disk-row-1").unwrap();
    let picked = h.app().disk.selected.clone();
    h.key(zelazo::app::Key::Down).unwrap();
    assert_ne!(h.app().disk.selected, picked, "the arrow moves the pick");
    h.key(zelazo::app::Key::Up).unwrap();
    assert_eq!(h.app().disk.selected, picked);
    h.send(Msg::DiskRowMenu(vec!["Documents".to_owned()], 30.0, 10.0));
    h.rect("disk-menu").unwrap();
    assert_eq!(h.text("disk-menu-0-label").as_deref(), Some("Open folder"));
    h.assert_clean();
    h.click("disk-menu-2").unwrap();
    assert!(h.app().disk.menu.is_none());
}

#[test]
fn the_tree_list_of_the_rings_stays_clean_with_every_folder_open_in_a_small_window() {
    for size in [(1100, 760), (800, 600)] {
        let mut h = harness(Krokiet::mock(), size);
        h.send(Msg::Show(Screen::Tool(Tool::DiskUsage)));
        h.click("scan").unwrap();
        run_for(&mut h, 800);
        h.click("disk-rings").unwrap();
        for _ in 0..6 {
            let tree = h.app().disk.tree.clone().unwrap();
            let mut open = Vec::new();
            fn walk(node: &krokiet::disk_tree::Node, path: &mut Vec<String>, open: &mut Vec<Vec<String>>) {
                if node.is_folder() {
                    open.push(path.clone());
                }
                for child in &node.children {
                    path.push(child.name.clone());
                    walk(child, path, open);
                    path.pop();
                }
            }
            walk(&tree, &mut Vec::new(), &mut open);
            for path in open {
                if !h.app().disk.expanded.contains(&path) && !path.is_empty() {
                    h.send(Msg::DiskExpand(path));
                }
            }
        }
        h.advance(30);
        h.assert_clean();
    }
}

#[test]
fn disk_usage_measures_into_a_treemap_and_shows_rings_on_demand() {
    let mut h = harness(Krokiet::mock(), (1100, 760));
    h.click("tool-disk_usage").unwrap();
    assert!(h.rect("disk-treemap-area").is_err(), "nothing before a scan");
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

#[test]
fn the_pointer_over_a_treemap_tile_shows_the_card_of_the_item() {
    let mut h = harness(Krokiet::mock(), (1100, 760));
    h.click("tool-disk_usage").unwrap();
    h.click("scan").unwrap();
    run_for(&mut h, 800);
    h.rect("disk-hover").unwrap_err();
    let area = h.rect("disk-treemap-area").unwrap();
    let on_a_file = [0.25, 0.5, 0.75, 0.9].iter().any(|share| {
        h.hover((area.x + area.width * share, area.y + area.height * share))
            .unwrap();
        h.rect("disk-hover").is_ok()
    });
    assert!(on_a_file, "a box of the treemap has a card");
    assert!(h.text("disk-hover-share").unwrap().contains('%'));
    assert!(!h.text("disk-hover-size").unwrap().is_empty());
    assert!(h.text("disk-hover-kind").unwrap().starts_with("File"));
    let card = h.rect("disk-hover").unwrap();
    let path = h.rect("disk-hover-path").unwrap();
    assert!(path.height < 24.0, "the path stays on one line: {path:?}");
    assert!(
        card.x >= area.x && card.x + card.width <= area.x + area.width,
        "card inside the chart"
    );
    h.assert_clean();
}

#[test]
fn the_card_is_shown_over_every_part_of_the_treemap() {
    let mut h = harness(Krokiet::mock(), (1100, 760));
    h.click("tool-disk_usage").unwrap();
    h.click("scan").unwrap();
    run_for(&mut h, 800);
    let area = h.rect("disk-treemap-area").unwrap();
    let steps = 14;
    for row in 1..steps {
        for column in 1..steps {
            let point = (
                area.x + area.width * column as f32 / steps as f32,
                area.y + area.height * row as f32 / steps as f32,
            );
            h.hover(point).unwrap();
            h.hover((point.0 + 0.5, point.1)).unwrap();
            assert!(
                h.rect("disk-hover").is_ok(),
                "no card at {point:?} area {area:?} tile {:?}",
                h.hovered_at(point.0, point.1)
            );
            let card = h.rect("disk-hover").unwrap();
            assert!(
                card.x >= area.x && card.x + card.width <= area.x + area.width,
                "card sideways at {point:?}"
            );
            assert!(
                card.y >= area.y && card.y + card.height <= area.y + area.height,
                "card vertically at {point:?}"
            );
        }
    }
    h.assert_clean();
}

#[test]
fn the_location_row_shares_the_toolbar_when_there_is_room() {
    let mut h = harness(Krokiet::mock(), (1100, 760));
    h.click("tool-disk_usage").unwrap();
    h.click("scan").unwrap();
    run_for(&mut h, 800);
    let modes = h.rect("disk-treemap").unwrap();
    let up = h.rect("disk-zoom-up").unwrap();
    assert!(
        (modes.y - up.y).abs() < 12.0,
        "the arrow sits in the toolbar row: {modes:?} {up:?}"
    );
    h.assert_clean();
}

#[test]
fn the_wheel_zooms_towards_the_picked_item_and_stops_at_its_folder_as_krokiets_does() {
    let mut h = harness(Krokiet::mock(), (1100, 760));
    h.click("tool-disk_usage").unwrap();
    h.click("scan").unwrap();
    run_for(&mut h, 800);
    let area = h.rect("disk-treemap-area").unwrap();
    let point = (area.x + area.width * 0.3, area.y + area.height * 0.6);
    h.hover(point).unwrap();
    assert!(
        h.pinch(point, 1.1).unwrap().is_some(),
        "something listens to the wheel over the treemap"
    );
    assert!(
        h.app().disk.zoom.is_empty(),
        "nothing is picked, so there is nowhere to zoom to"
    );
    h.send(Msg::DiskSelect(vec![
        "Documents".to_owned(),
        "old".to_owned(),
        "holiday.jpg".to_owned(),
    ]));
    h.pinch(point, 1.1).unwrap();
    assert_eq!(h.app().disk.zoom, ["Documents"]);
    h.pinch(point, 1.1).unwrap();
    assert_eq!(h.app().disk.zoom, ["Documents", "old"]);
    h.pinch(point, 1.1).unwrap();
    assert_eq!(
        h.app().disk.zoom,
        ["Documents", "old"],
        "a file is as deep as the wheel goes: its folder"
    );
    h.pinch(point, 0.9).unwrap();
    assert_eq!(h.app().disk.zoom, ["Documents"], "one level out per step");
    h.pinch(point, 0.9).unwrap();
    h.pinch(point, 0.9).unwrap();
    assert!(h.app().disk.zoom.is_empty());
    h.assert_clean();
}

#[test]
fn a_click_on_the_treemap_picks_an_item_with_a_line_under_the_chart_and_the_wheel_zooms_towards_it() {
    let mut h = harness(Krokiet::mock(), (1100, 760));
    h.click("tool-disk_usage").unwrap();
    h.click("scan").unwrap();
    run_for(&mut h, 800);
    assert_eq!(h.text("disk-selection-text").as_deref(), Some(""));
    h.click("disk-treemap-area").unwrap();
    let line = h.text("disk-selection-text").unwrap();
    assert!(line.contains("  -  ") && line.ends_with("%)"), "{line}");
    assert!(h.app().disk.selected.is_some());
    h.send(Msg::DiskSelect(vec!["Documents".to_owned(), "old".to_owned()]));
    h.send(Msg::DiskWheel(true));
    assert_eq!(h.app().disk.zoom, ["Documents"]);
    h.send(Msg::DiskWheel(false));
    assert!(h.app().disk.zoom.is_empty());
    h.send(Msg::DiskMenu(vec!["Documents".to_owned()], 40.0, 30.0));
    assert!(h.app().disk.menu.is_some());
    assert_eq!(h.text("disk-menu-0-label").as_deref(), Some("Open folder"));
    h.send(Msg::DiskMenu(
        vec!["Documents".to_owned(), "report.pdf".to_owned()],
        40.0,
        30.0,
    ));
    assert_eq!(h.text("disk-menu-0-label").as_deref(), Some("Open file"));
    h.send(Msg::DiskMenu(vec!["Documents".to_owned()], 40.0, 30.0));
    h.click("disk-menu-3").unwrap();
    assert!(h.app().disk.menu.is_none());
    assert!(h.app().disk.tree.as_ref().is_some());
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
        ended: false,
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
fn the_locks_of_the_columns_survive_an_export_and_an_import() {
    let mut h = harness(still(Tool::DuplicateFiles), (1100, 760));
    h.middle_click("results-duplicate_files-column-2-title-box").unwrap();
    let locked = h.app().columns_locked(Tool::DuplicateFiles);
    let exported = h.app().columns.export_locks();
    let mut fresh = h.app().columns.clone();
    fresh.import_locks(&std::collections::BTreeMap::new());
    assert_ne!(fresh.locked(Tool::DuplicateFiles), locked);
    fresh.import_locks(&exported);
    assert_eq!(fresh.locked(Tool::DuplicateFiles), locked);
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
    h.send(Msg::Choose(krokiet::options::Combo::OptimizerMode, 0));
    h.send(Msg::Open(krokiet::Popup::Optimize));
    let _ = h.click("optimize-codec-combo");
    assert!(
        h.rect("optimize-codec-combo-list").is_err(),
        "a greyed combo does not open"
    );
    h.send(Msg::Switch(Switch::Dialog(
        krokiet::options::DialogOption::CropReencode,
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
        krokiet::options::TextField::ImagesMaxDifference,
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
fn the_diagnostic_popup_of_about_shows_the_version_and_tests_a_file() {
    let mut h = harness(Krokiet::mock(), (1100, 760));
    h.click("logo").unwrap();
    h.click("about-diagnostic-info").unwrap();
    assert_eq!(h.app().popup, Some(Popup::Diagnostic));
    assert!(h.text("diagnostic-line-0").is_some());
    h.rect("diagnostic-test-result").unwrap_err();
    h.click("diagnostic-test-file").unwrap();
    assert!(h.text("diagnostic-test-result").unwrap().starts_with("OK - "));
    h.assert_clean();
    h.click("diagnostic-ok").unwrap();
    assert_eq!(h.app().popup, None);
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

fn collecting() -> krokiet::scan::Stage {
    krokiet::scan::Stage {
        label: "Scanning size of 1523 file".to_owned(),
        indeterminate: true,
        count: 8,
        ..krokiet::scan::Stage::idle()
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
    let measured = krokiet::scan::Stage {
        current_percent: Some(37),
        indeterminate: false,
        ..collecting()
    };
    h.send(Msg::ScanProgress(Tool::DuplicateFiles, id, measured));
    h.advance(1);
    assert_eq!(h.text("progress-current-percent").as_deref(), Some("37%"));
}

#[test]
fn a_late_report_of_an_older_scan_is_dropped() {
    let mut h = harness(Krokiet::mock(), (1100, 760));
    h.click("scan").unwrap();
    let id = h.app().scanning().unwrap().id;
    h.send(Msg::ScanProgress(Tool::DuplicateFiles, id + 1, collecting()));
    assert_ne!(h.app().scanning().unwrap().stage.label, "Scanning size of 1523 file");
}

#[test]
fn double_clicking_a_path_opens_it_and_keeps_it_selected_and_right_click_opens_the_folder() {
    let mut h = harness(Krokiet::mock(), (1100, 760));
    h.send(Msg::OpenPathEntry(true, 0, false));
    assert!(h.app().included[0].selected);
    assert!(
        h.app()
            .messages
            .last()
            .is_some_and(|line| line.starts_with("Open /home/user"))
    );
    h.send(Msg::OpenPathEntry(true, 0, true));
    assert!(
        h.app()
            .messages
            .last()
            .is_some_and(|line| line.starts_with("Open /home:"))
    );
}

#[test]
fn link_buttons_only_say_what_they_open_in_the_mock() {
    let mut h = harness(Krokiet::mock(), (1100, 760));
    h.send(Msg::OpenUrl("Repository".into(), "https://example.invalid".into()));
    assert!(
        h.app()
            .messages
            .iter()
            .any(|line| line.starts_with("Repository: would open https://example.invalid"))
    );
}

#[test]
fn show_only_icons_drops_the_labels_of_the_action_buttons() {
    let mut h = harness(still(Tool::DuplicateFiles), (1100, 760));
    assert_eq!(h.text("scan-label").as_deref(), Some("Scan"));
    h.send(Msg::Switch(Switch::General(General::ShowOnlyIcons)));
    assert_eq!(h.text("scan-label"), None);
    h.click("scan").unwrap();
}

#[test]
fn clicking_a_similar_image_shows_its_picture_beside_the_list() {
    let mut h = harness(still(Tool::SimilarImages), (1100, 760));
    h.node_json("preview-picture").unwrap_err();
    h.send(Msg::Focus(2));
    h.node_json("preview-picture").unwrap();
}

#[test]
fn a_hint_names_an_action_button_that_shows_only_its_icon() {
    let mut h = harness(Krokiet::mock(), (1100, 760));
    h.send(Msg::Switch(Switch::General(General::ShowOnlyIcons)));
    h.rect("scan-tooltip").unwrap_err();
    h.hover("scan").unwrap();
    run_for(&mut h, 800);
    assert_eq!(h.text("scan-tooltip-text").as_deref(), Some("Scan"));
    h.assert_clean();
}

#[test]
fn the_help_button_and_the_add_folder_button_have_a_hint() {
    let mut h = harness(Krokiet::mock(), (1100, 760));
    h.hover("help").unwrap();
    run_for(&mut h, 800);
    assert_eq!(h.text("help-tooltip-text").as_deref(), Some("Help and documentation"));
    h.hover("included-add-folder").unwrap();
    run_for(&mut h, 800);
    assert_eq!(
        h.text("included-add-folder-tooltip-text").as_deref(),
        Some("Add folder")
    );
    h.assert_clean();
}

#[test]
fn a_row_picked_in_the_tree_list_is_outlined_in_the_rings() {
    let mut h = harness(Krokiet::mock(), (1100, 760));
    h.click("tool-disk_usage").unwrap();
    h.click("scan").unwrap();
    run_for(&mut h, 800);
    h.click("disk-rings").unwrap();
    h.rect("disk-selected-sector").unwrap_err();
    h.click("disk-row-1").unwrap();
    assert!(
        h.rect("disk-selected-sector").is_ok(),
        "the picked row shows on the rings"
    );
    h.assert_clean();
}

#[test]
fn the_preview_picture_fills_its_panel() {
    let mut h = harness(still(Tool::SimilarImages), (1100, 700));
    h.send(Msg::RowClick(1, Default::default()));
    for _ in 0..4 {
        h.advance(50);
    }
    let (panel, picture) = (h.rect("preview-panel").unwrap(), h.rect("preview-picture").unwrap());
    let (free_width, free_height) = (panel.width - picture.width, panel.height - picture.height);
    assert!(
        free_width < 2.0 || free_height < 2.0,
        "touches the panel on one axis: {panel:?} {picture:?}"
    );
    h.assert_clean();
}

#[test]
fn the_running_segment_of_an_unmeasured_stage_has_a_bar_that_slides_by_itself() {
    let mut h = harness(Krokiet::mock(), (1100, 760));
    h.click("scan").unwrap();
    let id = h.app().scanning().unwrap().id;
    h.send(Msg::ScanProgress(Tool::DuplicateFiles, id, collecting()));
    h.node_json("tool-duplicate_files-slide-0").unwrap();
    h.assert_clean();
}

#[test]
fn the_search_settings_edit_the_viewed_scope_set_and_manage_sets() {
    use krokiet::settings::Section;
    let mut h = harness(Krokiet::mock(), (1100, 900));
    h.send(Msg::Open(Popup::Settings));
    h.send(Msg::Section(Section::Search));
    h.assert_clean();
    for key in [
        "set-new",
        "set-duplicate",
        "set-rename",
        "set-included",
        "set-excluded",
        "set-minimum",
        "set-maximum",
    ] {
        assert!(h.rect(key).is_ok(), "{key} in the Search settings");
    }
    assert!(h.rect("set-delete").is_ok() && h.rect("set-default").is_ok());
    h.click("set-new").unwrap();
    assert_eq!(
        h.app().popup,
        Some(Popup::FolderSetName(krokiet::scope_ui::NameAction::New))
    );
    h.assert_clean();
    h.send(Msg::ClosePopup);
    assert_eq!(
        h.app().popup,
        Some(Popup::Settings),
        "the name popup returns to the settings"
    );
    h.send(Msg::Scope(krokiet::scope_ui::ScopeMsg::SetText(
        krokiet::scope::ScopeField::AllowedExtensions,
        "jpg".to_owned(),
    )));
    assert_eq!(h.app().settings.scope.viewed_values().allowed_extensions, "jpg");
    h.assert_clean();
    assert!(
        h.rect("set-allowed-extensions-reset").is_ok(),
        "a changed value offers its reset"
    );
}

#[test]
fn presets_are_added_duplicated_and_deleted_from_the_general_settings() {
    let mut h = harness(Krokiet::mock(), (1100, 900));
    h.send(Msg::Open(Popup::Settings));
    let regular = |h: &zelazo::test::Harness<Krokiet>| h.app().settings.presets.reserved();
    let before = regular(&h);
    h.click("preset-new").unwrap();
    assert_eq!(regular(&h), before + 1);
    h.click("preset-duplicate").unwrap();
    assert_eq!(regular(&h), before + 2);
    h.assert_clean();
    h.click("preset-delete").unwrap();
    assert_eq!(h.app().popup, Some(Popup::DeletePreset));
    h.assert_clean();
    h.click("dialog-ok").unwrap();
    assert_eq!(h.app().popup, Some(Popup::Settings));
    assert_eq!(regular(&h), before + 1);
    assert_eq!(
        h.app().settings.presets.names.last().map(String::as_str),
        Some("CLI Folders")
    );
}

#[test]
fn a_changed_setting_shows_a_dot_and_blocks_switching_the_preset() {
    use krokiet::options::Search;
    let mut h = harness(Krokiet::mock(), (1100, 900));
    h.send(Msg::Open(Popup::Settings));
    assert!(!h.app().settings.is_dirty());
    h.send(Msg::Switch(Switch::Search(Search::Recursive)));
    assert!(h.app().settings.is_dirty());
    h.assert_clean();
    h.send(Msg::Choose(krokiet::options::Combo::Preset, 1));
    assert_eq!(
        h.app().settings.chosen_index(krokiet::options::Combo::Preset),
        0,
        "the switch is refused"
    );
}

#[test]
fn a_file_type_icon_keeps_only_that_type_and_ctrl_flips_just_that_one() {
    use czkawka_core::tools::disk_usage::category::FileCategory;
    let mut h = harness(Krokiet::mock(), (1100, 760));
    h.send(Msg::Show(Screen::Tool(Tool::FileSearch)));
    let key = |category: FileCategory| format!("file-search-category-{}", category.index());
    h.click(key(FileCategory::Audio).as_str()).unwrap();
    let categories = h.app().file_search.params.categories;
    assert!(categories.contains(FileCategory::Audio) && !categories.contains(FileCategory::Video));
    h.click_with(
        key(FileCategory::Video).as_str(),
        zelazo::app::Modifiers {
            ctrl: true,
            ..Default::default()
        },
    )
    .unwrap();
    let categories = h.app().file_search.params.categories;
    assert!(categories.contains(FileCategory::Audio) && categories.contains(FileCategory::Video));
    assert!(!categories.contains(FileCategory::Image));
    h.assert_clean();
}

#[test]
fn the_header_of_a_reference_group_has_a_context_menu_that_only_copies() {
    use krokiet::popups::ContextAction;
    let mut app = still(Tool::DuplicateFiles);
    let rows = app.results.get_mut(&Tool::DuplicateFiles).unwrap();
    let original = rows[1].clone().into_header();
    rows[0] = original;
    let mut h = harness(app, (1100, 760));
    h.context_click("results-duplicate_files-row-0").unwrap();
    h.rect("context-menu").unwrap();
    let excluded = h.app().excluded.len();
    h.send(Msg::Context(0, ContextAction::Remove));
    h.send(Msg::Context(0, ContextAction::ExcludeItem));
    assert_eq!(h.app().excluded.len(), excluded, "a reference is never excluded");
    h.context_click("results-duplicate_files-row-1").unwrap();
}

#[test]
fn a_column_drag_holds_the_width_of_the_list_until_the_button_goes_up() {
    let mut h = harness(still(Tool::DuplicateFiles), (1100, 760));
    h.send(Msg::Switch(Switch::General(General::FillColumnWidths)));
    let tool = Tool::DuplicateFiles;
    assert_eq!(h.app().columns.dragged_width(tool), 0.0);
    h.send(resize_in(2, -40.0, false, false));
    assert!(h.app().columns.dragged_width(tool) > 0.0);
    h.send(Msg::ResizeColumn(ResizeStep {
        index: 2,
        dx: 0.0,
        ctrl: false,
        started: false,
        scale: 1.0,
        fill: false,
        ended: true,
    }));
    assert_eq!(h.app().columns.dragged_width(tool), 0.0);
}

#[test]
fn broken_files_offers_repair_and_its_dialog_chooses_the_paths() {
    let mut h = harness(still(Tool::BrokenFiles), (1100, 760));
    h.rect("repair").unwrap();
    h.rect("find-references").unwrap();
    h.send(Msg::Open(krokiet::Popup::Repair));
    h.rect("repair-output-choose").unwrap();
    h.rect("repair-reference-choose").unwrap();
}

#[test]
fn a_plate_covers_the_window_while_a_chooser_is_open_and_no_second_one_starts() {
    let mut app = Krokiet::real();
    app.chooser_open = true;
    let mut h = harness(app, (1100, 760));
    h.rect("chooser-plate").unwrap();
    h.send(Msg::ChooseReferenceFolders);
    assert!(h.app().chooser_open, "a second chooser did not start");
    h.send(Msg::ChooserAnswered(Box::new(Msg::Idle)));
    assert!(!h.app().chooser_open);
    assert!(h.rect("chooser-plate").is_err(), "the plate is gone after the answer");
}
