//! The popups in the longest translations: the language is global to the process, so this has its own test binary.

mod common;

use common::{POPUPS, SIZES, problems, with_popup};
use krokiet::{Msg, data::Tool, options::Combo};

/// The scripts this machine has fonts for (CJK, Arabic and Hindi need fonts it lacks): Polish, Russian, Korean-free
/// Latin ones with long words, German and Vietnamese among them. The default window is the tightest.
const LANGUAGES: [usize; 7] = [1, 4, 8, 15, 16, 19, 26];

#[test]
fn the_popups_are_whole_in_the_longest_translations() {
    let mut found = Vec::new();
    for language in LANGUAGES {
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
    }
    assert!(found.is_empty(), "{} problems:\n{}", found.len(), found.join("\n"));
}
