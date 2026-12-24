//! The popup with the licenses of the dependencies, over the content between the bars.

use zelazo::{
    app::Element,
    ir::{
        Align, Dimension, Edges, FlexDirection, Layer, LayoutStyle, Overflow, Position, Size, Style, Token,
        tokens::color,
    },
};

use crate::{
    Msg,
    i18n::{ids, tr},
    keys,
    look::{self, Icon, circle_icon, fonts, line, tokens},
};

const LICENSES: &str = include_str!("../../THIRD_PARTY_LICENSES.txt");
const MARGIN_SIDE: f32 = 16.0;
const MARGIN_VERTICAL: f32 = 32.0;
const TITLE_HEIGHT: f32 = 52.0;
const TEXT_PADDING: f32 = 12.0;
const PARAGRAPH_GAP: f32 = 13.0;
const CLOSE: f32 = 36.0;
const CLOSE_ICON: f32 = 16.0;

fn title_bar() -> Element<Msg> {
    Element::container("licenses-title")
        .layout(LayoutStyle {
            direction: FlexDirection::Row,
            align_items: Align::Center,
            gap: 8.0,
            padding: Edges {
                top: 0.0,
                right: 8.0,
                bottom: 0.0,
                left: 16.0,
            },
            size: Size {
                width: Dimension::Auto,
                height: Dimension::Px(TITLE_HEIGHT),
            },
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .child(
            line(
                "licenses-name".to_owned(),
                tr(ids::LICENSES_POPUP_TITLE),
                fonts::LABEL_LG_BOLD,
                tokens::ACCENT_LIGHT,
            )
            .layout(LayoutStyle {
                grow: 1.0,
                ..LayoutStyle::default()
            }),
        )
        .child(circle_icon(
            keys::LICENSES_CLOSE,
            &tr(ids::CLOSE),
            Icon::Close,
            CLOSE,
            CLOSE_ICON,
            color::ON_SURFACE_MUTED,
            Msg::Licenses(false),
        ))
}

/// The text in paragraphs, so that the layout and the scrolling work on blocks and not on one huge text.
fn text() -> Element<Msg> {
    let paragraphs = LICENSES.split("\n\n").enumerate().map(|(index, block)| {
        Element::text(format!("licenses-text-{index}"), block.trim_end().to_owned()).style(Style {
            typography: Some(Token::new(fonts::CAPTION)),
            foreground: Some(Token::new(color::ON_SURFACE_MUTED)),
            ..Style::default()
        })
    });
    Element::container(keys::LICENSES_TEXT)
        .layout(LayoutStyle {
            direction: FlexDirection::Column,
            gap: PARAGRAPH_GAP,
            padding: Edges::all(TEXT_PADDING),
            grow: 1.0,
            basis: Dimension::Px(0.0),
            min_size: Size {
                width: Dimension::Px(0.0),
                height: Dimension::Px(0.0),
            },
            overflow_y: Overflow::ScrollHidden,
            ..LayoutStyle::default()
        })
        .with_children(paragraphs)
}

pub fn licenses_popup() -> Element<Msg> {
    let card = Element::container("licenses-card")
        .layout(LayoutStyle {
            direction: FlexDirection::Column,
            grow: 1.0,
            basis: Dimension::Px(0.0),
            min_size: Size {
                width: Dimension::Px(0.0),
                height: Dimension::Px(0.0),
            },
            overflow_x: Overflow::Clip,
            overflow_y: Overflow::Clip,
            ..LayoutStyle::default()
        })
        .style(Style {
            fill: Some(Token::new(color::SURFACE)),
            radius: Some(Token::new(tokens::RADIUS_DIALOG_SMALL)),
            ..Style::default()
        })
        .child(title_bar())
        .child(super::compare::rule())
        .child(text());
    Element::container(keys::LICENSES_POPUP)
        .layer(Layer::Modal)
        .keeps_focus()
        .layout(LayoutStyle {
            position: Position::Absolute,
            inset: Edges {
                top: Some(look::BAR_HEIGHT),
                right: Some(0.0),
                bottom: Some(look::NAV_HEIGHT),
                left: Some(0.0),
            },
            direction: FlexDirection::Column,
            padding: Edges::symmetric(MARGIN_VERTICAL, MARGIN_SIDE),
            ..LayoutStyle::default()
        })
        .style(Style {
            fill: Some(Token::new(tokens::SCRIM)),
            ..Style::default()
        })
        .child(card)
}
