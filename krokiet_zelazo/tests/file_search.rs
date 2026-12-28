use krokiet_zelazo::{
    Msg,
    data::Tool,
    file_search::{FileSearchMsg, Toggle},
    harness, still,
};

const SAMPLE_ENTRIES: usize = 11;

fn matching(h: &zelazo::test::Harness<krokiet_zelazo::Krokiet>) -> usize {
    h.app().file_search.matching
}

#[test]
fn the_sample_table_lists_every_entry_and_a_query_narrows_it() {
    let mut h = harness(still(Tool::FileSearch), (1100, 760));
    h.assert_clean();
    assert_eq!(matching(&h), SAMPLE_ENTRIES);
    assert_eq!(
        h.text("summary-text").as_deref(),
        Some("Found 7 files in 0 ms, 28.73 MiB in total")
    );
    h.send(Msg::FileSearch(FileSearchMsg::Query("song".to_owned())));
    h.settle();
    assert_eq!(matching(&h), 1);
    h.assert_clean();
}

#[test]
fn toggles_change_how_the_text_matches() {
    let mut h = harness(still(Tool::FileSearch), (1100, 760));
    h.send(Msg::FileSearch(FileSearchMsg::Query("^IMG_.*\\.jpg$".to_owned())));
    h.settle();
    assert_eq!(matching(&h), 0, "plain text does not read a pattern");
    h.send(Msg::FileSearch(FileSearchMsg::Toggle(Toggle::Regex)));
    h.settle();
    assert_eq!(matching(&h), 1);
    h.assert_clean();
}

#[test]
fn the_clear_button_of_the_focused_query_empties_it() {
    let mut h = harness(still(Tool::FileSearch), (1100, 760));
    h.send(Msg::FileSearch(FileSearchMsg::Query("song".to_owned())));
    h.settle();
    assert!(
        h.click("file-search-query-clear").is_err(),
        "no clear button without focus"
    );
    h.focus("file-search-query").expect("the query takes focus");
    h.click("file-search-query-clear").expect("the clear button is there");
    assert_eq!(h.app().file_search.params.text, "");
    h.send(Msg::FileSearch(FileSearchMsg::Query("again".to_owned())));
    h.settle();
    h.click("file-search-query-clear")
        .expect("the focus went back to the field, so the button shows again");
    h.assert_clean();
}

#[test]
fn an_invalid_pattern_shows_a_line_and_keeps_the_list() {
    let mut h = harness(still(Tool::FileSearch), (1100, 760));
    h.send(Msg::FileSearch(FileSearchMsg::Toggle(Toggle::Regex)));
    h.send(Msg::FileSearch(FileSearchMsg::Query("(".to_owned())));
    h.settle();
    assert_eq!(matching(&h), SAMPLE_ENTRIES);
    assert!(h.text("file-search-invalid").is_some());
    h.send(Msg::FileSearch(FileSearchMsg::Query("song".to_owned())));
    h.settle();
    assert!(h.text("file-search-invalid").is_none());
}

#[test]
fn the_caption_adds_the_checked_entries_and_their_size() {
    let mut h = harness(still(Tool::FileSearch), (1100, 760));
    let plain = h.text("file-search-caption").expect("caption");
    assert!(!plain.contains("Selected"), "{plain}");
    h.send(Msg::Check(0));
    h.settle();
    let line = h.text("file-search-caption").expect("caption");
    assert!(line.contains("Selected: 1 entries, "), "{line}");
}

#[test]
fn the_context_menu_of_a_found_file_only_opens_and_copies() {
    use krokiet_zelazo::Popup;
    let mut h = harness(still(Tool::FileSearch), (1100, 760));
    h.send(Msg::Open(Popup::Context {
        row: 0,
        x: 40.0,
        y: 10.0,
    }));
    h.rect("context-menu").unwrap();
    h.rect("context-0-1").unwrap();
    h.rect("context-1-0").unwrap();
    h.rect("context-2-0").unwrap_err();
    h.assert_clean();
}

#[test]
fn a_spinner_turns_beside_the_caption_while_the_list_is_made_again() {
    let mut h = harness(still(Tool::FileSearch), (1100, 760));
    h.node_json("file-search-busy").unwrap_err();
    h.send(Msg::FileSearch(FileSearchMsg::Query("song".to_owned())));
    if h.app().file_search.running {
        h.node_json("file-search-busy").unwrap();
    }
    h.settle();
    assert!(!h.app().file_search.running);
    h.node_json("file-search-busy").unwrap_err();
}

#[test]
fn a_new_filter_keeps_the_checks_of_entries_it_hid_and_shows_again() {
    let mut h = harness(still(Tool::FileSearch), (1100, 760));
    let first = h.app().rows()[0].value(1).into_owned();
    h.send(Msg::Check(0));
    h.send(Msg::FileSearch(FileSearchMsg::Query("zzz-no-such-entry".to_owned())));
    h.settle();
    assert_eq!(matching(&h), 0);
    h.send(Msg::FileSearch(FileSearchMsg::Query(String::new())));
    h.settle();
    let at = h.app().rows().iter().position(|row| row.value(1) == first).unwrap();
    assert!(h.app().rows()[at].checked, "the check survived the filter");
}
