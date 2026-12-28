//! The application over the mock, in the harness (no window).

use cedinia::{
    Cedinia, Msg, PathList, Phase, Screen,
    data::Tool,
    harness, keys,
    selection::{DeselectMode, SelectMode},
};
use zelazo::app::App;

const PHONE: (u32, u32) = (400, 800);

fn group_compare(tool: Tool) -> String {
    format!("{}-compare", keys::result_row(tool, 0))
}

fn scanned(tool: Tool) -> Cedinia {
    let mut app = Cedinia::mock();
    app.finish_mock_scan(tool);
    app.screen = Screen::Tool(tool);
    app
}

#[test]
fn a_tool_card_opens_its_screen() {
    let mut ui = harness(Cedinia::mock(), PHONE);
    ui.click(keys::tool_card(Tool::EmptyFiles).as_str()).unwrap();
    assert_eq!(ui.app().screen, Screen::Tool(Tool::EmptyFiles));
}

#[test]
fn select_copies_keeps_the_first_file_of_every_group() {
    let mut app = scanned(Tool::DuplicateFiles);
    drop(app.update(Msg::Select(Tool::DuplicateFiles, SelectMode::ExceptOne)));
    let state = app.scan_state(Tool::DuplicateFiles).unwrap();
    let originals = state.rows.iter().filter(|row| row.reference).count();
    assert!(originals > 0);
    let groups = state.rows.iter().filter(|row| row.header).count();
    let plain = state.rows.iter().filter(|row| !row.header && !row.reference).count();
    assert_eq!(state.checked.len(), plain - groups);
    assert!(
        state
            .rows
            .iter()
            .filter(|row| row.reference)
            .all(|row| !state.checked.contains(&row.path))
    );
    let first_plain = state.rows.iter().find(|row| !row.header && !row.reference).unwrap();
    assert!(
        state.rows.iter().position(|row| row.reference).unwrap()
            < state.rows.iter().position(|row| row == first_plain).unwrap()
    );
}

#[test]
fn a_referenced_folder_is_toggled_from_the_directories_and_forgotten_with_its_path() {
    let mut app = Cedinia::mock();
    drop(app.update(Msg::AddPath(PathList::Included)));
    drop(app.update(Msg::PathInput("/mock/a".to_owned())));
    drop(app.update(Msg::AddPath(PathList::Included)));
    let index = app
        .paths(PathList::Included)
        .iter()
        .position(|path| path == "/mock/a")
        .unwrap();
    drop(app.update(Msg::ToggleReferenced(index)));
    assert!(app.is_referenced("/mock/a"));
    drop(app.update(Msg::RemovePath(PathList::Included, index)));
    assert!(!app.is_referenced("/mock/a"));
}

#[test]
fn deleting_the_checked_files_in_the_mock_removes_their_rows_only_from_the_list() {
    let mut ui = harness(scanned(Tool::EmptyFiles), PHONE);
    ui.click(keys::select(Tool::EmptyFiles).as_str()).unwrap();
    ui.click(keys::select_mode(Tool::EmptyFiles, SelectMode::All).as_str())
        .unwrap();
    ui.click(keys::delete(Tool::EmptyFiles).as_str()).unwrap();
    assert!(ui.app().confirming.is_some());
    ui.click(keys::DELETE_CONFIRM).unwrap();
    ui.settle();
    let state = ui.app().scan_state(Tool::EmptyFiles).unwrap();
    assert_eq!(state.files(), 0);
    assert_eq!(state.phase, Phase::Done);
}

fn app_request(app: &Cedinia) -> cedinia::backend::ScanRequest {
    cedinia::backend::ScanRequest {
        accurate_categories: false,
        tool: Tool::EmptyFiles,
        included: app.prefs.included.iter().map(Into::into).collect(),
        excluded: Vec::new(),
        referenced: Vec::new(),
        use_cache: false,
        recursive: true,
        min_size: 0,
        max_size: u64::MAX,
        choices: cedinia::Choices::default(),
        ignore_same_size: false,
        ignore_same_resolution: false,
        excluded_items: Vec::new(),
        allowed_extensions: Vec::new(),
        excluded_extensions: Vec::new(),
        broken_types: app.prefs.broken.checked(),
        temporary_extensions: Vec::new(),
        name_issues: czkawka_core::tools::bad_names::NameIssues::all(),
        music_fields: czkawka_core::tools::same_music::MusicSimilarity::TRACK_TITLE,
        music_approximate: false,
    }
}

#[test]
fn the_size_limits_and_the_theme_are_settings_of_the_scan() {
    let mut app = Cedinia::mock();
    drop(app.update(Msg::MinSize(3)));
    drop(app.update(Msg::MaxSize(1)));
    assert_eq!((app.prefs.min_size, app.prefs.max_size), (3, 1));
    drop(app.update(Msg::MinSize(99)));
    assert_eq!(app.prefs.min_size, cedinia::MIN_SIZES.len() - 1);
    drop(app.update(Msg::Flip(cedinia::Setting::DarkTheme)));
    assert!(!app.prefs.dark);
}

#[test]
fn the_settings_tabs_switch_the_panel() {
    let mut app = Cedinia::mock();
    app.screen = Screen::Settings;
    let mut ui = harness(app, PHONE);
    ui.click("settings-tabs-tab-1").unwrap();
    assert_eq!(ui.app().settings_tab, cedinia::SettingsTab::Tools);
}

#[test]
fn directories_and_settings_survive_a_restart() {
    let folder = std::env::temp_dir().join(format!("cedinia_store_{}", std::process::id()));
    let file = folder.join("nested").join("settings.json");
    let mut app = Cedinia::mock().with_store(Some(file.clone()));
    drop(app.update(Msg::PathInput("/data/photos".to_owned())));
    drop(app.update(Msg::AddPath(cedinia::PathList::Excluded)));
    drop(app.update(Msg::Flip(cedinia::Setting::Recursive)));
    drop(app.update(Msg::MinSize(2)));
    let again = Cedinia::mock().with_store(Some(file));
    assert_eq!(again.prefs.excluded, ["/data/photos"]);
    assert!(!again.prefs.recursive);
    assert_eq!(again.prefs.min_size, 2);
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn a_broken_settings_file_gives_the_defaults() {
    let file = std::env::temp_dir().join(format!("cedinia_broken_{}.json", std::process::id()));
    std::fs::write(&file, "{ nope").unwrap();
    let app = Cedinia::mock().with_store(Some(file.clone()));
    assert!(app.prefs.recursive && app.prefs.excluded.is_empty());
    std::fs::remove_file(file).unwrap();
}

#[test]
fn a_volume_is_included_or_excluded_by_one_tap() {
    use cedinia::PathList;
    let mut ui = harness(Cedinia::mock(), PHONE);
    ui.click(keys::NAV_DIRECTORIES).unwrap();
    ui.click(keys::DIRS_VOLUMES_BUTTON).unwrap();
    let volume = ui.app().volumes[1].path.clone();
    ui.click(keys::volume_toggle(PathList::Included, 1).as_str()).unwrap();
    assert!(ui.app().contains_path(PathList::Included, &volume));
    ui.click(keys::volume_toggle(PathList::Excluded, 1).as_str())
        .unwrap_err();
    ui.click(keys::volume_toggle(PathList::Included, 1).as_str()).unwrap();
    assert!(!ui.app().contains_path(PathList::Included, &volume));
    ui.click(keys::volume_toggle(PathList::Excluded, 1).as_str()).unwrap();
    assert!(ui.app().contains_path(PathList::Excluded, &volume));
    ui.click(keys::path_remove(PathList::Excluded, 0).as_str()).unwrap();
    assert!(ui.app().prefs.excluded.is_empty());
}

#[test]
fn a_typed_filter_is_saved_only_when_committed() {
    use cedinia::FilterField;
    let file = std::env::temp_dir().join(format!("cedinia_commit_{}.json", std::process::id()));
    let mut app = Cedinia::mock().with_store(Some(file.clone()));
    drop(app.update(Msg::Filter(FilterField::AllowedExtensions, "jpg".to_owned())));
    assert!(
        !file.exists()
            || Cedinia::mock()
                .with_store(Some(file.clone()))
                .prefs
                .allowed_extensions
                .is_empty()
    );
    drop(app.update(Msg::FilterCommit(FilterField::AllowedExtensions, "jpg".to_owned())));
    assert_eq!(
        Cedinia::mock().with_store(Some(file.clone())).prefs.allowed_extensions,
        "jpg"
    );
    drop(std::fs::remove_file(file));
}

#[test]
fn temporary_extensions_start_with_the_default_list() {
    assert!(Cedinia::mock().prefs.temporary_extensions.starts_with("#,thumbs.db,"));
}

#[test]
fn the_filters_and_the_notification_switches_are_saved() {
    use cedinia::{FilterField, Setting};
    let file = std::env::temp_dir().join(format!("cedinia_filters_{}.json", std::process::id()));
    let mut app = Cedinia::mock().with_store(Some(file.clone()));
    drop(app.update(Msg::FilterCommit(FilterField::AllowedExtensions, "jpg, png".to_owned())));
    drop(app.update(Msg::Flip(Setting::IgnoreHidden)));
    drop(app.update(Msg::Flip(Setting::Notify)));
    drop(app.update(Msg::Flip(Setting::AccurateCategories)));
    drop(app.update(Msg::Flip(Setting::IgnoreExcludedItems)));
    drop(app.update(Msg::Flip(Setting::GalleryCover)));
    let again = Cedinia::mock().with_store(Some(file.clone()));
    assert_eq!(again.prefs.allowed_extensions, "jpg, png");
    assert!(!again.prefs.ignore_hidden && again.prefs.notify && again.prefs.accurate_categories);
    assert!(again.prefs.ignore_excluded_items);
    assert!(again.prefs.gallery_cover);
    std::fs::remove_file(file).unwrap();
}

#[test]
fn a_mock_scan_never_notifies() {
    let mut app = Cedinia::mock();
    drop(app.update(Msg::Focus(false)));
    let task = app.update(Msg::StartScan(Tool::EmptyFiles));
    assert_eq!(task.len(), 1);
}

#[test]
fn the_check_method_choice_reaches_the_duplicate_scan() {
    use cedinia::Choice;
    let folder = std::env::temp_dir().join(format!("cedinia_dups_{}", std::process::id()));
    for (sub, content) in [("a", "one"), ("b", "different")] {
        std::fs::create_dir_all(folder.join(sub)).unwrap();
        std::fs::write(folder.join(sub).join("same_name.txt"), content).unwrap();
    }
    let mut request = app_request(&Cedinia::mock());
    request.tool = Tool::DuplicateFiles;
    request.included = vec![folder.clone()];
    let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let by_hash = cedinia::backend::scan(&request, &stop, &|_| {});
    request.choices.set(Choice::DuplicateMethod, 1);
    let by_name = cedinia::backend::scan(&request, &stop, &|_| {});
    std::fs::remove_dir_all(folder).unwrap();
    assert!(by_hash.rows.is_empty(), "{}", by_hash.summary);
    assert_eq!(by_name.rows.len(), 3, "{}", by_name.summary);
}

#[test]
fn bad_names_finds_the_file_and_proposes_the_new_name() {
    let folder = std::env::temp_dir().join(format!("cedinia_bad_names_{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("photo.JPG"), b"x").unwrap();
    let mut request = app_request(&Cedinia::mock());
    request.tool = Tool::BadNames;
    request.included = vec![folder.clone()];
    let output = cedinia::backend::scan(
        &request,
        &std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)),
        &|_| {},
    );
    assert_eq!(output.rows.len(), 1);
    assert!(output.rows[0].extra.contains("photo.jpg"), "{}", output.rows[0].extra);
    let fixed = cedinia::removal::fix(
        cedinia::data::Fix::Name,
        &output.rows,
        &std::sync::atomic::AtomicBool::new(false),
        &|_, _| {},
    );
    let renamed = folder.join("photo.jpg").exists();
    std::fs::remove_dir_all(&folder).unwrap();
    assert!(fixed.errors.is_empty(), "{:?}", fixed.errors);
    assert!(renamed);
}

#[test]
fn media_scans_of_an_empty_folder_find_nothing() {
    let folder = std::env::temp_dir().join(format!("cedinia_media_{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let mut request = app_request(&Cedinia::mock());
    request.included = vec![folder.clone()];
    for tool in [Tool::SimilarVideos, Tool::ExifRemover, Tool::SameMusic] {
        request.tool = tool;
        let output = cedinia::backend::scan(&request, &stop, &|_| {});
        assert!(output.rows.is_empty(), "{tool:?}");
        assert_eq!(output.summary, cedinia::i18n::tr(cedinia::i18n::ids::NO_RESULTS));
    }
    std::fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn fixing_the_checked_bad_names_in_the_mock_takes_their_rows_off_the_list() {
    let tool = Tool::BadNames;
    let mut ui = harness(scanned(tool), PHONE);
    ui.click(keys::select(tool).as_str()).unwrap();
    ui.click(keys::select_mode(tool, SelectMode::All).as_str()).unwrap();
    ui.click(keys::fix(tool).as_str()).unwrap();
    assert!(ui.app().confirming_fix.is_some());
    ui.click(keys::FIX_CONFIRM).unwrap();
    ui.settle();
    let state = ui.app().scan_state(tool).unwrap();
    assert_eq!(state.files(), 0);
    assert!(state.summary.starts_with("Renamed"), "{}", state.summary);
}

fn checked_names(tool: Tool, mode: SelectMode) -> Vec<String> {
    let mut app = scanned(tool);
    drop(app.update(Msg::Select(tool, mode)));
    let state = app.scan_state(tool).expect("the tool has a state");
    state
        .rows
        .iter()
        .filter(|row| state.checked.contains(&row.path))
        .map(|row| row.path.clone())
        .collect()
}

#[test]
fn selecting_by_size_and_resolution_picks_one_file_per_group() {
    let groups = Tool::SimilarImages.grouped() as usize * 40;
    for mode in [
        SelectMode::Largest,
        SelectMode::Smallest,
        SelectMode::ExceptLargest,
        SelectMode::ExceptSmallest,
        SelectMode::HighestResolution,
        SelectMode::ExceptLowestResolution,
    ] {
        assert_eq!(checked_names(Tool::SimilarImages, mode).len(), groups, "{mode:?}");
    }
    let largest = checked_names(Tool::SimilarImages, SelectMode::Largest);
    assert!(largest.iter().all(|path| path.contains("/mock/Camera/0/")));
}

#[test]
fn inverting_the_selection_checks_what_was_not() {
    let tool = Tool::EmptyFiles;
    let mut app = scanned(tool);
    drop(app.update(Msg::ToggleRow(tool, 0)));
    drop(app.update(Msg::Select(tool, SelectMode::Invert)));
    let state = app.scan_state(tool).unwrap();
    assert_eq!(state.checked.len(), state.files() - 1);
    assert!(!state.checked.contains(&state.rows[0].path));
}

#[test]
fn holding_a_row_opens_its_sheet_and_close_hides_it() {
    let mut ui = harness(scanned(Tool::EmptyFiles), PHONE);
    ui.press_down(keys::result_open(Tool::EmptyFiles, 0).as_str()).unwrap();
    ui.advance(600);
    ui.release(keys::result_open(Tool::EmptyFiles, 0).as_str()).unwrap();
    assert!(ui.app().scan_state(Tool::EmptyFiles).unwrap().checked.is_empty());
    assert_eq!(ui.app().menu, Some((Tool::EmptyFiles, 0)));
    ui.click(keys::MENU_CLOSE).unwrap();
    assert_eq!(ui.app().menu, None);
}

#[test]
fn tapping_a_row_toggles_it_without_opening_the_sheet() {
    let mut ui = harness(scanned(Tool::EmptyFiles), PHONE);
    ui.click(keys::result_open(Tool::EmptyFiles, 0).as_str()).unwrap();
    assert_eq!(ui.app().scan_state(Tool::EmptyFiles).unwrap().checked.len(), 1);
    assert_eq!(ui.app().menu, None);
}

#[test]
fn failed_removals_open_a_dialog_that_ok_dismisses() {
    let tool = Tool::EmptyFiles;
    let mut ui = harness(scanned(tool), PHONE);
    let removed = cedinia::removal::Removed {
        done: Vec::new(),
        errors: vec!["a\n  denied".to_owned()],
    };
    ui.send(Msg::Removed(tool, removed));
    assert_eq!(ui.app().failures.len(), 1);
    ui.click(keys::FAILURES_OK).unwrap();
    assert!(ui.app().failures.is_empty());
}

#[test]
fn renaming_a_row_changes_its_name_and_keeps_it_checked() {
    let tool = Tool::EmptyFiles;
    let mut app = scanned(tool);
    drop(app.update(Msg::ToggleRow(tool, 0)));
    drop(app.update(Msg::OpenMenu(tool, 0)));
    drop(app.update(Msg::RenameInput("renamed.txt".to_owned())));
    drop(app.update(Msg::RenameFile(tool, 0)));
    let state = app.scan_state(tool).unwrap();
    assert!(state.rows[0].path.ends_with("renamed.txt"));
    assert!(state.checked.contains(&state.rows[0].path));
    assert_eq!(app.menu, None);
}

#[test]
fn renaming_to_a_name_with_a_slash_is_refused() {
    let tool = Tool::EmptyFiles;
    let mut app = scanned(tool);
    drop(app.update(Msg::OpenMenu(tool, 0)));
    drop(app.update(Msg::RenameInput("a/b".to_owned())));
    drop(app.update(Msg::RenameFile(tool, 0)));
    assert!(app.notice.is_some());
    assert_eq!(app.menu, Some((tool, 0)));
}

#[test]
fn disk_usage_rows_open_directories_and_the_breadcrumb_goes_back() {
    let tool = Tool::DiskUsage;
    let mut ui = harness(scanned(tool), PHONE);
    let titles = |ui: &zelazo::test::Harness<Cedinia>| -> Vec<String> {
        ui.app()
            .scan_state(tool)
            .unwrap()
            .rows
            .iter()
            .map(|row| row.title.clone())
            .collect()
    };
    ui.click(keys::result_open(tool, 0).as_str()).unwrap();
    assert_eq!(titles(&ui), ["Movies", "Download", "DCIM"]);
    ui.click(keys::result_open(tool, 0).as_str()).unwrap();
    assert_eq!(titles(&ui), ["holiday.mp4", "clip.mp4"]);
    assert_eq!(ui.app().screen, Screen::Tool(tool));
    ui.click(keys::breadcrumb(0).as_str()).unwrap();
    assert_eq!(titles(&ui), ["/mock/storage"]);
}

#[test]
fn a_disk_usage_row_opens_from_its_size_and_icon_too() {
    let tool = Tool::DiskUsage;
    let mut ui = harness(scanned(tool), PHONE);
    let row = keys::result_row(tool, 0);
    ui.click(format!("{row}-size").as_str()).unwrap();
    assert_eq!(ui.app().scan_state(tool).unwrap().rows[0].title, "Movies");
    ui.click(keys::breadcrumb(0).as_str()).unwrap();
    assert_eq!(ui.app().scan_state(tool).unwrap().rows[0].title, "/mock/storage");
    ui.click(format!("{row}-kind").as_str()).unwrap();
    assert_eq!(ui.app().scan_state(tool).unwrap().rows[0].title, "Movies");
}

#[test]
fn deleting_a_disk_usage_entry_asks_by_name_and_updates_the_summary() {
    let tool = Tool::DiskUsage;
    let mut ui = harness(scanned(tool), PHONE);
    ui.click(keys::result_open(tool, 0).as_str()).unwrap();
    ui.click(keys::result_menu(tool, 1).as_str()).unwrap();
    ui.click(keys::MENU_DELETE).unwrap();
    assert!(ui.app().menu.is_none());
    let (_, name) = ui.app().confirming_disk.clone().expect("the question");
    ui.click(keys::DISK_DELETE_CANCEL).unwrap();
    assert!(ui.app().confirming_disk.is_none());
    ui.click(keys::result_menu(tool, 1).as_str()).unwrap();
    ui.click(keys::MENU_DELETE).unwrap();
    let before = ui.app().scan_state(tool).unwrap().disk.as_ref().unwrap().total();
    let path = ui.app().confirming_disk.clone().unwrap().0;
    ui.click(keys::DISK_DELETE_CONFIRM).unwrap();
    assert!(ui.app().batch.is_some());
    ui.send(Msg::DiskRemoved(
        name.clone(),
        cedinia::removal::Removed {
            done: vec![path],
            errors: Vec::new(),
        },
    ));
    let state = ui.app().scan_state(tool).unwrap();
    assert!(state.disk.as_ref().unwrap().total() < before);
    assert!(state.rows.iter().all(|row| row.title != name));
    assert!(state.summary.contains(&name), "{}", state.summary);
}

#[test]
fn a_real_disk_usage_scan_builds_the_tree_of_a_folder() {
    let folder = std::env::temp_dir().join(format!("cedinia_disk_{}", std::process::id()));
    std::fs::create_dir_all(folder.join("sub")).unwrap();
    std::fs::write(folder.join("sub/a.bin"), vec![0u8; 3000]).unwrap();
    std::fs::write(folder.join("b.txt"), vec![0u8; 1000]).unwrap();
    let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let mut request = app_request(&Cedinia::mock());
    request.included = vec![folder.clone()];
    request.tool = Tool::DiskUsage;
    let output = cedinia::backend::scan(&request, &stop, &|_| {});
    std::fs::remove_dir_all(&folder).unwrap();
    let mut disk = output.disk.expect("the tree");
    assert_eq!(disk.total(), 4000);
    assert_eq!(disk.rows().len(), 1);
    assert!(disk.summary.contains("2 files"), "{}", disk.summary);
}

fn update_and_run(app: &mut Cedinia, msg: Msg) {
    let (jobs, _) = app.update(msg).into_parts();
    for job in jobs {
        drop(app.update(job()));
    }
}

#[test]
fn a_newer_search_supersedes_the_older_one() {
    let tool = Tool::FileSearch;
    let mut app = scanned(tool);
    let all = app.scan_state(tool).unwrap().rows.len();
    let (old, _) = app.update(Msg::SearchText("pd".to_owned())).into_parts();
    update_and_run(&mut app, Msg::SearchText("pdf".to_owned()));
    for job in old {
        drop(app.update(job()));
    }
    let state = app.scan_state(tool).unwrap();
    assert!(!state.rows.is_empty() && state.rows.len() < all);
    assert!(state.rows.iter().all(|row| row.title.ends_with(".pdf")));
}

#[test]
fn typing_in_the_file_search_filters_the_rows() {
    let tool = Tool::FileSearch;
    let mut app = scanned(tool);
    let all = app.scan_state(tool).unwrap().rows.len();
    update_and_run(&mut app, Msg::SearchText("pdf".to_owned()));
    let state = app.scan_state(tool).unwrap();
    assert!(!state.rows.is_empty() && state.rows.len() < all);
    assert!(state.rows.iter().all(|row| row.title.ends_with(".pdf")));
    update_and_run(&mut app, Msg::SearchSort(cedinia::SearchSort::Name));
    let titles: Vec<_> = app
        .scan_state(tool)
        .unwrap()
        .rows
        .iter()
        .map(|row| row.title.clone())
        .collect();
    assert!(
        titles
            .windows(2)
            .all(|pair| pair[0].to_lowercase() <= pair[1].to_lowercase())
    );
}

#[test]
fn deleting_a_file_search_row_in_the_mock_removes_it_from_the_table() {
    let tool = Tool::FileSearch;
    let mut app = scanned(tool);
    let path = app.scan_state(tool).unwrap().rows[0].path.clone();
    drop(app.update(Msg::Removed(
        tool,
        cedinia::removal::Removed {
            done: vec![path.clone()],
            errors: Vec::new(),
        },
    )));
    assert!(app.scan_state(tool).unwrap().rows.iter().all(|row| row.path != path));
}

#[test]
fn a_referenced_folder_holds_the_original_that_is_never_listed_for_deletion() {
    let folder = std::env::temp_dir().join(format!("cedinia_reference_{}", std::process::id()));
    for sub in ["keep", "other"] {
        std::fs::create_dir_all(folder.join(sub)).unwrap();
        std::fs::write(folder.join(sub).join("same.txt"), "identical content").unwrap();
    }
    let mut request = app_request(&Cedinia::mock());
    request.tool = Tool::DuplicateFiles;
    request.included = vec![folder.join("keep"), folder.join("other")];
    request.referenced = vec![folder.join("keep")];
    let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let output = cedinia::backend::scan(&request, &stop, &|_| {});
    std::fs::remove_dir_all(folder).unwrap();
    assert_eq!(output.rows.len(), 3, "{}", output.summary);
    assert!(output.rows[1].reference && output.rows[1].path.contains("keep"));
    assert!(output.rows[2].selectable() && output.rows[2].path.contains("other"));
}

#[test]
fn blocked_notifications_show_a_banner_with_a_button() {
    let mut app = Cedinia::mock();
    app.screen = Screen::Settings;
    let mut ui = harness(app, PHONE);
    assert!(
        ui.click(keys::NOTIFICATIONS_ENABLE).is_err(),
        "no banner while nothing is blocked"
    );
    let mut app = Cedinia::mock();
    app.screen = Screen::Settings;
    app.notifications_enabled = Some(false);
    let mut ui = harness(app, PHONE);
    ui.click(keys::NOTIFICATIONS_ENABLE).unwrap();
}

#[test]
fn the_checked_kinds_of_broken_files_follow_the_toggles() {
    use cedinia::{BrokenType, Setting};
    let mut app = Cedinia::mock();
    drop(app.update(Msg::Flip(Setting::Broken(BrokenType::Font))));
    assert!(!app.setting(Setting::Broken(BrokenType::Font)));
    let checked = app.prefs.broken.checked();
    assert!(!checked.contains(czkawka_core::tools::broken_files::CheckedTypes::FONT));
    assert!(checked.contains(czkawka_core::tools::broken_files::CheckedTypes::PDF));
}

#[test]
fn the_gallery_shows_a_row_of_tiles_per_group() {
    let mut app = scanned(Tool::SimilarImages);
    app.gallery = true;
    let mut ui = harness(app, PHONE);
    ui.click(keys::gallery_tile(Tool::SimilarImages, 1).as_str()).unwrap();
    assert_eq!(ui.app().scan_state(Tool::SimilarImages).unwrap().checked.len(), 1);
}

#[test]
fn the_gallery_delete_counts_images_and_warns_about_fully_checked_groups() {
    use cedinia::compare::gallery_deletion;
    let tool = Tool::SimilarImages;
    let mut app = scanned(tool);
    app.gallery = true;
    drop(app.update(Msg::Select(tool, SelectMode::ExceptOne)));
    let state = app.scan_state(tool).unwrap();
    let partial = gallery_deletion(state);
    assert!(partial.images > 0 && partial.groups > 0);
    assert_eq!(partial.unsafe_groups, 0);
    drop(app.update(Msg::Select(tool, SelectMode::All)));
    let all = gallery_deletion(app.scan_state(tool).unwrap());
    assert_eq!(all.groups, partial.groups);
    assert_eq!(all.unsafe_groups, all.groups);
    drop(app.update(Msg::AskDelete(tool)));
    let ui = harness(app, PHONE);
    assert!(ui.text(keys::DELETE_WARNING).is_some());
}

#[test]
fn the_compare_view_picks_files_of_a_group_and_swaps_its_sides() {
    use cedinia::compare::Side;
    let tool = Tool::SimilarImages;
    let mut ui = harness(scanned(tool), PHONE);
    ui.click(group_compare(tool).as_str()).unwrap();
    let first = ui.app().compare.unwrap();
    assert_eq!((first.left, first.right), (0, 1));
    ui.click(keys::COMPARE_SWAP).unwrap();
    let swapped = ui.app().compare.unwrap();
    assert_eq!((swapped.left, swapped.right), (1, 0));
    let _ = ui.click(keys::compare_set(Side::Right, 1).as_str());
    assert_eq!(ui.app().compare.unwrap().right, 0);
    ui.click(keys::COMPARE_NEXT_GROUP).unwrap();
    assert_eq!(ui.app().compare.unwrap().group, first.group + 1);
    ui.click(keys::COMPARE_CLOSE).unwrap();
    assert!(ui.app().compare.is_none());
}

#[test]
fn the_compare_view_checks_the_file_of_a_side() {
    let tool = Tool::SimilarImages;
    let mut ui = harness(scanned(tool), PHONE);
    ui.click(group_compare(tool).as_str()).unwrap();
    let before = ui.app().scan_state(tool).unwrap().checked.len();
    ui.click("compare-check-left").unwrap();
    assert_ne!(ui.app().scan_state(tool).unwrap().checked.len(), before);
}

#[test]
fn the_compare_view_switches_between_its_modes() {
    use cedinia::compare::Mode;
    let tool = Tool::SimilarImages;
    let mut ui = harness(scanned(tool), PHONE);
    ui.click(group_compare(tool).as_str()).unwrap();
    assert_eq!(ui.app().compare.unwrap().mode, Mode::Side);
    for mode in [Mode::Split, Mode::Overlay, Mode::Diff, Mode::Side] {
        ui.click(keys::compare_mode(mode).as_str()).unwrap();
        assert_eq!(ui.app().compare.unwrap().mode, mode);
        assert_eq!(ui.text("compare-mismatch").is_some(), mode == Mode::Diff);
    }
}

#[test]
fn the_file_access_test_runs_and_can_be_stopped() {
    use cedinia::{SettingsTab, access::AccessTest};
    let mut app = Cedinia::mock();
    app.settings_tab = SettingsTab::Info;
    app.screen = cedinia::Screen::Settings;
    let mut ui = harness(app, PHONE);
    ui.click(keys::ACCESS_RUN).unwrap();
    ui.settle();
    assert!(matches!(ui.app().access_test, AccessTest::Done(_)));
    assert!(ui.text("access-dialog-files-value").is_some());
    ui.click(keys::ACCESS_OK).unwrap();
    assert_eq!(ui.app().access_test, AccessTest::Idle);
    ui.click(keys::ACCESS_RUN).unwrap();
    ui.click(keys::ACCESS_STOP).unwrap();
    ui.settle();
    assert!(matches!(ui.app().access_test, AccessTest::Done(_)));
}

#[test]
fn clearing_a_cache_asks_first() {
    use cedinia::Clear;
    let mut app = Cedinia::mock();
    app.settings_tab = cedinia::SettingsTab::Info;
    app.screen = cedinia::Screen::Settings;
    let mut ui = harness(app, PHONE);
    ui.click(keys::CACHE_CLEAR).unwrap();
    assert_eq!(ui.app().confirm_clear, Some(Clear::Cache));
    ui.click(keys::CLEAR_CANCEL).unwrap();
    assert_eq!(ui.app().confirm_clear, None);
    ui.click(keys::THUMBNAILS_CLEAR).unwrap();
    ui.click(keys::CLEAR_CONFIRM).unwrap();
    assert_eq!(ui.app().confirm_clear, None);
}

#[test]
fn the_licenses_popup_opens_from_the_info_tab_and_closes() {
    let mut app = Cedinia::mock();
    app.settings_tab = cedinia::SettingsTab::Info;
    app.screen = cedinia::Screen::Settings;
    let mut ui = harness(app, PHONE);
    ui.click(keys::LICENSES_OPEN).unwrap();
    assert!(ui.app().licenses);
    assert!(ui.text("licenses-text-0").is_some());
    ui.click(keys::LICENSES_CLOSE).unwrap();
    assert!(!ui.app().licenses);
}

#[test]
fn a_tap_in_file_search_selects_and_a_double_tap_opens_the_menu() {
    let mut ui = harness(scanned(Tool::FileSearch), PHONE);
    let row = keys::result_open(Tool::FileSearch, 0);
    ui.click(row.as_str()).unwrap();
    assert_eq!(ui.app().scan_state(Tool::FileSearch).unwrap().checked.len(), 1);
    assert_eq!(ui.app().menu, None);
    ui.double_click(row.as_str()).unwrap();
    assert_eq!(ui.app().menu, Some((Tool::FileSearch, 0)));
}

#[test]
fn a_notice_is_shown_on_the_info_tab() {
    let mut app = Cedinia::mock();
    app.settings_tab = cedinia::SettingsTab::Info;
    app.screen = cedinia::Screen::Settings;
    app.notice = Some("Cannot open the link".to_owned());
    let ui = harness(app, PHONE);
    assert!(ui.text("info-notice-text").is_some());
}

#[test]
fn the_compare_info_panel_toggles() {
    let tool = Tool::SimilarImages;
    let mut ui = harness(scanned(tool), PHONE);
    ui.click(group_compare(tool).as_str()).unwrap();
    assert!(!ui.app().compare.unwrap().info);
    ui.click(keys::COMPARE_INFO).unwrap();
    assert!(ui.app().compare.unwrap().info);
    assert!(ui.text("compare-info-left-name").is_some());
}

#[test]
fn the_log_export_result_is_shown_in_a_dialog_that_ok_dismisses() {
    let mut app = Cedinia::mock();
    app.settings_tab = cedinia::SettingsTab::Info;
    app.screen = cedinia::Screen::Settings;
    app.log_export = Some(Ok("/tmp/exported".to_owned()));
    let mut ui = harness(app, PHONE);
    assert!(ui.text(keys::LOGS_DIALOG_PATH).unwrap().contains("/tmp/exported"));
    ui.click(keys::LOGS_OK).unwrap();
    assert!(ui.app().log_export.is_none());
}

#[test]
fn deselecting_except_one_leaves_a_single_checked_file_per_group() {
    let tool = Tool::DuplicateFiles;
    let mut ui = harness(scanned(tool), PHONE);
    ui.click(keys::select(tool).as_str()).unwrap();
    ui.click(keys::select_mode(tool, SelectMode::All).as_str()).unwrap();
    let all = ui.app().scan_state(tool).unwrap().checked.len();
    ui.click(keys::clear(tool).as_str()).unwrap();
    ui.click(keys::deselect_mode(tool, DeselectMode::ExceptOne).as_str())
        .unwrap();
    let state = ui.app().scan_state(tool).unwrap();
    let groups = state.rows.iter().filter(|row| row.header).count();
    assert!(all > groups);
    assert_eq!(state.checked.len(), groups);
    ui.click(keys::clear(tool).as_str()).unwrap();
    ui.click(keys::deselect_mode(tool, DeselectMode::All).as_str()).unwrap();
    assert!(ui.app().scan_state(tool).unwrap().checked.is_empty());
}

#[test]
fn a_filter_a_choice_and_the_window_size_are_saved_on_their_own() {
    use cedinia::{Choice, FilterField};
    use zelazo::app::{App, WindowState};
    let file = std::env::temp_dir().join(format!("cedinia_window_{}.json", std::process::id()));
    let mut app = Cedinia::mock().with_store(Some(file.clone()));
    let window = WindowState {
        width: 640.0,
        height: 900.4,
        ..WindowState::default()
    };
    drop(app.update(Msg::Window(window)));
    assert_eq!(app.prefs.window, Some((640, 900)));
    drop(app.update(Msg::Filter(FilterField::ExcludedItems, "*/tmp/*".to_owned())));
    drop(app.update(Msg::Pick(Choice::HashAlg, 1)));
    let again = Cedinia::mock().with_store(Some(file.clone()));
    assert_eq!(again.prefs.window, Some((640, 900)));
    assert_eq!(again.prefs.excluded_items, "*/tmp/*");
    assert_eq!(again.prefs.choices.get(Choice::HashAlg), 1);
    std::fs::remove_file(file).unwrap();
    let mut unsaved = Cedinia::mock();
    drop(unsaved.update(Msg::Window(WindowState {
        width: 400.0,
        height: 800.0,
        ..WindowState::default()
    })));
    assert_eq!(unsaved.prefs.window, None);
}

#[test]
fn an_empty_tool_asks_for_file_access_when_it_is_missing() {
    let mut app = Cedinia::mock();
    app.screen = Screen::Tool(Tool::EmptyFiles);
    app.files_access = Some(false);
    let mut ui = harness(app, PHONE);
    ui.click(keys::NO_ACCESS_GRANT).unwrap();
}

#[test]
fn the_directories_check_popup_analyzes_and_closes() {
    let mut app = Cedinia::mock();
    app.screen = cedinia::Screen::Directories;
    let mut ui = harness(app, PHONE);
    ui.click(keys::DIR_CHECK_OPEN).unwrap();
    assert!(ui.app().dir_check.is_some());
    ui.click(keys::DIR_CHECK_RUN).unwrap();
    ui.settle();
    assert!(matches!(ui.app().dir_check, Some(cedinia::dircheck::DirCheck::Done(_))));
    ui.click(keys::DIR_CHECK_CLOSE).unwrap();
    assert!(ui.app().dir_check.is_none());
}

#[test]
fn the_nav_stays_usable_under_the_directories_check_popup() {
    let mut app = Cedinia::mock();
    app.screen = cedinia::Screen::Directories;
    let mut ui = harness(app, PHONE);
    ui.click(keys::DIR_CHECK_OPEN).unwrap();
    ui.click(keys::NAV_SETTINGS).unwrap();
    assert_eq!(ui.app().screen, cedinia::Screen::Settings);
    assert!(ui.app().dir_check.is_none());
}

#[test]
fn the_directories_check_popup_blocks_presses_behind_it() {
    let mut app = Cedinia::mock();
    app.screen = cedinia::Screen::Directories;
    let mut ui = harness(app, PHONE);
    ui.click(keys::DIR_CHECK_OPEN).unwrap();
    drop(ui.click(keys::ADD_INCLUDED));
    assert!(ui.app().path_edit.is_none());
    assert!(ui.app().dirs_popup.is_none());
}

#[test]
fn the_path_field_drops_newlines_and_enter_raises_the_error() {
    let mut app = Cedinia::mock();
    drop(app.update(Msg::PathInput("/mock/a\n/b\r".to_owned())));
    assert_eq!(app.path_input, "/mock/a/b");
    drop(app.update(Msg::PathSubmit));
    assert!(app.path_enter_error);
    drop(app.update(Msg::PathInput("/mock".to_owned())));
    assert!(!app.path_enter_error);
}

#[test]
fn the_permission_popup_closes_with_cancel_and_grant() {
    for key in [keys::PERMISSION_CANCEL, keys::PERMISSION_GRANT] {
        let mut app = Cedinia::mock();
        app.permission_popup = true;
        let mut ui = harness(app, PHONE);
        ui.click(key).unwrap();
        assert!(!ui.app().permission_popup);
    }
}

#[test]
fn home_and_directories_keep_the_last_status_message() {
    let mut app = Cedinia::mock();
    assert_eq!(app.heading().1, cedinia::i18n::tr(cedinia::i18n::ids::STATUS_READY));
    drop(app.update(Msg::StartScan(Tool::EmptyFiles)));
    app.screen = Screen::Directories;
    assert!(
        app.heading()
            .1
            .contains(&cedinia::i18n::tr(cedinia::i18n::ids::SCANNING_FALLBACK))
    );
}

#[test]
fn the_progress_strip_shows_on_every_screen_while_a_scan_runs() {
    let mut app = Cedinia::mock();
    drop(app.update(Msg::StartScan(Tool::EmptyFiles)));
    app.screen = Screen::Settings;
    let ui = harness(app, PHONE);
    assert!(
        ui.text(format!("{}-stage", keys::progress(Tool::EmptyFiles)).as_str())
            .is_some()
    );
}

#[test]
fn escape_closes_the_topmost_overlay_then_leaves_the_tool() {
    let mut app = Cedinia::mock();
    app.settings_tab = cedinia::SettingsTab::Info;
    app.screen = Screen::Settings;
    app.licenses = true;
    let mut ui = harness(app, PHONE);
    ui.key(zelazo::app::Key::Escape).unwrap();
    assert!(!ui.app().licenses);
    assert_eq!(ui.app().screen, Screen::Settings);
    ui.key(zelazo::app::Key::Escape).unwrap();
    assert_eq!(ui.app().screen, Screen::Home);
}

#[test]
fn holding_a_text_field_opens_the_edit_sheet_and_paste_types_the_clipboard() {
    let mut app = Cedinia::mock();
    app.screen = Screen::Settings;
    let mut ui = harness(app, PHONE);
    let field = keys::filter(cedinia::FilterField::COMMON[0]);
    ui.set_clipboard("*.tmp");
    ui.press_down(field.as_str()).unwrap();
    ui.advance(700);
    ui.release(field.as_str()).unwrap();
    assert_eq!(ui.app().edit_menu.as_deref(), Some(field.as_str()));
    ui.click(keys::EDIT_PASTE).unwrap();
    assert_eq!(ui.app().edit_menu, None);
    assert!(
        ui.app()
            .prefs
            .filter(cedinia::FilterField::COMMON[0])
            .ends_with("*.tmp")
    );
}

const TALL_PHONE: (u32, u32) = (PHONE.0, 1400);

#[test]
fn holding_a_selected_field_keeps_the_selection_and_the_toolbar_follows_it() {
    let mut app = Cedinia::mock();
    app.screen = Screen::Settings;
    let mut ui = harness(app, TALL_PHONE).drag_scrolls(true);
    let field = keys::filter(cedinia::FilterField::COMMON[0]);
    ui.click(field.as_str()).unwrap();
    ui.type_text(field.as_str(), "*.tmp").unwrap();
    let hold = |ui: &mut zelazo::test::Harness<Cedinia>| {
        let rect = ui.rect(field.as_str()).unwrap();
        let spot = zelazo::test::Selector::Point(rect.x + 20.0, rect.y + rect.height / 2.0);
        ui.press_down(spot.clone()).unwrap();
        ui.advance(700);
        ui.release(spot).unwrap();
    };
    hold(&mut ui);
    assert!(
        ui.rect("edit-copy").is_ok(),
        "the hold selected the word under the finger"
    );
    ui.rect("edit-select-all").unwrap();
    ui.click("edit-select-all").unwrap();
    assert_eq!(
        ui.app().edit_menu.as_deref(),
        Some(field.as_str()),
        "select all keeps the toolbar"
    );
    ui.rect("edit-copy").unwrap();
    assert!(ui.rect("edit-select-all").is_err(), "everything is selected");
    hold(&mut ui);
    ui.click("edit-copy").unwrap();
    assert_eq!(ui.app().edit_menu, None);
    let whole = ui.app().prefs.filter(cedinia::FilterField::COMMON[0]).to_owned();
    assert_eq!(ui.clipboard(), Some(whole), "the selection survived the second hold");
}

#[test]
fn holding_an_unfocused_field_takes_the_word_under_the_finger() {
    let mut app = Cedinia::mock();
    app.screen = Screen::Settings;
    drop(app.update(Msg::Filter(cedinia::FilterField::COMMON[0], "hello world".into())));
    let mut ui = harness(app, TALL_PHONE).drag_scrolls(true);
    let field = keys::filter(cedinia::FilterField::COMMON[0]);
    let rect = ui.rect(field.as_str()).unwrap();
    let word = zelazo::test::Selector::Point(rect.x + 20.0, rect.y + rect.height / 2.0);
    ui.press_down(word.clone()).unwrap();
    ui.advance(700);
    ui.release(word).unwrap();
    let cursor = ui
        .runtime()
        .ui()
        .text
        .get(&zelazo::ir::NodeKey::new(field.as_str()))
        .copied();
    assert!(cursor.is_some_and(|cursor| cursor.caret != cursor.anchor));
}

#[test]
fn a_tap_on_a_field_closes_its_toolbar_and_opens_none() {
    let mut app = Cedinia::mock();
    app.screen = Screen::Settings;
    drop(app.update(Msg::Filter(cedinia::FilterField::COMMON[0], "hello world".into())));
    let mut ui = harness(app, TALL_PHONE).drag_scrolls(true);
    let field = keys::filter(cedinia::FilterField::COMMON[0]);
    let rect = ui.rect(field.as_str()).unwrap();
    let spot = zelazo::test::Selector::Point(rect.x + 20.0, rect.y + rect.height / 2.0);
    ui.press_down(spot.clone()).unwrap();
    ui.advance(700);
    ui.release(spot.clone()).unwrap();
    assert!(ui.app().edit_menu.is_some());
    ui.press_down(spot.clone()).unwrap();
    ui.advance(100);
    ui.release(spot).unwrap();
    assert_eq!(ui.app().edit_menu, None, "a tap closes the toolbar");
    let elsewhere = zelazo::test::Selector::Point(rect.x + 100.0, rect.y + rect.height / 2.0);
    ui.press_down(elsewhere.clone()).unwrap();
    ui.advance(100);
    ui.release(elsewhere).unwrap();
    assert_eq!(ui.app().edit_menu, None, "a tap on another place opens none");
}

#[test]
fn pressing_another_control_takes_the_focus_from_a_field() {
    let mut app = Cedinia::mock();
    app.screen = Screen::Settings;
    let mut ui = harness(app, TALL_PHONE).drag_scrolls(true);
    let field = keys::filter(cedinia::FilterField::COMMON[0]);
    ui.click(field.as_str()).unwrap();
    assert!(ui.runtime().ui().focus.is_some());
    ui.click(keys::NAV_DIRECTORIES).unwrap();
    assert_ne!(
        ui.runtime().ui().focus.as_ref().map(|key| key.as_str().to_owned()),
        Some(field),
        "the keyboard goes with the focus"
    );
}

#[test]
fn a_second_tap_on_the_caret_opens_the_toolbar_and_typing_closes_it() {
    let mut app = Cedinia::mock();
    app.screen = Screen::Settings;
    drop(app.update(Msg::Filter(cedinia::FilterField::COMMON[0], "hello world".into())));
    let mut ui = harness(app, TALL_PHONE).drag_scrolls(true);
    let field = keys::filter(cedinia::FilterField::COMMON[0]);
    let rect = ui.rect(field.as_str()).unwrap();
    let spot = zelazo::test::Selector::Point(rect.x + 60.0, rect.y + rect.height / 2.0);
    let tap = |ui: &mut zelazo::test::Harness<Cedinia>| {
        ui.press_down(spot.clone()).unwrap();
        ui.advance(50);
        ui.release(spot.clone()).unwrap();
    };
    tap(&mut ui);
    assert_eq!(ui.app().edit_menu, None);
    tap(&mut ui);
    assert_eq!(ui.app().edit_menu.as_deref(), Some(field.as_str()));
    tap(&mut ui);
    assert_eq!(
        ui.app().edit_menu,
        None,
        "tapping the caret once more closes the toolbar"
    );
    tap(&mut ui);
    assert_eq!(
        ui.app().edit_menu.as_deref(),
        Some(field.as_str()),
        "and once more opens it"
    );
    ui.type_text(field.as_str(), "x").unwrap();
    assert_eq!(ui.app().edit_menu, None, "typing closes the toolbar");
}

#[test]
fn pasting_goes_to_the_caret_in_the_middle_of_the_text() {
    let mut app = Cedinia::mock();
    app.screen = Screen::Settings;
    drop(app.update(Msg::Filter(cedinia::FilterField::COMMON[0], "hello world".into())));
    let mut ui = harness(app, TALL_PHONE).drag_scrolls(true);
    let field = keys::filter(cedinia::FilterField::COMMON[0]);
    let rect = ui.rect(field.as_str()).unwrap();
    let spot = zelazo::test::Selector::Point(rect.x + 60.0, rect.y + rect.height / 2.0);
    for _ in 0..2 {
        ui.press_down(spot.clone()).unwrap();
        ui.advance(50);
        ui.release(spot.clone()).unwrap();
    }
    ui.set_clipboard("XX");
    ui.click(keys::EDIT_PASTE).unwrap();
    let value = ui.app().prefs.filter(cedinia::FilterField::COMMON[0]).to_owned();
    assert!(
        value.contains("XX") && !value.starts_with("XX") && !value.ends_with("XX"),
        "{value}"
    );
    assert_eq!(value.len(), "hello world".len() + 2);
}

#[test]
fn dragging_a_selection_handle_moves_that_end_of_the_selection() {
    let mut app = Cedinia::mock();
    app.screen = Screen::Settings;
    drop(app.update(Msg::Filter(cedinia::FilterField::COMMON[0], "hello world".into())));
    let mut ui = harness(app, TALL_PHONE).drag_scrolls(true);
    let field = keys::filter(cedinia::FilterField::COMMON[0]);
    let rect = ui.rect(field.as_str()).unwrap();
    let word = zelazo::test::Selector::Point(rect.x + 20.0, rect.y + rect.height / 2.0);
    ui.press_down(word.clone()).unwrap();
    ui.advance(700);
    ui.release(word).unwrap();
    let cursor = |ui: &zelazo::test::Harness<Cedinia>| {
        ui.runtime()
            .ui()
            .text
            .get(&zelazo::ir::NodeKey::new(field.as_str()))
            .map(|cursor| (cursor.anchor, cursor.caret))
    };
    assert_eq!(cursor(&ui), Some((0, 5)), "the word under the finger");
    let handle = cedinia::edit_caret::handle_key(&field, cedinia::edit_caret::End::Caret);
    let rect = ui.rect(handle.as_str()).unwrap();
    let grab = zelazo::test::Selector::Point(rect.x + rect.width / 2.0, rect.y + 8.0);
    ui.press_down(grab.clone()).unwrap();
    ui.drag_to(rect.x + rect.width / 2.0 + 40.0, rect.y + 8.0).unwrap();
    ui.release(grab).unwrap();
    let (anchor, caret) = cursor(&ui).unwrap();
    assert_eq!(anchor, 0, "the other end stays");
    assert!(caret > 5, "the end moved right: {caret}");
}
