//! Every page of the widget gallery, in both themes: no diagnostics and every widget clean in every pose.

use krokiet_zelazo::{GALLERY_PAGES, Krokiet, Msg, harness};
use zelazo::test::PoseSweep;

fn page(index: usize, dark: bool) -> zelazo::test::Harness<Krokiet> {
    let mut app = Krokiet::mock();
    app.gallery = Some(index);
    let mut window = harness(app, (1100, 900)).theme(krokiet_zelazo_widgets::theme(dark));
    window.send(Msg::GalleryPage(index));
    window
}

#[test]
fn every_gallery_page_is_clean_in_both_themes() {
    let mut problems = Vec::new();
    for dark in [true, false] {
        for (index, name) in GALLERY_PAGES.iter().enumerate() {
            let mut window = page(index, dark);
            let report = window.sweep_poses(&PoseSweep::default()).unwrap();
            assert!(!report.looks.is_empty(), "{name}: nothing to pose");
            problems.extend(
                report
                    .problems()
                    .into_iter()
                    .map(|line| format!("{} {name}: {line}", if dark { "dark" } else { "light" })),
            );
        }
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}
