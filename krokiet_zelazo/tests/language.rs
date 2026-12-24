//! The language chosen in the settings changes the texts of the views; kept in its own test binary because the
//! language is global to the process.

use std::sync::Mutex;

use krokiet_zelazo::{Krokiet, Msg, Popup, Screen, harness, options::Combo};

/// The language is global to the process, so the tests that change it take turns.
static LANGUAGE: Mutex<()> = Mutex::new(());

#[test]
fn polish_texts_replace_english_ones_and_english_comes_back() {
    let _guard = LANGUAGE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let mut h = harness(Krokiet::mock(), (1100, 760));
    h.advance(50);
    assert_eq!(h.text("tool-duplicate_files-label").as_deref(), Some("Duplicate Files"));
    h.send(Msg::Choose(Combo::Language, 1));
    h.advance(50);
    assert_ne!(
        h.text("tool-duplicate_files-label").as_deref(),
        Some("Duplicate Files"),
        "the tool is translated"
    );
    h.send(Msg::Choose(Combo::Language, 0));
    h.advance(50);
    assert_eq!(h.text("tool-duplicate_files-label").as_deref(), Some("Duplicate Files"));
    assert!(matches!(h.app().screen, Screen::Tool(_)));
    h.assert_clean();
}

#[test]
fn every_screen_stays_clean_in_the_longest_translations() {
    let _guard = LANGUAGE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    use krokiet_zelazo::data::Tool;
    let mut h = harness(Krokiet::mock(), (1100, 760));
    h.system_fonts_when_missing();
    // The scripts this machine has fonts for (CJK, Arabic and Hindi need fonts it lacks).
    for language in [1, 4, 8, 15, 16, 19, 26] {
        h.send(Msg::Choose(Combo::Language, language));
        for tool in Tool::ALL {
            h.send(Msg::Show(Screen::Tool(tool)));
            h.advance(30);
            h.assert_clean();
        }
        // File Search filters on the global rayon pool, which a later real scan could no longer configure.
        h.send(Msg::Show(Screen::Tool(Tool::DuplicateFiles)));
        h.click("scan").unwrap();
        h.advance(100);
        h.rect("progress").unwrap();
        h.assert_clean();
        assert!(h.wait_until(std::time::Duration::from_secs(30), |app| app.scanning().is_none()));
        h.send(Msg::Open(Popup::Settings));
        h.advance(30);
        h.assert_clean();
        h.send(Msg::ClosePopup);
        h.send(Msg::Show(Screen::About));
        h.send(Msg::Diagnostic(krokiet_zelazo::diagnostic::DiagnosticMsg::Open));
        h.send(Msg::Diagnostic(krokiet_zelazo::diagnostic::DiagnosticMsg::TestFile));
        h.advance(30);
        h.assert_clean();
        h.send(Msg::ClosePopup);
        h.send(Msg::Show(Screen::Tool(Tool::DuplicateFiles)));
    }
}

#[test]
fn a_scan_summary_is_worded_by_the_chosen_language() {
    let _guard = LANGUAGE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let root = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("krokiet_zelazo_language");
    drop(std::fs::remove_dir_all(&root));
    std::fs::create_dir_all(&root).unwrap();
    krokiet_zelazo::backend::init_paths(Some((root.join("cache"), root.join("config"))));
    let mut app = Krokiet::real();
    app.included = vec![krokiet_zelazo::PathEntry {
        path: root.to_string_lossy().into_owned(),
        reference: false,
        selected: false,
    }];
    app.excluded.clear();
    app.tool = krokiet_zelazo::data::Tool::EmptyFolders;
    app.screen = Screen::Tool(krokiet_zelazo::data::Tool::EmptyFolders);
    app.settings.choices.insert(Combo::Language, 1);
    let mut h = harness(app, (1100, 760));
    h.advance(50);
    h.click("scan").unwrap();
    assert!(h.wait_until(std::time::Duration::from_secs(30), |app| app.scanning().is_none()));
    let summary = h.app().summary.clone();
    assert!(!summary.is_empty());
    assert!(!summary.starts_with("Found"), "{summary}");
}
