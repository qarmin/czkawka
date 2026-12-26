use krokiet_zelazo::{Krokiet, harness};
use zelazo::scene::{Op, Part};

fn fill_of(h: &mut zelazo::test::Harness<Krokiet>, key: &str) -> Option<(u8, u8, u8)> {
    let (list, _) = h.display_list().expect("a frame was drawn");
    list.commands.iter().find_map(|c| match (&c.op, &c.part) {
        (Op::Fill { color, .. }, Part::Fill) if format!("{:?}", c.key) == key => Some((color.r, color.g, color.b)),
        _ => None,
    })
}

#[test]
fn a_combo_box_fills_darker_under_the_pointer_and_when_pressed() {
    let mut h = harness(Krokiet::mock(), (1100, 700));
    h.click("settings").unwrap();
    let rest = fill_of(&mut h, "NodeKey(\"preset\")").expect("the preset combo has a fill");
    h.hover("preset").unwrap();
    let hovered = fill_of(&mut h, "NodeKey(\"preset\")").unwrap();
    assert_ne!(rest, hovered, "the fill follows the pointer");
    h.press_down("preset").unwrap();
    let pressed = fill_of(&mut h, "NodeKey(\"preset\")").unwrap();
    assert_ne!(hovered, pressed, "and a press");
}
