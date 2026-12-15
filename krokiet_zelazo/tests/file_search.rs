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
        Some("Found 7 files in 0 ms, 30 MiB in total")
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
