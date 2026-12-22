//! The explorer (`Harness::explore`): only what a user can reach, checked after every step.

use krokiet_zelazo::{data::Tool, harness, still, theme};
use zelazo::test::Explore;

/// The language list is left alone: it draws every language in its own script, which needs the CJK, Arabic and Hindi
/// system fonts that a machine running the tests may lack (the language tests cover the texts).
fn plan(seed: u64) -> Explore {
    Explore::new(seed).themes(vec![theme()]).steps(500).deny("language")
}

#[test]
fn exploring_what_a_user_can_reach_finds_no_problem() {
    for seed in [1, 2, 3, 35, 47] {
        let mut h = harness(still(Tool::DuplicateFiles), (1100, 760));
        let report = h.explore(&plan(seed)).unwrap();
        assert!(report.passed(), "seed {seed} {}", report.summary());
    }
}

#[test]
fn exploring_the_default_window_of_the_real_application_finds_no_problem() {
    for seed in [14, 15] {
        let mut h = harness(still(Tool::DuplicateFiles), (800, 600));
        let report = h.explore(&plan(seed)).unwrap();
        assert!(report.passed(), "seed {seed} {}", report.summary());
    }
}

/// Seeds that found a problem once, started from the tool they were found in.
#[test]
fn exploring_from_other_tools_finds_no_problem() {
    {
        let (seed, tool) = (4_u64, Tool::MusicDuplicates);
        let mut h = harness(still(tool), (1100, 760));
        let report = h.explore(&plan(seed)).unwrap();
        assert!(report.passed(), "seed {seed} {tool:?} {}", report.summary());
    }
}
