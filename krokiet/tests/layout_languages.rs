//! The popups in the longest translations: the language is global to the process, so this has its own test binary.

mod common;

use std::sync::{Mutex, PoisonError};

use common::{POPUPS, SIZES, problems, with_popup};
use krokiet::{Msg, data::Tool, options::Combo};

/// One test per language, so `nextest` runs them in separate processes at once; `cargo test` runs them in threads of one
/// process, where the global language makes the lock necessary.
static LANGUAGE_IN_USE: Mutex<()> = Mutex::new(());

/// The default window is the tightest.
fn popups_are_whole_in(language: usize) {
    let _guard = LANGUAGE_IN_USE.lock().unwrap_or_else(PoisonError::into_inner);
    let mut found = Vec::new();
    for tool in [Tool::DuplicateFiles, Tool::BrokenFiles, Tool::VideoOptimizer] {
        for popup in POPUPS {
            let build = || {
                let mut h = with_popup(tool, popup, SIZES[1]);
                h.system_fonts_when_missing();
                h.send(Msg::Choose(Combo::Language, language));
                h.advance(30);
                h
            };
            found.extend(problems(&build, &format!("language {language} {tool:?} {popup:?}")).0);
        }
    }
    assert!(found.is_empty(), "{} problems:\n{}", found.len(), found.join("\n"));
}

macro_rules! language_tests {
    ($($name:ident: $language:expr),* $(,)?) => {
        $(#[test] fn $name() { popups_are_whole_in($language); })*
    };
}

// The languages with the longest words whose scripts this machine has fonts for: CJK, Arabic and Hindi need fonts it lacks.
language_tests! {
    popups_are_whole_in_language_1: 1,
    popups_are_whole_in_language_4: 4,
    popups_are_whole_in_language_8: 8,
    popups_are_whole_in_language_15: 15,
    popups_are_whole_in_language_16: 16,
    popups_are_whole_in_language_19: 19,
    popups_are_whole_in_language_26: 26,
}
