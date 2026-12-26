use krokiet_zelazo::{Krokiet, harness};
use zelazo::scene::{Op, Part};

fn bars(h: &mut zelazo::test::Harness<Krokiet>) -> Vec<(String, f32, f32, f32, f32, u8)> {
    let (list, _) = h.display_list().expect("a frame was drawn");
    list.commands
        .iter()
        .filter_map(|c| match (&c.part, &c.op) {
            (Part::VerticalScrollBar, Op::Fill { rect, color, .. }) => {
                Some((format!("{:?}", c.key), rect.x, rect.y, rect.width, rect.height, color.a))
            }
            _ => None,
        })
        .collect()
}

#[test]
fn a_scroll_bar_is_wide_with_the_pointer_over_a_row_or_the_bar_and_thin_away_from_the_list() {
    let mut h = harness(Krokiet::mock(), (1100, 400));
    h.click("scan").unwrap();
    for _ in 0..60 {
        h.advance(50);
    }
    let row = h.rect("results-duplicate_files-row-1").unwrap();
    h.hover((row.x + 50.0, row.y + 5.0)).unwrap();
    let on_row = bars(&mut h);
    let list_bar = on_row
        .iter()
        .find(|bar| bar.0.contains("results-duplicate_files-list"))
        .expect("the list shows a bar")
        .clone();
    assert!(
        list_bar.5 > 0 && list_bar.3 >= 4.0,
        "visible and easy to grab: {list_bar:?}"
    );
    h.hover((list_bar.1 + 1.0, list_bar.2 + 5.0)).unwrap();
    assert_eq!(bars(&mut h), on_row, "the bar the pointer is on stays wide");
    h.hover("scan").unwrap();
    let away = bars(&mut h);
    let thin = away
        .iter()
        .find(|bar| bar.0.contains("results-duplicate_files-list"))
        .expect("the list shows a bar");
    assert!(thin.3 < list_bar.3, "a bar the pointer is away from is thin: {thin:?}");
}
