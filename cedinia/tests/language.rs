//! The language is a global of the process, so its tests live apart from the others.

use cedinia::{Cedinia, Msg, data::Tool};
use zelazo::app::App;

#[test]
fn picking_a_language_translates_the_texts_and_is_remembered() {
    let mut app = Cedinia::mock();
    drop(app.update(Msg::Language(1)));
    assert_eq!(app.prefs.language, "pl");
    let polish = Tool::DuplicateFiles.name();
    drop(app.update(Msg::Language(0)));
    assert_eq!(app.prefs.language, "en");
    assert_eq!(Tool::DuplicateFiles.name(), "Duplicates");
    assert_ne!(polish, "Duplicates");
}

#[test]
fn the_system_language_is_saved_at_first_start() {
    let folder = std::env::temp_dir().join(format!("cedinia_language_{}", std::process::id()));
    let file = folder.join("settings.json");
    let app = Cedinia::mock().with_store(Some(file.clone()));
    assert!(!app.prefs.language.is_empty());
    let saved = std::fs::read_to_string(&file).unwrap();
    assert!(saved.contains(&app.prefs.language));
    drop(std::fs::remove_dir_all(folder));
}
