//! The widget gallery (`--gallery`): every base widget of the application beside itself in every state, so each form
//! can be looked at and tested. Hovered, pressed and focused are painted statically (`shown_as`), nothing here reacts.

use zelazo::{
    app::{Element, ViewCx},
    ir::{
        Align, Dimension, Edges, FlexDirection, LayoutStyle, Overflow, Shown, Size, Token,
        tokens::{color, radius, typography},
    },
    widgets::{ElementExt, FieldLook, text_area, text_input},
};

use crate::{
    Msg,
    data::Tool,
    gallery_tables,
    left_panel::tool_tab_sized,
    scan::Stage,
    widgets::{
        combo::{self, Combo},
        controls::{
            ICON, accent_button, button, button_in, checkbox_in, dialog_button, dimmed_when_pressed, field_look, fixed,
            focus_line, framed_icon_button, help_icon, style, text, tinted, tinted_mask, with_clear_button,
        },
        icons::{Icon, Tint},
        menu::{self, item},
        slider::slider_enabled,
        tokens,
    },
};

pub(crate) const NAME_WIDTH: f32 = 170.0;
const CELL_WIDTH: f32 = 150.0;
pub(crate) const ROW_GAP: f32 = 8.0;
const SLIDER_VALUE: f32 = 40.0;
/// The gallery focuses the slider with the right arrow, one step of 1.
const FOCUSED_SLIDER_VALUE: f32 = SLIDER_VALUE + 1.0;
/// The button is as wide as its label and the cell clips it, so the cell shows no right border.
const LONG_ITEM_WIDTH: f32 = 282.0;
const LONG_TEXT: &str = "A rather long button label that does not fit";
const ICON_SIZE: f32 = 26.0;

pub const PAGES: [&str; 6] = [
    "Buttons",
    "Inputs",
    "Tabs and menus",
    "Icons",
    "Text and scroll",
    "Tables",
];

#[derive(Clone, Copy, PartialEq, Eq)]
enum Look {
    Rest,
    Hovered,
    Pressed,
    Focused,
    Disabled,
}

impl Look {
    const ALL: [Self; 5] = [Self::Rest, Self::Hovered, Self::Pressed, Self::Focused, Self::Disabled];

    const fn name(self) -> &'static str {
        match self {
            Self::Rest => "rest",
            Self::Hovered => "hovered",
            Self::Pressed => "pressed",
            Self::Focused => "focused",
            Self::Disabled => "disabled",
        }
    }

    fn pose(self, element: Element<Msg>) -> Element<Msg> {
        match self {
            Self::Rest | Self::Disabled => element,
            Self::Hovered => element.shown_as(Shown::Hovered),
            Self::Pressed => element.shown_as(Shown::Pressed),
            Self::Focused => element.shown_as(Shown::Focused),
        }
    }
}

/// These cannot be focused, so the gallery shows them at rest in the focused column.
const UNFOCUSABLE_ROWS: [&str; 9] = [
    "tool, plain",
    "tool, chosen",
    "tool, results",
    "tool, done unseen",
    "tool, scanning",
    "menu item",
    "menu item long",
    "help icon",
    "framed icon",
];
/// The slider takes its pressed look while it has the focus.
const FOCUS_LOOKS_PRESSED_ROWS: [&str; 1] = ["slider"];
const FOOTER_ROWS: [&str; 2] = ["dialog button", "dialog, icon"];
const DIALOG_ROWS: [&str; 4] = ["combo box", "slider", "menu item", "menu item long"];
const TAB_SIZE: (f32, f32) = (CELL_WIDTH, 30.0);
const FIELD_HEIGHT: f32 = 32.0;
const TEXT_AREA_HEIGHT: f32 = 70.0;
const FIELD_PADDING: f32 = 12.0;
const SCROLLER_OFFSET: f32 = 2.0;
const SAMPLE_LINE: f32 = 17.0;
const HEADER_LINE: f32 = 19.0;
const PRIMARY_HEIGHT: f32 = 32.0;
const HEAD_EXTRA_HEIGHT: f32 = 1.0;
const CHECKBOX_LABEL_GAP: f32 = 12.0;

type Make = fn(&ViewCx, &str, Look) -> Element<Msg>;

pub(crate) fn label(key: &str, content: &str) -> Element<Msg> {
    text(key, content, typography::BODY, tokens::GALLERY_LABEL)
}

pub(crate) fn cell(key: String, width: f32, content: Element<Msg>) -> Element<Msg> {
    Element::container(key)
        .layout(LayoutStyle {
            size: Size {
                width: Dimension::Px(width),
                height: Dimension::Auto,
            },
            overflow_x: Overflow::Clip,
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .child(content)
}

/// A cell on the colour of a dialog, where the dialog buttons are meant to be seen.
fn dialog_cell(key: String, width: f32, content: Element<Msg>) -> Element<Msg> {
    cell(key, width, content).style(style(Some(tokens::DIALOG_BODY), None, None))
}

/// A cell on the footer of a dialog, where its buttons are.
fn footer_cell(key: String, width: f32, content: Element<Msg>) -> Element<Msg> {
    cell(key, width, content).style(style(Some(tokens::DIALOG_FOOTER), None, None))
}

pub(crate) fn flow(key: &str, direction: FlexDirection, gap: f32, children: Vec<Element<Msg>>) -> Element<Msg> {
    Element::container(key.to_owned())
        .layout(LayoutStyle {
            direction,
            gap,
            align_items: Align::Center,
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .with_children(children)
}

/// The header labels are a pixel taller than the default.
fn taller_head(head: Element<Msg>, gap: f32) -> Element<Msg> {
    head.layout(LayoutStyle {
        padding: Edges {
            top: HEAD_EXTRA_HEIGHT,
            ..Edges::default()
        },
        align_items: Align::Center,
        gap,
        shrink: 0.0,
        ..LayoutStyle::default()
    })
}

/// A table of widgets: a row per kind, a column per look.
fn matrix(cx: &ViewCx, id: &str, rows: &[(&str, Make)]) -> Element<Msg> {
    let heads = Look::ALL.iter().map(|look| {
        cell(
            format!("{id}-head-{}", look.name()),
            CELL_WIDTH,
            label(&format!("{id}-h-{}", look.name()), look.name()),
        )
    });
    let head = flow(
        &format!("{id}-heads"),
        FlexDirection::Row,
        ROW_GAP,
        std::iter::once(cell(
            format!("{id}-corner"),
            NAME_WIDTH,
            label(&format!("{id}-corner-text"), ""),
        ))
        .chain(heads)
        .collect(),
    );
    let head = taller_head(head, ROW_GAP);
    let body = rows.iter().map(|(title, make)| {
        let name = &title.replace([' ', ','], "_");
        let cells = Look::ALL.iter().map(|look| {
            let key = format!("{id}-{name}-{}", look.name());
            let make_cell = if FOOTER_ROWS.contains(title) {
                footer_cell
            } else if DIALOG_ROWS.contains(title) {
                dialog_cell
            } else {
                cell
            };
            let content = make(cx, &key, *look);
            let content = if *look == Look::Focused && UNFOCUSABLE_ROWS.contains(title) {
                content
            } else if *look == Look::Focused && FOCUS_LOOKS_PRESSED_ROWS.contains(title) {
                Look::Pressed.pose(content)
            } else {
                look.pose(content)
            };
            make_cell(format!("{key}-cell"), CELL_WIDTH, content)
        });
        flow(
            &format!("{id}-{name}-row"),
            FlexDirection::Row,
            ROW_GAP,
            std::iter::once(cell(
                format!("{id}-{name}-name"),
                NAME_WIDTH,
                label(&format!("{id}-{name}-label"), title),
            ))
            .chain(cells)
            .collect(),
        )
    });
    flow(
        id,
        FlexDirection::Column,
        ROW_GAP,
        std::iter::once(head).chain(body).collect(),
    )
    .layout(LayoutStyle {
        direction: FlexDirection::Column,
        gap: ROW_GAP,
        align_items: Align::Start,
        shrink: 0.0,
        ..LayoutStyle::default()
    })
}

fn enabled(look: Look) -> bool {
    look != Look::Disabled
}

fn buttons(cx: &ViewCx) -> Element<Msg> {
    let rows: &[(&str, Make)] = &[
        ("text", |_, key, look| {
            button(key, None, "Button", enabled(look), Msg::Idle)
        }),
        ("icon and text", |_, key, look| {
            button(key, Some(Icon::Search), "Scan", enabled(look), Msg::Idle)
        }),
        ("icon only", |_, key, look| {
            button(key, Some(Icon::Settings), "", enabled(look), Msg::Idle).layout(LayoutStyle {
                size: fixed(44.0, 32.0),
                align_items: Align::Center,
                justify: zelazo::ir::Justify::Center,
                shrink: 0.0,
                ..LayoutStyle::default()
            })
        }),
        ("long text", |_, key, look| {
            button(key, Some(Icon::Delete), LONG_TEXT, enabled(look), Msg::Idle)
        }),
        ("checked", |_, key, look| {
            button_in(key, Some(Icon::Select), "Checked", (enabled(look), true), Msg::Idle)
        }),
        ("unchecked", |_, key, look| {
            button_in(key, Some(Icon::Select), "Unchecked", (enabled(look), false), Msg::Idle)
        }),
        ("dialog button", |_, key, look| {
            dialog_button(key, None, "Cancel", enabled(look), Msg::Idle)
        }),
        ("dialog, icon", |_, key, look| {
            dialog_button(key, Some(Icon::Save), "Save", enabled(look), Msg::Idle)
        }),
        ("accent button", |_, key, look| {
            if enabled(look) {
                accent_button(key, "Primary", Msg::Idle)
            } else {
                button_in(key, None, "Primary", (false, true), Msg::Idle).layout(LayoutStyle {
                    padding: Edges::symmetric(0.0, FIELD_PADDING),
                    size: Size {
                        width: Dimension::Auto,
                        height: Dimension::Px(PRIMARY_HEIGHT),
                    },
                    align_items: Align::Center,
                    justify: zelazo::ir::Justify::Center,
                    shrink: 0.0,
                    ..LayoutStyle::default()
                })
            }
        }),
        ("help icon", |_, key, _| help_icon(key, 26.0, Msg::Idle)),
        ("framed icon", |_, key, _| {
            framed_icon_button(key, Icon::Subsettings, 26.0, Msg::Idle)
        }),
    ];
    matrix(cx, "buttons", rows)
}

fn gallery_fill(look: Look) -> &'static str {
    if enabled(look) {
        tokens::GALLERY_FIELD
    } else {
        tokens::GALLERY_FIELD_DISABLED
    }
}

fn gallery_border(look: Look) -> &'static str {
    if enabled(look) {
        tokens::FIELD_BORDER
    } else {
        tokens::GALLERY_FIELD_BORDER_DISABLED
    }
}

fn field(cx: &ViewCx, key: &str, look: Look, content: &str) -> Element<Msg> {
    let input = text_input(cx, key, "Field", content.to_owned())
        .placeholder("type here")
        .look(FieldLook {
            height: FIELD_HEIGHT,
            ..field_look(enabled(look))
        })
        .disabled(!enabled(look))
        .build()
        .on_input(|_| Msg::Idle)
        .style(style(
            Some(gallery_fill(look)),
            Some(gallery_border(look)),
            Some(radius::SM),
        ))
        .layout(LayoutStyle {
            padding: Edges::symmetric(0.0, FIELD_PADDING),
            align_items: Align::Center,
            size: fixed(CELL_WIDTH, FIELD_HEIGHT),
            shrink: 0.0,
            ..LayoutStyle::default()
        });
    let forced = underlined(look);
    let input = with_clear_button(
        cx,
        key,
        (forced, !content.is_empty() && enabled(look)),
        Msg::Idle,
        input,
    );
    focus_line(cx, key, forced, input)
}

const fn underlined(look: Look) -> bool {
    matches!(look, Look::Pressed | Look::Focused)
}

fn labelled_checkbox(key: &str, look: Look, checked: bool) -> Element<Msg> {
    let color = if enabled(look) {
        color::ON_SURFACE
    } else {
        tokens::TEXT_DISABLED
    };
    Element::container(format!("{key}-row"))
        .layout(LayoutStyle {
            gap: CHECKBOX_LABEL_GAP,
            align_items: Align::Center,
            ..LayoutStyle::default()
        })
        .child(checkbox_in(key, "Option", (enabled(look), checked), Msg::Idle))
        .child(dimmed_when_pressed(
            format!("{key}-label"),
            "Option",
            typography::BODY,
            color,
        ))
}

fn combo_box(key: &str, look: Look) -> Element<Msg> {
    Combo {
        key,
        values: &["First", "Second", "Third"],
        chosen: 1,
        open: false,
        height: combo::HEIGHT,
        disabled: !enabled(look),
    }
    .view(Msg::Idle, Msg::Idle, |_| Msg::Idle)
}

fn inputs(cx: &ViewCx) -> Element<Msg> {
    let rows: &[(&str, Make)] = &[
        ("checkbox", |_, key, look| labelled_checkbox(key, look, false)),
        ("checkbox on", |_, key, look| labelled_checkbox(key, look, true)),
        ("combo box", |_, key, look| combo_box(key, look)),
        ("slider", |_, key, look| {
            let value = if look == Look::Focused {
                FOCUSED_SLIDER_VALUE
            } else {
                SLIDER_VALUE
            };
            slider_enabled(key, "Level", value, (0.0, 100.0), enabled(look), |_| Msg::Idle)
        }),
        ("text field", |cx, key, look| field(cx, key, look, "Some text")),
        ("text field empty", |cx, key, look| field(cx, key, look, "")),
        ("text area", |cx, key, look| {
            let area = text_area(cx, key, "Notes", "Two lines\nof text".to_owned())
                .look(FieldLook {
                    padding: Edges::all(FIELD_PADDING),
                    height: TEXT_AREA_HEIGHT,
                    typography: Token::new(tokens::AREA_TEXT),
                    ..field_look(enabled(look))
                })
                .disabled(!enabled(look))
                .build()
                .on_input(|_| Msg::Idle)
                .style(style(
                    Some(gallery_fill(look)),
                    Some(gallery_border(look)),
                    Some(radius::SM),
                ))
                .layout(LayoutStyle {
                    padding: Edges::all(FIELD_PADDING),
                    size: fixed(CELL_WIDTH, TEXT_AREA_HEIGHT),
                    shrink: 0.0,
                    ..LayoutStyle::default()
                });
            focus_line(cx, key, underlined(look), area)
        }),
    ];
    matrix(cx, "inputs", rows)
}

fn stage() -> Stage {
    Stage {
        label: "Checking".to_owned(),
        current_percent: Some(40),
        current_size_percent: None,
        all_percent: 40,
        index: 1,
        count: 3,
        indeterminate: false,
    }
}

fn tabs_and_menus(cx: &ViewCx) -> Element<Msg> {
    let rows: &[(&str, Make)] = &[
        ("tool, plain", |_, key, _| {
            tool_tab_sized(key, Tool::BigFiles, (false, false, false), None, TAB_SIZE)
        }),
        ("tool, chosen", |_, key, _| {
            tool_tab_sized(key, Tool::BigFiles, (true, false, true), None, TAB_SIZE)
        }),
        ("tool, results", |_, key, _| {
            tool_tab_sized(key, Tool::BigFiles, (false, false, true), None, TAB_SIZE)
        }),
        ("tool, done unseen", |_, key, _| {
            tool_tab_sized(key, Tool::BigFiles, (false, true, true), None, TAB_SIZE)
        }),
        ("tool, scanning", |_, key, _| {
            tool_tab_sized(key, Tool::BigFiles, (false, false, false), Some(&stage()), TAB_SIZE)
        }),
        ("menu item", |_, key, _| {
            item(key.to_owned(), "Select all", CELL_WIDTH, Msg::Idle)
        }),
        ("menu item long", |_, key, _| {
            item(key.to_owned(), LONG_TEXT, LONG_ITEM_WIDTH, Msg::Idle)
        }),
    ];
    let menus = Element::container("menus")
        .layout(LayoutStyle {
            size: Size {
                width: Dimension::Px(480.0),
                height: Dimension::Px(150.0),
            },
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .child(menu::menu(
            "gallery-menu",
            (0.0, 0.0),
            180.0,
            2.0,
            vec![
                item("gallery-menu-0".to_owned(), "Select all", 180.0, Msg::Idle),
                item("gallery-menu-1".to_owned(), "Select none", 180.0, Msg::Idle),
                item("gallery-menu-2".to_owned(), "Invert selection", 180.0, Msg::Idle),
            ],
            Msg::Idle,
        ))
        .child(menu::context_menu(
            "gallery-context",
            "Context",
            (220.0, 0.0),
            230.0,
            vec![
                vec![menu::context_item(
                    "gallery-context-0".to_owned(),
                    "Open file",
                    230.0,
                    false,
                    Msg::Idle,
                )],
                vec![
                    menu::context_item("gallery-context-1".to_owned(), "Open folder", 230.0, false, Msg::Idle),
                    menu::context_item("gallery-context-2".to_owned(), "Delete", 230.0, true, Msg::Idle),
                ],
            ],
            Msg::Idle,
        ));
    flow(
        "tabs-page",
        FlexDirection::Column,
        ROW_GAP,
        vec![matrix(cx, "tabs", rows), menus],
    )
    .layout(LayoutStyle {
        direction: FlexDirection::Column,
        gap: ROW_GAP,
        align_items: Align::Start,
        ..LayoutStyle::default()
    })
}

const TINTS: [(Tint, &str); 5] = [
    (Tint::Plain, "plain"),
    (Tint::Muted, "muted"),
    (Tint::Dim, "dim"),
    (Tint::OnAccent, "on accent"),
    (Tint::Done, "done"),
];

fn icons() -> Element<Msg> {
    let heads = TINTS.iter().map(|(_, name)| {
        cell(
            format!("icons-head-{name}"),
            90.0,
            label(&format!("icons-h-{name}"), name),
        )
    });
    let head = flow(
        "icons-heads",
        FlexDirection::Row,
        ROW_GAP / 2.0,
        std::iter::once(cell("icons-corner".to_owned(), 150.0, label("icons-corner-text", "")))
            .chain(heads)
            .collect(),
    );
    let head = taller_head(head, ROW_GAP / 2.0);
    let rows = Icon::ALL.iter().filter(|icon| icon.is_monochrome()).map(|icon| {
        let name = icon.as_str();
        let cells = TINTS.iter().map(|(tint, tint_name)| {
            let key = format!("icons-{name}-{tint_name}");
            let backdrop = if *tint == Tint::OnAccent {
                color::ACCENT
            } else {
                tokens::POPUP
            };
            cell(
                format!("{key}-cell"),
                90.0,
                Element::container(format!("{key}-box"))
                    .layout(LayoutStyle {
                        size: Size {
                            width: Dimension::Px(ICON_SIZE + 6.0),
                            height: Dimension::Px(ICON_SIZE + 6.0),
                        },
                        align_items: Align::Center,
                        justify: zelazo::ir::Justify::Center,
                        ..LayoutStyle::default()
                    })
                    .style(style(Some(backdrop), None, Some(tokens::GALLERY_ICON_BOX_RADIUS)))
                    .child(tinted_mask(key, *icon, *tint, ICON)),
            )
        });
        flow(
            &format!("icons-{name}-row"),
            FlexDirection::Row,
            ROW_GAP / 2.0,
            std::iter::once(cell(
                format!("icons-{name}-name"),
                150.0,
                label(&format!("icons-{name}-label"), name),
            ))
            .chain(cells)
            .collect(),
        )
    });
    let colored = Icon::ALL
        .iter()
        .filter(|icon| !icon.is_monochrome())
        .map(|icon| tinted(format!("icons-color-{}", icon.as_str()), *icon, Tint::Plain, 28.0));
    let colored = flow("icons-colored", FlexDirection::Row, ROW_GAP, colored.collect());

    Element::container("icons-columns")
        .layout(LayoutStyle {
            direction: FlexDirection::Column,
            gap: 4.0,
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .child(head)
        .with_children(rows)
        .child(colored)
}

fn text_and_scroll() -> Element<Msg> {
    let samples = [
        ("body", typography::BODY, color::ON_SURFACE),
        ("body muted", typography::BODY, color::ON_SURFACE_MUTED),
        ("body hint (disabled label)", typography::BODY, tokens::HINT),
        ("bold", tokens::BOLD, color::ON_SURFACE),
        ("small", tokens::SMALL, color::ON_SURFACE),
        ("header", tokens::HEADER, color::ON_SURFACE),
    ];
    let lines = samples.iter().enumerate().map(|(index, (name, typography, color))| {
        let height = if *typography == tokens::HEADER {
            HEADER_LINE
        } else {
            SAMPLE_LINE
        };
        Element::container(format!("sample-{index}-line"))
            .layout(LayoutStyle {
                size: Size {
                    width: Dimension::Auto,
                    height: Dimension::Px(height),
                },
                align_items: Align::Center,
                shrink: 0.0,
                ..LayoutStyle::default()
            })
            .child(text(format!("sample-{index}"), *name, typography, color))
    });
    let rows = (0..30).map(|index| {
        Element::container(format!("scroll-row-{index}"))
            .layout(LayoutStyle {
                size: Size {
                    width: Dimension::Auto,
                    height: Dimension::Px(24.0),
                },
                shrink: 0.0,
                padding: Edges::symmetric(0.0, 8.0),
                align_items: Align::Center,
                ..LayoutStyle::default()
            })
            .style(style(
                Some(if index % 2 == 0 { tokens::ROW } else { tokens::ROW_ZEBRA }),
                None,
                None,
            ))
            .child(text(
                format!("scroll-row-{index}-text"),
                format!("Scrolled row {index}"),
                typography::BODY,
                color::ON_SURFACE,
            ))
    });
    let scroller = Element::container("scroller")
        .layout(LayoutStyle {
            direction: FlexDirection::Column,
            size: Size {
                width: Dimension::Px(320.0),
                height: Dimension::Px(220.0),
            },
            overflow_y: Overflow::Scroll,
            margin: Edges {
                top: SCROLLER_OFFSET,
                ..Edges::default()
            },
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .style(style(Some(tokens::POPUP), None, Some(radius::SM)))
        .with_children(rows);
    Element::container("text-page")
        .layout(LayoutStyle {
            direction: FlexDirection::Column,
            gap: ROW_GAP + 1.0,
            padding: Edges {
                top: HEAD_EXTRA_HEIGHT,
                ..Edges::default()
            },
            ..LayoutStyle::default()
        })
        .with_children(lines)
        .child(scroller)
}

pub fn view(cx: &ViewCx, page: usize) -> Element<Msg> {
    let tabs = PAGES.iter().enumerate().map(|(index, name)| {
        button_in(
            &format!("gallery-page-{index}"),
            None,
            name,
            (true, index == page),
            Msg::GalleryPage(index),
        )
    });
    let tabs = flow("gallery-tabs", FlexDirection::Row, ROW_GAP, tabs.collect());
    let content = match page {
        0 => buttons(cx),
        1 => inputs(cx),
        2 => tabs_and_menus(cx),
        3 => icons(),
        4 => text_and_scroll(),
        _ => gallery_tables::page(cx),
    };
    Element::container("window")
        .layout(LayoutStyle {
            direction: FlexDirection::Column,
            gap: 12.0,
            padding: Edges::all(12.0),
            align_items: Align::Start,
            size: Size {
                width: Dimension::Percent(100.0),
                height: Dimension::Percent(100.0),
            },
            overflow_y: Overflow::ScrollHidden,
            ..LayoutStyle::default()
        })
        .child(tabs)
        .child(content)
}
