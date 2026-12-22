//! The design lints of zelazo over the screens of the app. Work under a sheet that hides it fails the test; the
//! pressable nodes smaller than a finger are listed by `just touch-targets` (the design has many of
//! them, so they are a list to work through, not a failure).

use cedinia::{Cedinia, Msg, Screen, compare::Mode, data::Tool, harness};
use zelazo::{
    app::App,
    test::{DesignLint, DesignRules},
};

const PHONE: (u32, u32) = (400, 800);

fn scanned(tool: Tool) -> Cedinia {
    let mut app = Cedinia::mock();
    app.finish_mock_scan(tool);
    app.screen = Screen::Tool(tool);
    app
}

fn screens() -> Vec<(String, Cedinia)> {
    let mut all = vec![("home".to_owned(), Cedinia::mock())];
    for tool in Tool::ALL {
        all.push((format!("{tool:?}"), scanned(tool)));
        let mut menu = scanned(tool);
        drop(menu.update(Msg::OpenMenu(tool, 1)));
        all.push((format!("{tool:?} menu"), menu));
        let mut selecting = scanned(tool);
        drop(selecting.update(Msg::OpenSelection(tool)));
        all.push((format!("{tool:?} selection"), selecting));
    }
    for mode in Mode::ALL {
        let mut compare = scanned(Tool::SimilarImages);
        drop(compare.update(Msg::OpenCompare(Tool::SimilarImages)));
        drop(compare.update(Msg::CompareMode(mode)));
        all.push((format!("compare {mode:?}"), compare));
    }
    for screen in [Screen::Directories, Screen::Settings] {
        let mut app = Cedinia::mock();
        app.screen = screen;
        all.push((format!("{screen:?}"), app));
    }
    all
}

fn lints(rules: &DesignRules) -> Vec<(String, DesignLint)> {
    screens()
        .into_iter()
        .flat_map(|(name, app)| {
            let mut ui = harness(app, PHONE);
            ui.design_lints(rules)
                .expect("the lints run")
                .into_iter()
                .map(move |lint| (name.clone(), lint))
                .collect::<Vec<_>>()
        })
        .collect()
}

#[test]
fn no_screen_builds_what_a_full_window_sheet_hides() {
    let hidden: Vec<String> = lints(&DesignRules::phone())
        .into_iter()
        .filter(|(_, lint)| matches!(lint, DesignLint::HiddenWork { .. }))
        .map(|(name, lint)| format!("{name}: {lint}"))
        .collect();
    assert!(hidden.is_empty(), "{hidden:#?}");
}

#[test]
#[ignore = "a list to work through, run by `just touch-targets`"]
#[expect(clippy::print_stdout, reason = "the list is the output")]
fn touch_targets_smaller_than_a_finger() {
    let mut small: Vec<String> = lints(&DesignRules::phone())
        .into_iter()
        .filter(|(_, lint)| matches!(lint, DesignLint::SmallTouchTarget { .. }))
        .map(|(name, lint)| format!("{name}: {lint}"))
        .collect();
    small.sort();
    small.dedup();
    for line in &small {
        println!("{line}");
    }
    println!("{} small touch targets", small.len());
}
