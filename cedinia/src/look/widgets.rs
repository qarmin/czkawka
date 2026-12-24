use zelazo::{
    app::Element,
    ir::{
        Align, Cursor, Dimension, Edges, FlexDirection, Justify, LayoutStyle, Role, Size, Style, TextOverflow, Token,
        tokens::{color, radius, typography},
    },
};

use super::{
    chrome::FONT_LIFT,
    fonts,
    icons::{Icon, icon},
    tokens,
};

/// The least height of anything a finger presses.
pub const TOUCH: f32 = 52.0;
const CARD_TEXT_LIFT: f32 = 3.0;
const CARD_HEIGHT: f32 = 88.0;
const CARD_ICON_CIRCLE: f32 = 48.0;
const CARD_ICON: f32 = 26.0;

pub(super) fn fixed(width: f32, height: f32) -> Size<Dimension> {
    Size {
        width: Dimension::Px(width),
        height: Dimension::Px(height),
    }
}

pub(super) fn filled(token: &'static str) -> Style {
    Style {
        fill: Some(Token::new(token)),
        ..Style::default()
    }
}

/// A text on one line that ends in an ellipsis where the box is too narrow.
pub fn line<Msg>(key: String, text: impl Into<String>, size: &'static str, tint: &'static str) -> Element<Msg> {
    Element::text(key, text.into()).style(
        Style {
            typography: Some(Token::new(size)),
            foreground: Some(Token::new(tint)),
            ..Style::default()
        }
        .text_overflow(TextOverflow::Ellipsis),
    )
}

/// A text that wraps and stands in the middle of its line.
pub fn paragraph<Msg>(key: &str, text: &str, size: &'static str, tint: &'static str) -> Element<Msg> {
    Element::text(key.to_owned(), text.to_owned()).style(
        Style {
            typography: Some(Token::new(size)),
            foreground: Some(Token::new(tint)),
            ..Style::default()
        }
        .text_align(zelazo::ir::TextAlign::Center),
    )
}

/// A title and, under it, a muted line, taking the room the neighbours leave.
pub fn two_lines<Msg>(key: &str, title: &str, detail: &str) -> Element<Msg> {
    Element::container(format!("{key}-text"))
        .layout(LayoutStyle {
            direction: FlexDirection::Column,
            gap: 3.0,
            grow: 1.0,
            min_size: Size {
                width: Dimension::Px(0.0),
                height: Dimension::Auto,
            },
            ..LayoutStyle::default()
        })
        .child(line(format!("{key}-title"), title, typography::BODY, color::ON_SURFACE))
        .child(line(
            format!("{key}-detail"),
            detail,
            typography::CAPTION,
            color::ON_SURFACE_MUTED,
        ))
}

/// A tool of the home screen: a round colored icon, the name, a line about it and a chevron.
pub fn tool_card<Msg: Clone + Send + Sync + 'static>(
    key: &str,
    (icon_name, tint, circle): (Icon, &'static str, &'static str),
    title: &str,
    description: &str,
    msg: Msg,
) -> Element<Msg> {
    let badge = Element::container(format!("{key}-badge"))
        .layout(LayoutStyle {
            size: fixed(CARD_ICON_CIRCLE, CARD_ICON_CIRCLE),
            align_items: Align::Center,
            justify: Justify::Center,
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .style(Style {
            fill: Some(Token::new(circle)),
            radius: Some(Token::new(radius::FULL)),
            ..Style::default()
        })
        .child(icon(format!("{key}-icon"), icon_name, CARD_ICON, tint));
    Element::new(key, Role::Button)
        .named(title.to_owned())
        .layout(LayoutStyle {
            direction: FlexDirection::Row,
            align_items: Align::Center,
            gap: 12.0,
            padding: Edges::all(12.0),
            size: Size {
                width: Dimension::Auto,
                height: Dimension::Px(CARD_HEIGHT),
            },
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .style(Style {
            fill: Some(Token::new(tokens::CARD)),
            border: Some(Token::new(color::BORDER)),
            radius: Some(Token::new(radius::MD)),
            effects: zelazo::ir::Effects {
                motion: Some(Token::new(tokens::MOTION_120)),
                ..zelazo::ir::Effects::default()
            }
            .into(),
            ..Style::default()
        })
        .cursor(Cursor::Pointer)
        .on_press(msg)
        .child(badge)
        .child(
            Element::container(format!("{key}-text"))
                .layout(LayoutStyle {
                    direction: FlexDirection::Column,
                    justify: Justify::Center,
                    gap: 4.0 + FONT_LIFT,
                    padding: Edges {
                        bottom: CARD_TEXT_LIFT,
                        ..Edges::default()
                    },
                    grow: 0.0,
                    min_size: Size {
                        width: Dimension::Px(0.0),
                        height: Dimension::Auto,
                    },
                    ..LayoutStyle::default()
                })
                .child(line(
                    format!("{key}-title"),
                    title,
                    fonts::LABEL_LG_BOLD,
                    color::ON_SURFACE,
                ))
                .child(line(
                    format!("{key}-detail"),
                    description,
                    fonts::BODY,
                    color::ON_SURFACE_MUTED,
                )),
        )
        .child(icon(format!("{key}-chevron"), Icon::ChevronRight, 24.0, tint))
}

/// A full width row of a list that a press answers.
pub fn card_row<Msg: Clone + Send + Sync + 'static>(
    key: &str,
    name: &str,
    msg: Msg,
    children: impl IntoIterator<Item = Element<Msg>>,
) -> Element<Msg> {
    Element::new(key, Role::Button)
        .named(name.to_owned())
        .layout(LayoutStyle {
            direction: FlexDirection::Row,
            align_items: Align::Center,
            gap: 12.0,
            padding: Edges::symmetric(10.0, 14.0),
            size: Size {
                width: Dimension::Auto,
                height: Dimension::Auto,
            },
            min_size: Size {
                width: Dimension::Auto,
                height: Dimension::Px(TOUCH),
            },
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .style(Style {
            fill: Some(Token::new(tokens::CARD)),
            border: Some(Token::new(color::BORDER)),
            radius: Some(Token::new(radius::MD)),
            ..Style::default()
        })
        .cursor(Cursor::Pointer)
        .on_press(msg)
        .with_children(children)
}
