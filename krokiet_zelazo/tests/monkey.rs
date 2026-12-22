//! Random input (`Harness::monkey`).

use krokiet_zelazo::{data::Tool, harness, still, theme};

#[test]
fn random_input_never_gives_a_frame_that_differs_from_one_made_from_scratch() {
    for seed in 1..=3_u64 {
        let mut h = harness(still(Tool::DuplicateFiles), (1100, 760));
        assert_eq!(h.monkey_in(seed, 300, &[theme()]), Ok(()));
    }
}
