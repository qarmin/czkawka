//! A disk has tens of thousands of boxes: the pointer moving over the chart must not rebuild each of them.

use std::time::{Duration, Instant};

use krokiet_zelazo::{
    Krokiet, Screen,
    data::Tool,
    disk_tree::{Category, Node, Totals},
    harness,
};

const HOVERS: usize = 20;
/// Far above what a cached layout takes and far below what laying the tree out for every step did (330 ms each).
const BUDGET: Duration = Duration::from_millis(100);

fn tree(depth: usize, fan: usize, name: &str) -> Node {
    if depth == 0 {
        return Node {
            name: name.to_owned(),
            size: 1000 + (name.len() as u64 * 7919) % 5000,
            category: Category::Other,
            children: Vec::new(),
            totals: Totals::default(),
        };
    }
    let children: Vec<Node> = (0..fan).map(|i| tree(depth - 1, fan, &format!("{name}{i}"))).collect();
    Node {
        name: name.to_owned(),
        size: children.iter().map(|child| child.size).sum(),
        category: Category::Folder,
        children,
        totals: Totals::default(),
    }
}

fn hover_time(rings: bool) -> Duration {
    let mut app = Krokiet::mock();
    app.disk.tree = Some(tree(5, 9, "n"));
    app.tool = Tool::DiskUsage;
    app.screen = Screen::Tool(Tool::DiskUsage);
    let mut h = harness(app, (1100, 760));
    if rings {
        h.click("disk-rings").expect("the rings are on screen");
    }
    h.advance(30);
    let start = Instant::now();
    for i in 0..HOVERS {
        h.hover((200.0 + i as f32 * 37.0, 150.0 + (i % 5) as f32 * 41.0))
            .expect("the pointer is inside the window");
    }
    start.elapsed()
}

#[test]
fn hovering_the_treemap_of_a_big_tree_is_fast() {
    let took = hover_time(false);
    assert!(took < BUDGET * HOVERS as u32, "{HOVERS} hovers took {took:?}");
}

#[test]
fn hovering_the_rings_of_a_big_tree_is_fast() {
    let took = hover_time(true);
    assert!(took < BUDGET * HOVERS as u32, "{HOVERS} hovers took {took:?}");
}

#[test]
fn a_long_tree_list_of_the_rings_scrolls_inside_its_box() {
    let mut app = Krokiet::mock();
    app.disk.tree = Some(tree(2, 12, "folder"));
    app.tool = Tool::DiskUsage;
    app.screen = Screen::Tool(Tool::DiskUsage);
    let mut h = harness(app, (1100, 760));
    h.click("disk-rings").unwrap();
    h.advance(30);
    h.assert_clean();
}
