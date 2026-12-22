//! What the layout tests share: the popups to open, the combo boxes of a frame and the check for text cut off at the side.

use krokiet::{Krokiet, Msg, Popup, data::Tool, harness, still};
use zelazo::test::Harness;

pub const SIZES: [(u32, u32); 4] = [(1100, 760), (800, 600), (1500, 950), (700, 500)];

/// What zelazo does not report: a node that a clipping box cuts off at the side (a value wider than its list, a label
/// wider than its button), which looks like a truncated word. Vertical cuts are what scrolling does.
pub fn cut_off(h: &mut Harness<Krokiet>, what: &str) -> Vec<String> {
    // The 2px border of a dialog lies outside its own clip.
    const TOLERANCE: f32 = 2.5;
    let tree = h.tree().expect("the tree of the frame");
    // What scrolls sideways or sits in a text field is meant to be cut, and so are the titles of columns the user
    // narrows.
    let meant_to_be_cut = |mut at: Option<usize>| {
        while let Some(index) = at {
            let Some(node) = tree.nodes.get(index) else {
                return false;
            };
            if node.role == zelazo::ir::Role::TextInput || node.scroll.as_ref().is_some_and(|scroll| scroll.max_x > 0.0)
            {
                return true;
            }
            at = node.parent;
        }
        false
    };
    tree.nodes
        .iter()
        .enumerate()
        .filter(|(_, node)| node.visible && node.on_screen && node.role != zelazo::ir::Role::Group)
        .filter(|(_, node)| !node.key.as_str().contains("-column-"))
        .filter(|(index, _)| !meant_to_be_cut(Some(*index)))
        .filter_map(|(_, node)| {
            let clip = node.clip?;
            let out = (clip.x - node.rect.x).max(node.rect.right() - clip.right());
            (out > TOLERANCE && node.rect.width > 0.0).then(|| {
                format!(
                    "{what}: {} ({:?}) is cut off by {out:.0}px at the side of {clip:?}",
                    node.key.as_str(),
                    node.role
                )
            })
        })
        .collect()
}

/// Every popup a user can open from a tool without more than a message.
pub const POPUPS: [Popup; 20] = [
    Popup::Select,
    Popup::Sort,
    Popup::Delete,
    Popup::Trash,
    Popup::ToolSettings,
    Popup::Move,
    Popup::Save,
    Popup::CustomSelect,
    Popup::Clean,
    Popup::Optimize,
    Popup::Repair,
    Popup::References,
    Popup::Hardlink,
    Popup::Softlink,
    Popup::Help,
    Popup::OtherApps,
    Popup::Diagnostic,
    Popup::Scope,
    Popup::CleanCache,
    Popup::DeletePreset,
];

pub fn combos_of(h: &mut Harness<Krokiet>) -> Vec<String> {
    h.tree()
        .expect("the tree of the frame")
        .nodes
        .iter()
        .filter(|node| node.role == zelazo::ir::Role::ComboBox && node.key.as_str() != "language")
        .map(|node| node.key.as_str().to_owned())
        .collect()
}

/// `tool` with its first rows checked and `popup` open.
pub fn with_popup(tool: Tool, popup: Popup, size: (u32, u32)) -> Harness<Krokiet> {
    let mut h = harness(still(tool), size);
    for row in 0..3 {
        h.send(Msg::Check(row));
    }
    h.send(Msg::Open(popup));
    h
}

/// What is wrong with the frame, by zelazo and by [`cut_off`], with every combo box list of it opened one by one.
pub fn problems(build: &dyn Fn() -> Harness<Krokiet>, what: &str) -> (Vec<String>, usize) {
    let mut found = Vec::new();
    let mut h = build();
    found.extend(h.failures().expect("the frame").iter().map(|d| format!("{what}: {d}")));
    found.extend(cut_off(&mut h, what));
    let mut opened = 0;
    for key in combos_of(&mut h) {
        let mut h = build();
        if h.click(key.as_str()).is_ok() {
            opened += 1;
            found.extend(
                h.failures()
                    .expect("the frame")
                    .iter()
                    .map(|d| format!("{what}, {key} open: {d}")),
            );
            found.extend(cut_off(&mut h, &format!("{what}, {key} open")));
        }
    }
    (found, opened)
}
