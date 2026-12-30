//! Real duplicate scans and saved filter state with private test fixtures.
use std::{fs, path::Path, time::Duration};

use krokiet::{
    Krokiet, Msg, PathEntry, Screen,
    data::Tool,
    harness,
    options::{Combo, General, Search, Switch},
};
use zelazo::{ir::NodeKey, test::Harness};

use super::{GERMAN, LANGUAGE, open, press_and_render, scroll, visible};

fn scroll_to_near_edge(h: &mut Harness<Krokiet>, key: &str) {
    let node = h
        .layout()
        .expect("dialog layout")
        .get(&NodeKey::new(key))
        .expect("checkbox");
    let delta = node.rect.bottom() - node.clip.expect("scroll clip").bottom() + 9.0;
    scroll(h, delta);
    visible(h, key);
}

fn scanned_duplicates(files: &Path, restore: bool) -> Harness<Krokiet> {
    let mut app = if restore {
        Krokiet::real_with_saved_settings()
    } else {
        Krokiet::real()
    };
    app.tool = Tool::DuplicateFiles;
    app.screen = Screen::Tool(Tool::DuplicateFiles);
    app.included = vec![PathEntry::new(files.to_str().expect("UTF-8 fixture path"))];
    app.excluded.clear();
    for switch in [
        Switch::Search(Search::UseCache),
        Switch::Search(Search::DeleteOutdated),
        Switch::General(General::ShowNotification),
    ] {
        if app.settings.is_on(switch) {
            app.settings.flip(switch);
        }
    }
    let mut h = harness(app, (800, 600));
    h.system_fonts_when_missing();
    h.send(Msg::Choose(Combo::Language, GERMAN));
    h.advance(50);
    h.click("scan").expect("start duplicate scan");
    assert!(h.wait_until(Duration::from_secs(30), |app| app.scanning().is_none()));
    assert_eq!(h.app().rows().iter().filter(|row| !row.header).count(), 2);
    assert_eq!(h.app().checked(), 0);
    h
}

fn checked_names(h: &Harness<Krokiet>) -> Vec<String> {
    h.app()
        .rows()
        .iter()
        .filter(|row| row.checked)
        .map(|row| row.value(1).into_owned())
        .collect()
}

#[test]
fn a_rendered_group_checkbox_press_preserves_real_duplicate_selection() {
    let _guard = LANGUAGE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join("custom-select-press");
    let files = root.join("files");
    fs::create_dir_all(&files).unwrap();
    let names = ["Alpha-one.txt", "Alpha-two.txt"];
    let content = vec![42_u8; 128 * 1024];
    for name in names {
        fs::write(files.join(name), &content).unwrap();
    }
    krokiet::backend::init_paths(Some((root.join("cache"), root.join("config"))));
    let key = "custom-leave-one-box";
    for initial in [false, true] {
        let mut h = scanned_duplicates(&files, false);
        open(&mut h);
        if !initial {
            h.click(key).unwrap();
        }
        assert_eq!(h.app().custom.leave_one, initial);
        h.click("custom-column-1-on").unwrap();
        h.type_text("custom-column-1", "Alpha*").unwrap();
        h.resize(300, 300);
        scroll_to_near_edge(&mut h, key);
        let (before, held, hit, delivered) = press_and_render(&mut h, key);
        let leave_one = h.app().custom.leave_one;
        h.click("custom-select").unwrap();
        assert_eq!(
            h.app().checked(),
            if initial { 2 } else { 1 },
            "leave one {initial} -> {leave_one}, before {before:?}, held {held:?}, hit {hit:?}, released {delivered}"
        );
        assert_eq!(before, held);
        assert_eq!(hit.as_ref().map(NodeKey::as_str), Some(key));
        assert!(delivered);
        assert_eq!(leave_one, !initial);
        for name in names {
            assert_eq!(fs::read(files.join(name)).unwrap(), content);
        }
    }

    let mut h = scanned_duplicates(&files, false);
    open(&mut h);
    h.click("custom-column-1-on").unwrap();
    h.type_text("custom-column-1", "Alpha-one*").unwrap();
    h.click("custom-save-box").unwrap();
    h.click("custom-case-box").unwrap();
    h.click(key).unwrap();
    h.click("custom-select").unwrap();
    assert_eq!(checked_names(&h), ["Alpha-one.txt"]);
    let state_file = root.join("config/config_custom_select_state.json");
    let saved = fs::read(&state_file).unwrap();

    let mut fresh = scanned_duplicates(&files, true);
    open(&mut fresh);
    assert_eq!(fresh.app().custom.columns[1], (true, "Alpha-one*".to_owned()));
    assert!(fresh.app().custom.case_sensitive && fresh.app().custom.save_restore);
    assert!(!fresh.app().custom.leave_one);
    fresh.click("custom-select").unwrap();
    assert_eq!(checked_names(&fresh), ["Alpha-one.txt"]);
    open(&mut fresh);
    fresh.set_value("custom-column-1", "Alpha-two*").unwrap();
    assert_eq!(fresh.app().custom.columns[1].1, "Alpha-two*");
    fresh.click("custom-cancel").unwrap();
    assert_eq!(checked_names(&fresh), ["Alpha-one.txt"]);
    assert_eq!(fs::read(&state_file).unwrap(), saved);
    open(&mut fresh);
    assert_eq!(fresh.app().custom.columns[1].1, "Alpha-one*");
    fresh.click("custom-cancel").unwrap();
    for name in names {
        assert_eq!(fs::read(files.join(name)).unwrap(), content);
    }
}
