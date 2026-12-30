//! Custom Select uses the process-wide language, so these harnesses take turns.
use std::sync::{Mutex, MutexGuard};

use krokiet::{Krokiet, Msg, Popup, data::Tool, harness, options::Combo, still};
use zelazo::{
    app::{Key, Modifiers},
    ir::{NodeKey, TextOverflow},
    layout::{Axis, Rect, ScrollBarLook},
    scene::{Op, Part},
    test::Harness,
};

#[path = "custom_select/real.rs"]
mod real;

static LANGUAGE: Mutex<()> = Mutex::new(());
const ENGLISH: usize = 0;
const GERMAN: usize = 8;
const BULGARIAN: usize = 18;
const CATALOGS: [(usize, &str); 3] = [
    (GERMAN, include_str!("../i18n/de/krokiet.ftl")),
    (BULGARIAN, include_str!("../i18n/bg/krokiet.ftl")),
    (ENGLISH, include_str!("../i18n/en/krokiet.ftl")),
];
const GROUP_LABEL: &str = "popup_custom_leave_one_in_group_text";

fn open(h: &mut Harness<Krokiet>) {
    h.click("select").expect("selection menu");
    h.click("select-menu-custom").expect("custom selection");
    assert_eq!(h.app().popup, Some(Popup::CustomSelect));
}

fn dialog(tool: Tool, language: usize) -> (MutexGuard<'static, ()>, Harness<Krokiet>) {
    let guard = LANGUAGE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let mut h = harness(still(tool), (800, 600));
    h.system_fonts_when_missing();
    h.send(Msg::Choose(Combo::Language, language));
    h.advance(50);
    open(&mut h);
    (guard, h)
}

fn visible(h: &mut Harness<Krokiet>, key: &str) {
    let (width, height) = h.window();
    let scale = h.scale_factor();
    let node = h.layout().expect("layout").get(&NodeKey::new(key)).expect(key);
    let r = node.rect;
    assert!(!r.is_empty() && r.x >= 0.0 && r.y >= 0.0, "{key}: {r:?}");
    assert!(
        r.right() * scale <= width as f32 && r.bottom() * scale <= height as f32,
        "{key}: {r:?}"
    );
    if let Some(clip) = node.clip {
        assert_eq!(r.intersect(clip), Some(r), "{key} clipped by {clip:?}");
    }
}

fn scroll(h: &mut Harness<Krokiet>, distance: f32) {
    let p = h.rect("custom-dialog").expect("open dialog").center();
    assert!(h.scroll_at(p.x, p.y, 0.0, distance).expect("wheel").is_some());
    h.advance(300);
}

// Read the current one-line Fluent message by identifier, independently of the view's English-to-key translation.
fn catalog_label<'a>(catalog: &'a str, id: &str) -> &'a str {
    let mut values = catalog.lines().filter_map(|line| {
        let (key, value) = line.split_once('=')?;
        (key.trim() == id).then_some(value.trim())
    });
    let value = values.next().expect("label in catalog");
    assert!(
        !value.is_empty() && values.next().is_none(),
        "one nonempty catalog label"
    );
    value
}

fn group_labels() -> [(usize, &'static str); 3] {
    let labels = CATALOGS.map(|(language, catalog)| (language, catalog_label(catalog, GROUP_LABEL)));
    assert_ne!(labels[0].1, labels[2].1, "German catalog must exercise localization");
    assert_ne!(labels[1].1, labels[2].1, "Bulgarian catalog must exercise localization");
    labels
}

fn footer_labels(catalog: &str) -> [(&'static str, &str); 3] {
    [
        (
            "custom-select",
            catalog_label(catalog, "popup_custom_select_button_text"),
        ),
        (
            "custom-unselect",
            catalog_label(catalog, "popup_custom_unselect_button_text"),
        ),
        ("custom-cancel", catalog_label(catalog, "cancel_button")),
    ]
}

fn localized_label(h: &mut Harness<Krokiet>, key: &str, expected: &str) -> (usize, TextOverflow) {
    assert_eq!(h.text(key).as_deref(), Some(expected));
    visible(h, key);
    let (rect, wrap, typography, placement) = h
        .display_list()
        .expect("label display list")
        .0
        .commands
        .iter()
        .find_map(|command| match &command.op {
            Op::Text {
                text,
                rect,
                wrap,
                typography,
                placement,
                ..
            } if command.key.as_str() == key
                && text == expected
                && command.clip.is_none_or(|clip| rect.intersect(clip) == Some(*rect)) =>
            {
                Some((*rect, *wrap, typography.clone(), *placement))
            }
            _ => None,
        })
        .expect("complete label in the display list");
    let shaped = h
        .text_engine()
        .with(|engine| engine.shape_placed(expected, &typography, (rect.width, rect.height, wrap), placement));
    assert!(
        shaped.hidden.is_empty() && shaped.width <= rect.width + 1.0 && shaped.height <= rect.height + 1.0,
        "{key} text {}x{} exceeds its drawn box {rect:?}",
        shaped.width,
        shaped.height
    );
    (shaped.lines.len(), placement.overflow)
}

fn localized_group_label(h: &mut Harness<Krokiet>, expected: &str) {
    let (_, overflow) = localized_label(h, "custom-leave-one-label", expected);
    assert!(matches!(overflow, TextOverflow::Wrap | TextOverflow::BreakWords));
}

fn footer_action_visible(h: &mut Harness<Krokiet>, key: &str, expected: &str, natural: Rect) {
    visible(h, key);
    let label = format!("{key}-label");
    let (lines, overflow) = localized_label(h, &label, expected);
    let button = h.rect(key).expect("footer button rect");
    let label_rect = h.rect(label.as_str()).expect("footer label rect");
    assert_eq!(
        button.intersect(label_rect),
        Some(label_rect),
        "{key}: label outside button"
    );
    assert!(button.height >= natural.height, "{key}: minimum height");
    if natural.width > button.width + 1.0 {
        assert!(matches!(overflow, TextOverflow::Wrap | TextOverflow::BreakWords));
        assert!(
            lines > 1 && button.height > natural.height,
            "{key}: wrapped label height"
        );
    }
}

fn custom_select_clean(h: &mut Harness<Krokiet>) {
    for node in h
        .tree()
        .expect("Custom Select tree")
        .nodes
        .iter()
        .filter(|node| node.key.as_str().starts_with("custom-"))
    {
        assert!(
            node.diagnostics.is_empty(),
            "{}: {:?}",
            node.key.as_str(),
            node.diagnostics
        );
    }
}

#[test]
fn translated_options_reflow_and_keep_focus_across_resizes() {
    for (language, expected) in group_labels() {
        let (_guard, mut h) = dialog(Tool::DuplicateFiles, language);
        h.click("custom-leave-one-box").unwrap();
        for width in [800, 500, 800] {
            h.resize(width, 600);
            for key in ["custom-case-label", "custom-leave-one-label", "custom-save-label"] {
                visible(&mut h, key);
            }
            localized_group_label(&mut h, expected);
            let case = h.rect("custom-case").unwrap();
            let group = h.rect("custom-leave-one").unwrap();
            assert!(case.intersect(group).is_none());
            assert_eq!(
                h.runtime().ui().focus.as_ref().unwrap().as_str(),
                "custom-leave-one-box"
            );
        }
        h.resize(300, 300);
        visible(&mut h, "custom-leave-one-box");
        localized_group_label(&mut h, expected);
        h.key(Key::Space).unwrap();
        assert!(h.app().custom.leave_one);
    }
}

#[test]
fn media_tools_keep_options_and_actions_visible() {
    for tool in [Tool::MusicDuplicates, Tool::SimilarVideos] {
        let (_guard, mut h) = dialog(tool, GERMAN);
        for key in [
            "custom-leave-one-label",
            "custom-save-label",
            "custom-select",
            "custom-unselect",
            "custom-cancel",
        ] {
            visible(&mut h, key);
        }
        scroll(&mut h, 1000.0);
        let last = h.app().custom.columns.len() - 1;
        visible(&mut h, &format!("custom-column-{last}-on"));
        h.click("custom-cancel").unwrap();
        assert_eq!(h.app().popup, None);
    }
}

#[test]
fn an_option_wider_than_the_window_wraps_at_double_scale() {
    for (language, catalog) in CATALOGS {
        let expected = catalog_label(catalog, GROUP_LABEL);
        let actions = footer_labels(catalog);
        let (_guard, mut h) = dialog(Tool::DuplicateFiles, language);
        let wide = h.rect("custom-leave-one-label").unwrap();
        let natural = actions.map(|(key, label)| {
            let rect = h.rect(key).unwrap();
            footer_action_visible(&mut h, key, label, rect);
            rect
        });
        h.set_scale(2.0);
        h.resize(600, 600);
        visible(&mut h, "custom-dialog");
        scroll(&mut h, 1000.0);
        for key in [
            "custom-leave-one-label",
            "custom-save-label",
            "custom-select",
            "custom-unselect",
            "custom-cancel",
        ] {
            visible(&mut h, key);
        }
        localized_group_label(&mut h, expected);
        for ((key, label), rect) in actions.into_iter().zip(natural) {
            footer_action_visible(&mut h, key, label, rect);
        }
        let narrow = h.rect("custom-leave-one-label").unwrap();
        // A shorter translation may fit on its original line.
        if wide.width > narrow.width {
            assert!(narrow.height > wide.height);
        }
        h.click("custom-leave-one-box").unwrap();
        assert!(!h.app().custom.leave_one);
        // With the same zoom but fewer physical pixels the footer must be reachable too.
        h.resize(300, 300);
        visible(&mut h, "custom-leave-one-box");
        h.key(Key::Tab).unwrap();
        h.press_key(Key::Tab, Modifiers::SHIFT).unwrap();
        h.release_key(Key::Tab, Modifiers::SHIFT).unwrap();
        assert_eq!(
            h.runtime().ui().focus.as_ref().unwrap().as_str(),
            "custom-leave-one-box"
        );
        localized_group_label(&mut h, expected);
        h.key(Key::Tab).unwrap();
        assert_eq!(focused_key(&h), "custom-save-box");
        visible(&mut h, "custom-save-box");
        visible(&mut h, "custom-save-label");
        for ((key, label), rect) in actions.into_iter().zip(natural) {
            h.key(Key::Tab).unwrap();
            assert_eq!(focused_key(&h), key);
            footer_action_visible(&mut h, key, label, rect);
            custom_select_clean(&mut h);
        }
        h.key(Key::Enter).unwrap();
        assert_eq!(h.app().popup, None);
    }
}

fn tab_to(h: &mut Harness<Krokiet>, key: &str) {
    for _ in 0..40 {
        if h.runtime()
            .ui()
            .focus
            .as_ref()
            .is_some_and(|focus| focus.as_str() == key)
        {
            return;
        }
        h.key(Key::Tab).expect("Tab to the next control");
    }
    panic!("Tab did not reach {key}");
}

#[test]
fn footer_actions_wrap_and_body_remains_reachable_at_extreme_scale() {
    for (language, catalog) in CATALOGS {
        let actions = footer_labels(catalog);
        let (_guard, mut h) = dialog(Tool::DuplicateFiles, language);
        let natural = actions.map(|(key, _)| h.rect(key).unwrap());
        h.click("custom-column-1-on").unwrap();
        h.type_text("custom-column-1", "*").unwrap();
        h.click("custom-save-box").unwrap();
        // A supported zoom that makes the longer action exceed the viewport even with narrower fonts.
        h.set_scale(2.5);
        h.resize(300, 300);
        let last = format!("custom-column-{}-on", h.app().custom.columns.len() - 1);
        for key in [
            "custom-column-0-on",
            last.as_str(),
            "custom-leave-one-box",
            "custom-save-box",
        ] {
            tab_to(&mut h, key);
            visible(&mut h, key);
        }
        for ((key, label), rect) in actions.into_iter().zip(natural) {
            h.key(Key::Tab).unwrap();
            assert_eq!(focused_key(&h), key);
            footer_action_visible(&mut h, key, label, rect);
            custom_select_clean(&mut h);
        }
        // Reverse traversal still reaches Unselect and Select after the footer has grown.
        for ((key, label), rect) in actions.into_iter().zip(natural).rev().skip(1) {
            h.press_key(Key::Tab, Modifiers::SHIFT).unwrap();
            h.release_key(Key::Tab, Modifiers::SHIFT).unwrap();
            assert_eq!(focused_key(&h), key);
            footer_action_visible(&mut h, key, label, rect);
        }
        h.key(Key::Enter).unwrap();
        assert_eq!(h.app().checked(), 5);
        assert_eq!(h.app().popup, None);

        for (index, key) in [(1, "custom-unselect"), (2, "custom-cancel")] {
            h.set_scale(1.0);
            h.resize(800, 600);
            open(&mut h);
            for ((action, label), rect) in actions.into_iter().zip(natural) {
                let restored = h.rect(action).unwrap();
                assert_eq!((restored.width, restored.height), (rect.width, rect.height));
                footer_action_visible(&mut h, action, label, rect);
            }
            h.set_scale(2.5);
            h.resize(300, 300);
            tab_to(&mut h, key);
            footer_action_visible(&mut h, key, actions[index].1, natural[index]);
            h.key(Key::Enter).unwrap();
            assert_eq!(h.app().checked(), 0);
            assert_eq!(h.app().popup, None);
        }
    }
}

#[test]
fn the_filter_scroll_bar_reaches_both_ends_in_a_short_window() {
    let (_guard, mut h) = dialog(Tool::MusicDuplicates, ENGLISH);
    let scale = 1.25;
    h.set_scale(scale);
    h.resize(1000, 450);
    let body = NodeKey::new("custom-body");
    let bar = h
        .layout()
        .unwrap()
        .get(&body)
        .unwrap()
        .scroll_bars(ScrollBarLook {
            thickness: 6.0,
            margin: 3.0,
        })
        .into_iter()
        .find(|bar| bar.axis == Axis::Vertical)
        .expect("vertical filter scroll bar");
    let thumb = h
        .display_list()
        .unwrap()
        .0
        .commands
        .iter()
        .find_map(|command| match (&command.part, &command.op) {
            (Part::VerticalScrollBar, Op::Fill { rect, .. }) if command.key == body => Some(rect.center()),
            _ => None,
        })
        .expect("drawn scrollbar");
    let start = (thumb.x / scale, thumb.y / scale);
    let travel = bar.track.height - bar.thumb.height;
    h.press_down(start).unwrap();
    for fraction in [0.5_f32, 1.0, 0.5, 0.0] {
        h.drag_to(start.0, start.1 + travel * fraction).unwrap();
        h.advance(50);
        let offset = h.layout().unwrap().get(&body).unwrap().scroll.height;
        assert!(
            (offset - f64::from(bar.max * fraction)).abs() < 1.0,
            "{fraction}: {offset} of {}",
            bar.max
        );
        if fraction > 0.99 {
            visible(&mut h, "custom-save-box");
        }
    }
    h.release(start).unwrap();
    h.advance(50);
    visible(&mut h, "custom-column-0-on");
}

#[test]
fn tab_reveals_the_last_filter_and_later_options_in_a_small_window() {
    let (_guard, mut h) = dialog(Tool::SimilarVideos, BULGARIAN);
    h.resize(300, 300);
    let mut reached = Vec::new();
    for _ in 0..24 {
        h.key(Key::Tab).unwrap();
        h.advance(50);
        let key = h.runtime().ui().focus.as_ref().unwrap().to_string();
        visible(&mut h, &key);
        if let Some(option) = key.strip_suffix("-box") {
            visible(&mut h, &format!("{option}-label"));
        }
        match key.as_str() {
            "custom-column-9-on" | "custom-case-box" | "custom-leave-one-box" => reached.push(key),
            "custom-save-box" => break,
            _ => {}
        }
    }
    assert_eq!(
        reached,
        ["custom-column-9-on", "custom-case-box", "custom-leave-one-box"]
    );
    h.key(Key::Space).unwrap();
    assert!(h.app().custom.save_restore);
    h.key(Key::Escape).unwrap();
    assert_eq!(h.app().popup, None);
}

#[test]
fn filters_select_unselect_and_cancel_on_grouped_and_flat_results() {
    for (tool, expected) in [(Tool::DuplicateFiles, 5), (Tool::EmptyFiles, 3)] {
        let (_guard, mut h) = dialog(tool, ENGLISH);
        assert_eq!(h.rect("custom-leave-one-box").is_ok(), tool.has_groups());
        h.click("custom-column-1-on").unwrap();
        h.type_text("custom-column-1", "*").unwrap();
        h.click("custom-case-box").unwrap();
        h.click("custom-save-box").unwrap();
        h.assert_clean();
        h.click("custom-select").unwrap();
        assert_eq!(h.app().checked(), expected);
        let checked: Vec<_> = h.app().rows().iter().map(|row| row.checked).collect();
        open(&mut h);
        assert!(h.app().custom.case_sensitive);
        assert_eq!(h.text("custom-column-1").as_deref(), Some("*"));
        h.set_value("custom-column-1", "__no_matching_filename__").unwrap();
        assert_eq!(h.app().custom.columns[1].1, "__no_matching_filename__");
        assert!(
            h.app()
                .rows()
                .iter()
                .all(|row| row.header || row.value(1) != "__no_matching_filename__")
        );
        h.click("custom-cancel").unwrap();
        assert_eq!(
            h.app().rows().iter().map(|row| row.checked).collect::<Vec<_>>(),
            checked
        );
        open(&mut h);
        h.set_value("custom-column-1", "*").unwrap();
        h.click("custom-unselect").unwrap();
        assert_eq!(h.app().checked(), 0);
        assert_eq!(h.app().popup, None);
    }
}

fn press_and_render(h: &mut Harness<Krokiet>, key: &str) -> (Rect, Rect, Option<NodeKey>, bool) {
    let node = h
        .layout()
        .expect("checkbox layout")
        .get(&NodeKey::new(key))
        .expect("checkbox");
    let before = node.rect;
    let p = node.visible_rect().expect("visible checkbox portion").center();
    let point = (p.x, p.y);
    h.hover(point).expect("hover checkbox");
    h.png().expect("render frame");
    h.press_down(point).expect("press checkbox");
    h.advance(40);
    h.png().expect("render frame");
    let held = h.rect(key).expect("checkbox rect");
    let hit = h.hovered_at(p.x, p.y).expect("hit test at the stationary pointer");
    let delivered = h.release(point).expect("release checkbox").is_some();
    h.advance(40);
    h.png().expect("render frame");
    assert_eq!(
        held,
        h.rect(key).expect("released checkbox"),
        "checkbox moved on release"
    );
    (before, held, hit, delivered)
}

#[test]
fn a_rendered_pointer_press_keeps_media_checkboxes_stationary() {
    let key = "custom-column-6-on";
    for tool in [Tool::MusicDuplicates, Tool::SimilarVideos] {
        for scale in [1.0, 1.25, 2.0] {
            let (_guard, mut h) = dialog(tool, GERMAN);
            h.set_scale(scale);
            h.resize((800.0 * scale) as u32, (600.0 * scale) as u32);
            let (before, held, hit, delivered) = press_and_render(&mut h, key);
            assert_eq!(before, held, "{tool:?} at {scale} moved while pressed");
            assert_eq!(hit.as_ref().map(NodeKey::as_str), Some(key));
            assert!(delivered && h.app().custom.columns[6].0);
            h.resize((300.0 * scale) as u32, (300.0 * scale) as u32);
            assert_eq!(h.runtime().ui().focus.as_ref().unwrap().as_str(), key);
            visible(&mut h, key);
            h.key(Key::Tab).unwrap();
            assert_eq!(h.runtime().ui().focus.as_ref().unwrap().as_str(), "custom-column-6");
            visible(&mut h, "custom-column-6");
        }
    }
}

#[test]
fn a_rendered_press_on_a_partly_visible_checkbox_stays_put() {
    let key = "custom-column-1-on";
    for tool in [Tool::MusicDuplicates, Tool::SimilarVideos] {
        let (_guard, mut h) = dialog(tool, BULGARIAN);
        h.resize(800, 450);
        let node = h.layout().unwrap().get(&NodeKey::new(key)).unwrap();
        let delta = node.rect.y - node.clip.unwrap().y + 4.0;
        scroll(&mut h, delta);
        let node = h.layout().unwrap().get(&NodeKey::new(key)).unwrap();
        let shown = node.visible_rect().expect("partly visible checkbox");
        assert!(shown.height < node.rect.height && shown.height > node.rect.height / 2.0);
        let (before, held, hit, delivered) = press_and_render(&mut h, key);
        assert_eq!(before, held, "{tool:?} moved the partly clipped checkbox");
        assert_eq!(hit.as_ref().map(NodeKey::as_str), Some(key));
        assert!(delivered && h.app().custom.columns[1].0);
        h.resize(300, 300);
        visible(&mut h, key);
        h.key(Key::Tab).unwrap();
        assert_eq!(h.runtime().ui().focus.as_ref().unwrap().as_str(), "custom-column-1");
        visible(&mut h, "custom-column-1");
    }
}

#[test]
fn long_filter_keeps_the_caret_inside_its_own_scroll_area() {
    let value = "AbCdEf0123456789".repeat(9) + "*.jpg";
    for (width, height, scale) in [(800, 600, 1.0), (500, 600, 1.0), (600, 600, 2.0), (300, 300, 2.0)] {
        let (_guard, mut h) = dialog(Tool::DuplicateFiles, GERMAN);
        let field = "custom-column-0";
        h.click("custom-column-0-on").unwrap();
        h.click(field).unwrap();
        h.set_scale(scale);
        h.resize(width, height);
        let before = h.rect(field).unwrap();
        let body_range = h
            .layout()
            .unwrap()
            .get(&NodeKey::new("custom-body"))
            .unwrap()
            .scroll_range()
            .width;
        h.type_text(field, &value).unwrap();
        h.advance(50);
        let node = h.layout().unwrap().get(&NodeKey::new(field)).unwrap().clone();
        let caret = h.ime_area().unwrap().unwrap();
        assert_eq!(h.app().custom.columns[0].1, value);
        assert_eq!(node.rect.width, before.width);
        assert!(node.scroll.width > 0.0, "long text must scroll within the field");
        assert_eq!(
            h.layout()
                .unwrap()
                .get(&NodeKey::new("custom-body"))
                .unwrap()
                .scroll_range()
                .width,
            body_range
        );
        assert_eq!(
            caret.intersect(node.visible_rect().unwrap()),
            Some(caret),
            "caret at {width}x{height}, scale {scale}"
        );
    }
}

fn body_offset(h: &mut Harness<Krokiet>) -> (f64, f64) {
    let body = h
        .layout()
        .expect("dialog layout")
        .get(&NodeKey::new("custom-body"))
        .expect("scrolling body");
    (body.scroll.width, body.scroll.height)
}

fn focused_key(h: &Harness<Krokiet>) -> &str {
    h.runtime().ui().focus.as_ref().expect("focused control").as_str()
}

fn resize_at_scroll(h: &mut Harness<Krokiet>, width: u32, height: u32, before: (f64, f64), focused: &str) {
    h.resize(width, height);
    h.advance(50);
    let body = h
        .layout()
        .expect("dialog layout")
        .get(&NodeKey::new("custom-body"))
        .expect("scrolling body");
    let range = body.scroll_range();
    assert!(
        (body.scroll.width - before.0.min(f64::from(range.width))).abs() < 1.0
            && (body.scroll.height - before.1.min(f64::from(range.height))).abs() < 1.0,
        "{focused} at {width}x{height}: {before:?} to {:?}, range {range:?}",
        body.scroll
    );
    assert_eq!(focused_key(h), focused);
}

#[test]
fn resizing_keeps_the_place_the_user_scrolled_to() {
    for language in [GERMAN, BULGARIAN, ENGLISH] {
        for tool in [Tool::SimilarVideos, Tool::MusicDuplicates] {
            let (_guard, mut h) = dialog(tool, language);
            h.resize(800, 450);
            let first = "custom-column-0-on";
            h.click(first).unwrap();
            h.advance(50);
            // Deliberately leave a sliver of the focused checkbox on screen.
            let node = h.layout().unwrap().get(&NodeKey::new(first)).unwrap();
            let delta = node.rect.y - node.clip.unwrap().y + 4.0;
            scroll(&mut h, delta);
            let node = h.layout().unwrap().get(&NodeKey::new(first)).unwrap();
            let shown = node.visible_rect().unwrap();
            assert!(shown.height < node.rect.height && shown.height > 0.0);
            let before = body_offset(&mut h);
            resize_at_scroll(&mut h, 800, 449, before, first);

            scroll(&mut h, 1000.0);
            let before = body_offset(&mut h);
            assert!(before.1 > 100.0);
            assert!(
                h.layout()
                    .unwrap()
                    .get(&NodeKey::new(first))
                    .unwrap()
                    .visible_rect()
                    .is_none()
            );
            for height in [448, 460, 600, 450] {
                let before = body_offset(&mut h);
                resize_at_scroll(&mut h, 800, height, before, first);
            }
            h.key(Key::Tab).unwrap();
            assert_eq!(focused_key(&h), "custom-column-0");
            visible(&mut h, "custom-column-0");

            let last = format!("custom-column-{}-on", h.app().custom.columns.len() - 1);
            for _ in 0..24 {
                h.key(Key::Tab).unwrap();
                h.advance(50);
                if focused_key(&h) == last {
                    break;
                }
            }
            assert_eq!(focused_key(&h), last);
            visible(&mut h, &last);
            scroll(&mut h, -1000.0);
            assert_eq!(body_offset(&mut h).1, 0.0);
            resize_at_scroll(&mut h, 800, 449, (0.0, 0.0), &last);
            h.press_key(Key::Tab, Modifiers::SHIFT).unwrap();
            h.release_key(Key::Tab, Modifiers::SHIFT).unwrap();
            let previous = focused_key(&h).to_owned();
            assert_ne!(previous, last);
            visible(&mut h, &previous);
        }
    }
}

#[test]
fn coalesced_scroll_and_resize_keep_both_offsets_bounded_at_double_scale() {
    let (_guard, mut h) = dialog(Tool::SimilarVideos, GERMAN);
    h.set_scale(2.0);
    h.resize(300, 300);
    let first = "custom-column-0-on";
    for _ in 0..6 {
        h.key(Key::Tab).unwrap();
        h.advance(50);
        if focused_key(&h) == first {
            break;
        }
    }
    assert_eq!(focused_key(&h), first);
    visible(&mut h, first);
    let center = h.rect("custom-body").unwrap().center();
    // End both axes without drawing an intermediate frame before the resize.
    assert!(h.scroll_at(center.x, center.y, 10_000.0, 10_000.0).unwrap().is_some());
    let end = h
        .runtime()
        .ui()
        .scroll
        .get(&NodeKey::new("custom-body"))
        .copied()
        .unwrap();
    assert!(end.x > 0.0 && end.y > 100.0);
    resize_at_scroll(&mut h, 302, 302, (end.x, end.y), first);
    let before = body_offset(&mut h);
    resize_at_scroll(&mut h, 300, 300, before, first);
    assert!(body_offset(&mut h).0 > 0.0);
    h.key(Key::Tab).unwrap();
    visible(&mut h, "custom-column-1-on");
}

#[test]
fn option_and_filter_checkboxes_share_the_same_inset() {
    for language in [GERMAN, BULGARIAN, ENGLISH] {
        for tool in [Tool::DuplicateFiles, Tool::MusicDuplicates, Tool::SimilarVideos] {
            let (_guard, mut h) = dialog(tool, language);
            for (width, height, scale) in [(800, 600, 1.0), (640, 560, 1.25), (300, 300, 1.0), (300, 300, 2.0)] {
                h.set_scale(scale);
                h.resize(width, height);
                let x = h.rect("custom-column-0-on").unwrap().x;
                for key in ["custom-case-box", "custom-save-box"] {
                    assert!(
                        (x - h.rect(key).unwrap().x).abs() < 0.1,
                        "{tool:?} {language} {width}x{height}@{scale}: {key}"
                    );
                }
                // The group option can share the first row if its label fits.
                if h.rect("custom-leave-one").unwrap().y >= h.rect("custom-case").unwrap().bottom() {
                    assert!((x - h.rect("custom-leave-one-box").unwrap().x).abs() < 0.1);
                }
            }
        }
    }
}
