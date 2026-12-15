//! The explorer (`Harness::explore`): only what a user can reach, checked after every step.

use krokiet_zelazo::{data::Tool, harness, still, theme};
use zelazo::test::Explore;

#[test]
fn exploring_what_a_user_can_reach_finds_no_problem() {
    for seed in 1..=3_u64 {
        let mut h = harness(still(Tool::DuplicateFiles), (1100, 760));
        let report = h.explore(&Explore::new(seed).themes(vec![theme()]).steps(200)).unwrap();
        assert!(report.passed(), "{}", report.summary());
    }
}
