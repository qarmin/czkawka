//! The real source: scans of `czkawka_core` over a directory the test makes itself.

use std::{
    fs,
    path::{Path, PathBuf},
    sync::{Arc, atomic::AtomicBool},
    time::Duration,
};

use krokiet_zelazo::{
    DataSource, Krokiet, PathEntry, Screen,
    backend::{ScanRequest, scan},
    data::Tool,
    harness,
    options::{Search, Switch},
};

const BIG: usize = 32 * 1024;

fn directory(name: &str) -> PathBuf {
    let base = Path::new(env!("CARGO_TARGET_TMPDIR")).join("krokiet_zelazo");
    krokiet_zelazo::backend::init_paths(Some((base.join("cache"), base.join("config"))));
    let path = base.join(name);
    drop(fs::remove_dir_all(&path));
    fs::create_dir_all(&path).unwrap();
    path
}

fn app_over(path: &Path, tool: Tool) -> Krokiet {
    let mut app = Krokiet::real();
    app.included = vec![PathEntry {
        path: path.to_string_lossy().into_owned(),
        reference: false,
        selected: false,
    }];
    app.excluded.clear();
    app.settings.flip(Switch::Search(Search::UseCache));
    app.tool = tool;
    app.screen = Screen::Tool(tool);
    app
}

fn request(path: &Path, tool: Tool) -> ScanRequest {
    app_over(path, tool).scan_request()
}

#[test]
fn the_real_application_is_not_the_mock() {
    assert_eq!(Krokiet::real().source, DataSource::Real);
    assert_eq!(Krokiet::mock().source, DataSource::Mock);
}

#[test]
fn duplicates_are_found_in_groups_under_a_header() {
    let root = directory("duplicates");
    fs::create_dir_all(root.join("a")).unwrap();
    fs::create_dir_all(root.join("b")).unwrap();
    fs::write(root.join("a/same.bin"), vec![7_u8; BIG]).unwrap();
    fs::write(root.join("b/same_copy.bin"), vec![7_u8; BIG]).unwrap();
    fs::write(root.join("b/other.bin"), vec![9_u8; BIG]).unwrap();
    let output = scan(
        &request(&root, Tool::DuplicateFiles),
        &Arc::new(AtomicBool::new(false)),
        &|_| {},
    );
    assert_eq!(output.rows.len(), 3, "a header and two files: {output:?}");
    assert!(output.rows[0].header);
    assert!(
        output.summary.starts_with("Found 1 duplicate files in 1 groups"),
        "{}",
        output.summary
    );
}

#[test]
fn empty_folders_and_files_are_listed_with_their_paths() {
    let root = directory("empties");
    fs::create_dir_all(root.join("hollow/inner")).unwrap();
    fs::write(root.join("empty.txt"), b"").unwrap();
    let stop = Arc::new(AtomicBool::new(false));
    let folders = scan(&request(&root, Tool::EmptyFolders), &stop, &|_| {});
    assert!(!folders.rows.is_empty(), "{folders:?}");
    assert!(folders.rows.iter().any(|row| row.value(0) == "hollow"), "{folders:?}");
    let files = scan(&request(&root, Tool::EmptyFiles), &stop, &|_| {});
    assert_eq!(files.rows.len(), 1, "{files:?}");
    assert_eq!(files.rows[0].value(1), "empty.txt");
    assert!(files.summary.starts_with("Found 1 empty files"), "{}", files.summary);
}

#[test]
fn no_included_path_is_reported_instead_of_scanning() {
    let mut app = app_over(&directory("none"), Tool::EmptyFolders);
    app.included.clear();
    let output = scan(&app.scan_request(), &Arc::new(AtomicBool::new(false)), &|_| {});
    assert!(output.rows.is_empty());
    assert!(
        output.summary.starts_with("Cannot start scan when no included paths"),
        "{}",
        output.summary
    );
}

#[test]
fn a_scan_started_from_the_window_fills_the_list_and_ends() {
    let root = directory("window");
    fs::create_dir_all(root.join("hollow")).unwrap();
    let mut h = harness(app_over(&root, Tool::EmptyFolders), (1100, 760));
    h.click("scan").unwrap();
    assert!(h.app().scanning().is_some(), "the scan runs on a worker");
    assert!(
        h.wait_until(Duration::from_secs(30), |app| app.scanning().is_none()),
        "the scan ends"
    );
    assert!(
        h.app().summary.starts_with("Found 1 empty folders"),
        "{}",
        h.app().summary
    );
    assert_eq!(h.app().rows().len(), 1);
    h.assert_clean();
}

#[test]
fn delete_removes_the_checked_file_from_the_disk_and_from_the_list() {
    let root = directory("delete");
    let doomed = root.join("doomed.txt");
    let kept = root.join("kept.txt");
    fs::write(&doomed, b"").unwrap();
    fs::write(&kept, b"").unwrap();
    let mut h = harness(app_over(&root, Tool::EmptyFiles), (1100, 760));
    h.click("scan").unwrap();
    assert!(h.wait_until(Duration::from_secs(30), |app| app.scanning().is_none()));
    assert_eq!(h.app().rows().len(), 2);
    let at = h
        .app()
        .rows()
        .iter()
        .position(|row| row.value(1) == "doomed.txt")
        .unwrap();
    h.click(format!("results-empty_files-row-{at}-checkbox").as_str())
        .unwrap();
    h.click("delete").unwrap();
    h.click("dialog-ok").unwrap();
    assert!(h.wait_until(Duration::from_secs(30), |app| app.rows().len() == 1));
    assert!(!doomed.exists(), "the file is gone");
    assert!(kept.exists(), "the unchecked file stays");
    assert!(h.app().messages.iter().any(|line| line.starts_with("Deleted 1 items")));
}

#[test]
fn the_mock_never_touches_the_disk() {
    let root = directory("mock");
    let file = root.join("file.txt");
    fs::write(&file, b"").unwrap();
    let mut h = harness(Krokiet::mock(), (1100, 760));
    h.click("scan").unwrap();
    h.advance(3000);
    h.click("results-duplicate_files-row-2-checkbox").unwrap();
    h.click("delete").unwrap();
    h.click("dialog-ok").unwrap();
    assert!(file.exists());
}

#[test]
fn every_wired_tool_scans_an_empty_directory_and_says_so() {
    let root = directory("every_tool");
    fs::write(root.join("note.txt"), b"text").unwrap();
    let stop = Arc::new(AtomicBool::new(false));
    for tool in Tool::ALL {
        let output = scan(&request(&root, tool), &stop, &|_| {});
        if tool == Tool::FileSearch {
            assert!(output.table.is_some(), "the table of files");
            continue;
        }
        if tool == Tool::DiskUsage {
            assert!(output.tree.is_some(), "the measured tree");
            assert!(output.summary.starts_with("Measured 1 files"), "{}", output.summary);
            continue;
        }
        let lists_any_file = tool == Tool::BigFiles;
        assert!(lists_any_file || output.rows.is_empty(), "{tool:?}: {output:?}");
        assert!(output.summary.starts_with("Found "), "{tool:?}: {}", output.summary);
    }
}

#[test]
fn file_search_lists_what_the_scan_found_and_the_query_filters_it() {
    let root = directory("file_search");
    fs::create_dir_all(root.join("docs")).unwrap();
    fs::write(root.join("docs/report.pdf"), b"pdf").unwrap();
    fs::write(root.join("notes.txt"), b"text").unwrap();
    let mut h = harness(app_over(&root, Tool::FileSearch), (1100, 760));
    h.click("scan").unwrap();
    assert!(h.wait_until(Duration::from_secs(30), |app| app.scanning().is_none()));
    h.settle();
    let all = h.app().file_search.matching;
    assert!(all >= 3, "two files and a folder at least: {all}");
    h.send(krokiet_zelazo::Msg::FileSearch(
        krokiet_zelazo::file_search::FileSearchMsg::Query("report".to_owned()),
    ));
    h.settle();
    assert_eq!(h.app().file_search.matching, 1);
    assert_eq!(h.app().rows()[0].value(1), "report.pdf");
    h.assert_clean();
}

#[test]
fn disk_usage_measures_the_directory_into_a_tree_for_the_treemap() {
    let root = directory("disk_usage");
    fs::create_dir_all(root.join("music")).unwrap();
    fs::write(root.join("music/song.mp3"), vec![1_u8; 4096]).unwrap();
    fs::write(root.join("note.txt"), vec![1_u8; 100]).unwrap();
    let mut h = harness(app_over(&root, Tool::DiskUsage), (1100, 760));
    h.click("scan").unwrap();
    assert!(h.wait_until(Duration::from_secs(30), |app| app.scanning().is_none()));
    let tree = h.app().disk.tree.as_ref().expect("a tree after the scan");
    assert_eq!(tree.size, 4196);
    assert_eq!(tree.children.len(), 2);
    assert!(h.app().summary.starts_with("Measured 2 files"), "{}", h.app().summary);
    h.assert_clean();
}

#[test]
fn hardlink_and_softlink_replace_the_derived_file_with_a_link_to_the_original() {
    use krokiet_zelazo::backend::files::{Rework, link};
    let root = directory("links");
    let original = root.join("original.bin");
    let hard = root.join("hard.bin");
    let soft = root.join("soft.bin");
    for path in [&original, &hard, &soft] {
        fs::write(path, b"same").unwrap();
    }
    let name = |path: &Path| path.to_string_lossy().into_owned();
    let outcome = link(vec![(name(&original), name(&hard))], &Rework::Hardlink);
    assert_eq!(outcome.errors, Vec::<String>::new());
    assert_eq!(outcome.done, vec![name(&hard)]);
    let outcome = link(vec![(name(&original), name(&soft))], &Rework::Softlink);
    assert_eq!(outcome.errors, Vec::<String>::new());
    assert!(fs::symlink_metadata(&soft).unwrap().file_type().is_symlink());
    assert_eq!(fs::read(&hard).unwrap(), b"same");
}

#[test]
fn fixing_an_extension_renames_the_file_and_refuses_to_overwrite() {
    use krokiet_zelazo::backend::files::fix_extensions;
    let root = directory("rename");
    let wrong = root.join("picture.txt");
    fs::write(&wrong, b"x").unwrap();
    fs::write(root.join("taken.txt"), b"x").unwrap();
    fs::write(root.join("taken.png"), b"x").unwrap();
    let name = |path: PathBuf| path.to_string_lossy().into_owned();
    let outcome = fix_extensions(vec![
        (name(wrong.clone()), "png, apng".to_owned()),
        (name(root.join("taken.txt")), "png".to_owned()),
        (name(root.join("nothing.txt")), String::new()),
    ]);
    assert_eq!(outcome.done, vec![name(wrong.clone())]);
    assert_eq!(outcome.errors.len(), 2, "{:?}", outcome.errors);
    assert!(root.join("picture.png").exists() && !wrong.exists());
}

#[test]
fn move_and_copy_place_files_and_keep_both_on_conflict_when_asked() {
    use krokiet_zelazo::backend::files::{Placement, relocate};
    let root = directory("relocate");
    let target = root.join("target");
    fs::create_dir_all(&target).unwrap();
    let source = root.join("a.txt");
    fs::write(&source, b"1").unwrap();
    fs::write(target.join("a.txt"), b"old").unwrap();
    let name = source.to_string_lossy().into_owned();
    let plain = Placement {
        copy: true,
        preserve_folders: false,
        rename_on_conflict: false,
    };
    let refused = relocate(vec![name.clone()], &target, plain);
    assert!(refused.done.is_empty() && refused.errors.len() == 1);
    let copied = relocate(
        vec![name.clone()],
        &target,
        Placement {
            rename_on_conflict: true,
            ..plain
        },
    );
    assert_eq!(copied.done.len(), 1);
    assert!(source.exists() && target.join("a_1.txt").exists());
    let moved = relocate(
        vec![name],
        &target,
        Placement {
            copy: false,
            rename_on_conflict: true,
            ..plain
        },
    );
    assert_eq!(moved.done.len(), 1);
    assert!(!source.exists() && target.join("a_2.txt").exists());
}

#[test]
fn the_text_fields_of_the_settings_reach_the_scan() {
    use krokiet_zelazo::options::TextField;
    let root = directory("fields");
    fs::write(root.join("a.txt"), b"").unwrap();
    fs::write(root.join("b.log"), b"").unwrap();
    let mut h = harness(app_over(&root, Tool::EmptyFiles), (1100, 760));
    h.send(krokiet_zelazo::Msg::SettingText(
        TextField::AllowedExtensions,
        "txt".to_owned(),
    ));
    h.click("scan").unwrap();
    assert!(h.wait_until(Duration::from_secs(30), |app| app.scanning().is_none()));
    assert_eq!(h.app().rows().len(), 1, "{}", h.app().summary);
    assert_eq!(h.app().rows()[0].value(1), "a.txt");
}

#[test]
fn clean_exif_removes_the_tags_the_scan_listed() {
    use krokiet_zelazo::backend::files::clean_exif;
    let root = directory("exif");
    let photo = root.join("photo.jpg");
    fs::copy(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../czkawka_core/test_resources/images/normal.jpg"),
        &photo,
    )
    .unwrap();
    let before = fs::metadata(&photo).unwrap().len();
    let outcome = clean_exif(vec![photo.to_string_lossy().into_owned()], true);
    assert_eq!(outcome.errors, Vec::<String>::new());
    assert_eq!(outcome.done.len(), 1);
    let left = czkawka_core::tools::exif_remover::core::extract_exif_tags_public(&photo).unwrap();
    assert!(left.is_empty(), "{left:?} left");
    assert!(fs::metadata(&photo).unwrap().len() <= before);
}

#[test]
fn save_writes_text_csv_and_json_with_a_group_per_block() {
    use krokiet_zelazo::{backend::files::save_results, data::Row};
    let root = directory("save");
    let rows = vec![
        Row::from_values(vec!["a, b".to_owned(), "1".to_owned()]),
        Row::from_values(vec!["c".to_owned(), "2".to_owned()]),
    ];
    let files = save_results(&root, "results", &["Name", "Size"], &rows).unwrap();
    assert_eq!(files.len(), 3);
    assert_eq!(
        fs::read_to_string(root.join("results.csv")).unwrap(),
        "Name,Size\n\"a, b\",1\nc,2\n"
    );
    let json: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(root.join("results.json")).unwrap()).unwrap();
    assert_eq!(json[0][1]["Name"], "c");
}

#[test]
fn the_numbers_of_the_tool_settings_reach_the_scan() {
    use krokiet_zelazo::options::TextField;
    let root = directory("tool_numbers");
    for name in ["a.bin", "b.bin", "c.bin"] {
        fs::write(root.join(name), vec![1_u8; BIG]).unwrap();
    }
    fs::write(root.join("keep.xyz"), b"x").unwrap();
    let mut h = harness(app_over(&root, Tool::BigFiles), (1100, 760));
    h.send(krokiet_zelazo::Msg::SettingText(
        TextField::BigFilesCount,
        "2".to_owned(),
    ));
    h.click("scan").unwrap();
    assert!(h.wait_until(Duration::from_secs(30), |app| app.scanning().is_none()));
    assert_eq!(h.app().rows().len(), 2, "{}", h.app().summary);

    let mut h = harness(app_over(&root, Tool::TemporaryFiles), (1100, 760));
    h.send(krokiet_zelazo::Msg::SettingText(
        TextField::TemporaryExtensions,
        ".xyz".to_owned(),
    ));
    h.click("scan").unwrap();
    assert!(h.wait_until(Duration::from_secs(30), |app| app.scanning().is_none()));
    assert_eq!(h.app().rows().len(), 1, "{}", h.app().summary);
    assert_eq!(h.app().rows()[0].value(1), "keep.xyz");
}

#[test]
fn a_saved_preset_comes_back_with_switches_choices_and_texts() {
    use krokiet_zelazo::{
        options::{Combo, General, TextField},
        persist,
        settings::SettingsState,
    };
    drop(directory("persist"));
    let mut state = SettingsState::default();
    state.flip(Switch::General(General::DarkTheme));
    state.choices.insert(Combo::HashSize, 2);
    state.texts.insert(TextField::AllowedExtensions, "jpg,png".to_owned());
    state.scale = 1.5;
    state.tab_widths.insert("big_files".to_owned(), vec![35.0, 100.0]);
    state.presets.names[0] = "Work".to_owned();
    persist::save(&state, 0).unwrap();
    let shared =
        fs::read_to_string(Path::new(env!("CARGO_TARGET_TMPDIR")).join("krokiet_zelazo/config/config_preset_0.json"))
            .unwrap();
    assert!(shared.contains("\"excluded_items\""), "{shared}");
    let mut fresh = SettingsState::default();
    persist::restore_names(&mut fresh);
    assert_eq!(fresh.presets.names[0], "Work");
    assert!(persist::load(&mut fresh, 0).unwrap());
    assert!(!fresh.is_on(Switch::General(General::DarkTheme)));
    assert_eq!(fresh.chosen_index(Combo::HashSize), 2);
    assert_eq!(fresh.text(TextField::AllowedExtensions), "jpg,png");
    assert!((fresh.scale - 1.5).abs() < f32::EPSILON);
    assert_eq!(fresh.tab_widths.get("big_files"), Some(&vec![35.0, 100.0]));
    assert!(!persist::load(&mut fresh, 8).unwrap(), "an unsaved preset");
}

#[test]
fn bad_names_are_renamed_to_the_suggested_name_without_overwriting() {
    use krokiet_zelazo::backend::files::rename_to;
    let root = directory("rename_to");
    let bad = root.join(" bad .txt");
    fs::write(&bad, b"x").unwrap();
    fs::write(root.join("taken.txt"), b"x").unwrap();
    fs::write(root.join("taken2.txt"), b"x").unwrap();
    let name = |path: &Path| path.to_string_lossy().into_owned();
    let outcome = rename_to(vec![
        (name(&bad), "bad.txt".to_owned()),
        (name(&root.join("taken.txt")), "taken2.txt".to_owned()),
    ]);
    assert_eq!(outcome.done, vec![name(&bad)]);
    assert_eq!(outcome.errors.len(), 1);
    assert!(root.join("bad.txt").exists());
}

#[test]
fn optimize_re_encodes_a_video_with_ffmpeg() {
    use krokiet_zelazo::backend::files::{Encoding, optimize};
    let root = directory("optimize");
    let video = root.join("clip.mp4");
    let made = std::process::Command::new("ffmpeg")
        .args([
            "-v",
            "error",
            "-y",
            "-f",
            "lavfi",
            "-i",
            "testsrc=duration=1:size=128x96:rate=10",
        ])
        .arg(&video)
        .status();
    if !made.is_ok_and(|status| status.success()) {
        return;
    }
    let outcome = optimize(
        vec![video.to_string_lossy().into_owned()],
        Encoding {
            fail_if_bigger: false,
            overwrite: false,
            limit_size: false,
            limit_fps: false,
            codec: czkawka_core::tools::video_optimizer::VideoCodec::H264,
            quality: 28,
            hardware: czkawka_core::tools::video_optimizer::HardwareEncoder::None,
            noise_reduction: czkawka_core::tools::video_optimizer::NoiseReductionMethod::None,
            noise_strength: 5,
            max_size: (1920, 1920),
            max_fps: 60,
            custom_command: None,
        },
    );
    assert_eq!(outcome.errors, Vec::<String>::new());
    assert!(root.join("clip.czkawka_optimized.mp4").exists());
}

#[test]
fn a_path_can_be_typed_into_the_manual_add_dialog() {
    let root = directory("manual");
    let mut h = harness(app_over(&root, Tool::EmptyFiles), (1100, 760));
    h.click("excluded-manual").unwrap();
    h.rect("dialog").unwrap();
    h.send(krokiet_zelazo::Msg::ManualDraft("/mnt/typed".to_owned()));
    h.click("dialog-ok").unwrap();
    h.rect("dialog").unwrap_err();
    assert!(h.app().excluded.iter().any(|entry| entry.path == "/mnt/typed"));
    h.assert_clean();
}

#[test]
fn the_manual_add_dialog_takes_one_path_per_line_and_needs_text() {
    let root = directory("manual_lines");
    let mut h = harness(app_over(&root, Tool::EmptyFiles), (1100, 760));
    h.click("excluded-manual").unwrap();
    let area = h.rect("manual-path").unwrap();
    assert!(
        area.height > 80.0 && area.width > 300.0,
        "the text area fills the dialog body: {area:?}"
    );
    h.send(krokiet_zelazo::Msg::ManualDraft("/mnt/one\n\n /mnt/two ".to_owned()));
    h.click("dialog-ok").unwrap();
    let paths: Vec<_> = h.app().excluded.iter().map(|entry| entry.path.as_str()).collect();
    assert!(paths.contains(&"/mnt/one") && paths.contains(&"/mnt/two"), "{paths:?}");
    h.assert_clean();
}

#[test]
fn a_reference_folder_gives_the_original_as_the_header_of_its_group() {
    let root = directory("reference");
    fs::create_dir_all(root.join("ref")).unwrap();
    fs::create_dir_all(root.join("other")).unwrap();
    fs::write(root.join("ref/original.bin"), vec![3_u8; BIG]).unwrap();
    fs::write(root.join("other/copy.bin"), vec![3_u8; BIG]).unwrap();
    let mut app = app_over(&root, Tool::DuplicateFiles);
    app.included = vec![
        PathEntry {
            path: root.join("ref").to_string_lossy().into_owned(),
            reference: true,
            selected: false,
        },
        PathEntry {
            path: root.join("other").to_string_lossy().into_owned(),
            reference: false,
            selected: false,
        },
    ];
    let output = scan(&app.scan_request(), &Arc::new(AtomicBool::new(false)), &|_| {});
    assert_eq!(output.rows.len(), 2, "{output:?}");
    assert!(output.rows[0].header && output.rows[0].value(1) == "original.bin");
    assert!(!output.rows[1].header);
    assert!(
        output.summary.starts_with("Found 1 duplicate files in 1 groups"),
        "{}",
        output.summary
    );
}

#[test]
fn the_optimize_button_re_encodes_the_checked_video_of_a_real_scan() {
    let root = directory("optimize_window");
    let video = root.join("clip.mp4");
    let made = std::process::Command::new("ffmpeg")
        .args([
            "-v",
            "error",
            "-y",
            "-f",
            "lavfi",
            "-i",
            "testsrc=duration=1:size=128x96:rate=10",
        ])
        .arg(&video)
        .status();
    if !made.is_ok_and(|status| status.success()) {
        return;
    }
    let mut h = harness(app_over(&root, Tool::VideoOptimizer), (1100, 760));
    h.send(krokiet_zelazo::Msg::SettingText(
        krokiet_zelazo::options::TextField::MinimumSize,
        "0".to_owned(),
    ));
    h.click("scan").unwrap();
    assert!(h.wait_until(Duration::from_secs(60), |app| app.scanning().is_none()));
    assert_eq!(h.app().rows().len(), 1, "{}", h.app().summary);
    h.click("results-video_optimizer-row-0-checkbox").unwrap();
    h.click("optimize").unwrap();
    h.click("dialog-ok").unwrap();
    assert!(h.wait_until(Duration::from_secs(60), |app| {
        app.messages.iter().any(|line| line.starts_with("Optimized"))
    }));
    assert!(
        root.join("clip.czkawka_optimized.mp4").exists(),
        "{:?}",
        h.app().messages
    );
}

#[test]
fn the_optimize_button_crops_the_black_bars_of_a_real_scan() {
    use krokiet_zelazo::options::{Combo, TextField};
    let root = directory("crop_window");
    let video = root.join("bars.mp4");
    let made = std::process::Command::new("ffmpeg")
        .args([
            "-v",
            "error",
            "-y",
            "-f",
            "lavfi",
            "-i",
            "color=c=red:s=128x48:rate=10:duration=3",
            "-vf",
            "pad=128:96:0:24:black",
        ])
        .arg(&video)
        .status();
    if !made.is_ok_and(|status| status.success()) {
        return;
    }
    let mut app = app_over(&root, Tool::VideoOptimizer);
    app.settings.choices.insert(Combo::OptimizerMode, 0);
    let mut h = harness(app, (1100, 760));
    h.send(krokiet_zelazo::Msg::SettingText(TextField::MinimumSize, "0".to_owned()));
    h.click("scan").unwrap();
    assert!(h.wait_until(Duration::from_secs(60), |app| app.scanning().is_none()));
    assert_eq!(h.app().rows().len(), 1, "{}", h.app().summary);
    assert!(h.app().rows()[0].crop.is_some());
    h.click("results-video_optimizer-row-0-checkbox").unwrap();
    h.click("optimize").unwrap();
    h.click("dialog-ok").unwrap();
    assert!(h.wait_until(Duration::from_secs(60), |app| {
        app.messages.iter().any(|line| line.starts_with("Optimized"))
    }));
    assert!(
        h.app().messages.iter().all(|line| !line.contains("rror")),
        "{:?}",
        h.app().messages
    );
}

#[test]
fn the_hardlink_button_links_the_checked_duplicate_to_the_unchecked_original() {
    use std::os::unix::fs::MetadataExt;
    let root = directory("hardlink_window");
    fs::write(root.join("a.bin"), vec![5_u8; BIG]).unwrap();
    fs::write(root.join("b.bin"), vec![5_u8; BIG]).unwrap();
    let mut h = harness(app_over(&root, Tool::DuplicateFiles), (1100, 760));
    h.click("scan").unwrap();
    assert!(h.wait_until(Duration::from_secs(30), |app| app.scanning().is_none()));
    assert_eq!(h.app().rows().len(), 3);
    h.click("results-duplicate_files-row-2-checkbox").unwrap();
    h.click("hardlink").unwrap();
    h.click("dialog-ok").unwrap();
    assert!(h.wait_until(Duration::from_secs(30), |app| {
        app.messages.iter().any(|line| line.starts_with("Hardlinked"))
    }));
    let inode = |name: &str| fs::metadata(root.join(name)).unwrap().ino();
    assert_eq!(inode("a.bin"), inode("b.bin"));
}

#[test]
fn the_clean_button_removes_the_exif_tags_of_the_checked_photo_found_by_a_scan() {
    let root = directory("exif_window");
    let photo = root.join("photo.jpg");
    fs::copy(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../czkawka_core/test_resources/images/normal.jpg"),
        &photo,
    )
    .unwrap();
    let mut h = harness(app_over(&root, Tool::ExifRemover), (1100, 760));
    h.send(krokiet_zelazo::Msg::SettingText(
        krokiet_zelazo::options::TextField::MinimumSize,
        "0".to_owned(),
    ));
    h.click("scan").unwrap();
    assert!(h.wait_until(Duration::from_secs(30), |app| app.scanning().is_none()));
    assert_eq!(h.app().rows().len(), 1, "{}", h.app().summary);
    h.click("results-exif_remover-row-0-checkbox").unwrap();
    h.click("clean").unwrap();
    h.click("dialog-ok").unwrap();
    assert!(h.wait_until(Duration::from_secs(30), |app| {
        app.messages.iter().any(|line| line.starts_with("Cleaned EXIF"))
    }));
    assert!(
        !h.app().messages.iter().any(|line| line.contains("Failed")),
        "{:?}",
        h.app().messages
    );
}
