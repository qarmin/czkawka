//! The table and the dialog frame of the widget gallery, laid out like the Tables page of Krokiet's gallery.

use zelazo::{
    app::{Element, ViewCx},
    ir::{
        Dimension, FlexDirection, LayoutStyle, Overflow, Size,
        tokens::{color, typography},
    },
};

use crate::{
    Msg,
    confirm::dialog_box_suffixed,
    data::Row,
    gallery::{NAME_WIDTH, ROW_GAP, cell, flow, label},
    widgets::{
        controls::{accent_button, accent_button_disabled, text},
        navigation::Navigation,
        table::{self, Table, TableMsgs},
    },
};

const TABLE_SIZE: (f32, f32) = (460.0, 140.0);
const FRAME_SIZE: (f32, f32) = (460.0, 150.0);
const SELECTION_WIDTH: f32 = 35.0;
const SORTED_BY_NAME: usize = 2;
const HOVERED_ROW: usize = 1;

const MSGS: TableMsgs<Msg> = TableMsgs {
    check: |_| Msg::Idle,
    click: |_, _| Msg::Idle,
    open: |_| Msg::Idle,
    menu: |_, _, _| Msg::Idle,
    key: |_, _, _| Msg::Idle,
    sort: |_| Msg::Idle,
    resize: |_| Msg::Idle,
    lock: |_, _| Msg::Idle,
};

fn row(size: &str, name: &str, date: &str) -> Row {
    Row::from_values(vec![size.to_owned(), name.to_owned(), date.to_owned()])
}

fn sample_rows() -> Vec<Row> {
    let mut checked = row("1.2 MiB", "IMG_0002.jpg", "2026-12-02");
    checked.checked = true;
    let mut selected = row("3.4 MiB", "IMG_0003.jpg", "2026-12-03");
    selected.selected = true;
    vec![
        row("", "photo_set", "2026-12-01").into_header(),
        row("1.2 MiB", "IMG_0001.jpg", "2026-12-01"),
        checked,
        selected,
        row("3.4 MiB", "IMG_0004.jpg", "2026-12-04"),
    ]
}

fn sized(key: &str, (width, height): (f32, f32), content: Element<Msg>) -> Element<Msg> {
    Element::container(key.to_owned())
        .layout(LayoutStyle {
            size: Size {
                width: Dimension::Px(width),
                height: Dimension::Px(height),
            },
            overflow_x: Overflow::Clip,
            overflow_y: Overflow::Clip,
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .child(content)
}

fn named(id: &str, name: &str, sample: Element<Msg>) -> Element<Msg> {
    flow(
        &format!("{id}-row"),
        FlexDirection::Row,
        ROW_GAP,
        vec![
            cell(format!("{id}-name"), NAME_WIDTH, label(&format!("{id}-label"), name)),
            sample,
        ],
    )
}

fn sample_table(
    cx: &ViewCx,
    key: &str,
    rows: &[Row],
    (locked, descending): (bool, bool),
    posed_hover: Option<usize>,
) -> Element<Msg> {
    table::view(
        cx,
        Table {
            key: key.to_owned(),
            name: "Sample table".to_owned(),
            columns: vec![
                ("Selection", SELECTION_WIDTH),
                ("Size", 80.0),
                ("File Name", 150.0),
                ("Modified", 160.0),
            ],
            locked: vec![false, locked, false, false],
            sorted: Some((SORTED_BY_NAME, descending)),
            fill: false,
            rows,
            nav: Navigation::default(),
            msgs: MSGS,
            menu: None,
            icons: None,
            hold_width: 0.0,
            posed_hover,
        },
    )
}

pub fn page(cx: &ViewCx) -> Element<Msg> {
    let rows = sample_rows();
    let table = sample_table(cx, "gallery-table", &rows, (false, false), None);
    let locked_table = sample_table(cx, "gallery-table-locked", &rows, (true, true), None);
    let hovered_table = sample_table(cx, "gallery-table-hovered", &rows, (false, false), Some(HOVERED_ROW));
    let frame = |key: &str, suffix: &str, ok: Element<Msg>| {
        dialog_box_suffixed(
            "Delete items",
            (FRAME_SIZE.0, Some(FRAME_SIZE.1)),
            vec![text(
                format!("{key}-text"),
                "Are you sure you want to delete the selected items?",
                typography::BODY,
                color::ON_SURFACE,
            )],
            Some(ok),
            suffix,
        )
    };
    let enabled_frame = frame("gallery-frame", "", accent_button("gallery-frame-ok", "OK", Msg::Idle));
    let disabled_frame = frame(
        "gallery-frame-disabled",
        "-disabled",
        accent_button_disabled("gallery-frame-disabled-ok", "OK"),
    );
    flow(
        "tables-page",
        FlexDirection::Column,
        ROW_GAP,
        vec![
            named(
                "gallery-table-sample",
                "table",
                sized("gallery-table-box", TABLE_SIZE, table),
            ),
            named(
                "gallery-table-locked-sample",
                "table, locked, descending",
                sized("gallery-table-locked-box", TABLE_SIZE, locked_table),
            ),
            named(
                "gallery-table-hovered-sample",
                "table, hovered row",
                sized("gallery-table-hovered-box", TABLE_SIZE, hovered_table),
            ),
            named(
                "gallery-frame-sample",
                "dialog frame",
                sized("gallery-frame-box", FRAME_SIZE, enabled_frame),
            ),
            named(
                "gallery-frame-disabled-sample",
                "dialog frame, OK disabled",
                sized("gallery-frame-disabled-box", FRAME_SIZE, disabled_frame),
            ),
        ],
    )
    .layout(LayoutStyle {
        direction: FlexDirection::Column,
        gap: ROW_GAP,
        align_items: zelazo::ir::Align::Start,
        shrink: 0.0,
        ..LayoutStyle::default()
    })
}
