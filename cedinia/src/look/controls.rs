//! The small pieces of the results screens: the buttons of the action bar, its count chip, the round check of a row and
//! the progress strip.

use zelazo::{
    app::Element,
    ir::{
        Align, CheckState, Cursor, Dimension, Edges, FlexDirection, Justify, LayoutStyle, Role, Size, State, Style,
        Token,
        tokens::{color, radius},
    },
};

use super::{
    fonts,
    widgets::{filled, fixed, line, paragraph},
};

pub const INDETERMINATE: &str = "...";
const BUTTON_HEIGHT: f32 = 36.0;
const BUTTON_PADDING: f32 = 16.0;
/// Vertical room of a stretched button, whose label may wrap onto several lines.
const STRETCH_PADDING: f32 = 6.0;
const CHIP_HEIGHT: f32 = 24.0;
const CHIP_PADDING: f32 = 8.0;
const CHECK: f32 = 24.0;
const CHECK_RING: f32 = 2.0;
const PROGRESS_HEIGHT: f32 = 52.0;
const PROGRESS_TRACK: f32 = 4.0;
const BAR_PADDING: f32 = 12.0;
const BAR_PADDING_Y: f32 = 8.0;

/// A button of the action bar: text on a colored background, 36 high.
pub fn touch_button<Msg: Clone + Send + Sync + 'static>(
    key: &str,
    label: &str,
    fill: &'static str,
    tint: &'static str,
    msg: Msg,
) -> Element<Msg> {
    sized_button(key, label, fill, tint, BUTTON_HEIGHT, false, msg)
}

/// A button of `height`, sharing the width of its row with its like when `stretch`.
pub fn sized_button<Msg: Clone + Send + Sync + 'static>(
    key: &str,
    label: &str,
    fill: &'static str,
    tint: &'static str,
    height: f32,
    stretch: bool,
    msg: Msg,
) -> Element<Msg> {
    Element::new(key, Role::Button)
        .named(label.to_owned())
        .layout(LayoutStyle {
            direction: FlexDirection::Row,
            align_items: Align::Center,
            justify: Justify::Center,
            padding: Edges::symmetric(if stretch { STRETCH_PADDING } else { 0.0 }, BUTTON_PADDING),
            size: Size {
                width: if stretch {
                    Dimension::Percent(100.0)
                } else {
                    Dimension::Auto
                },
                height: if stretch {
                    Dimension::Auto
                } else {
                    Dimension::Px(height)
                },
            },
            min_size: Size {
                width: Dimension::Px(0.0),
                height: if stretch {
                    Dimension::Px(height)
                } else {
                    Dimension::Auto
                },
            },
            grow: 0.0,
            shrink: if stretch { 1.0 } else { 0.0 },
            ..LayoutStyle::default()
        })
        .style(Style {
            fill: Some(Token::new(fill)),
            radius: Some(Token::new(super::tokens::RADIUS_BUTTON)),
            effects: zelazo::ir::Effects {
                motion: Some(Token::new(super::tokens::MOTION_120)),
                ..zelazo::ir::Effects::default()
            }
            .into(),
            ..Style::default()
        })
        .cursor(Cursor::Pointer)
        .on_press(msg)
        .child(label_of(key, label, tint, stretch))
}

/// The pill with a number in it.
pub fn chip<Msg>(key: &str, label: &str, fill: &'static str, tint: &'static str) -> Element<Msg> {
    Element::container(key.to_owned())
        .layout(LayoutStyle {
            direction: FlexDirection::Row,
            align_items: Align::Center,
            justify: Justify::Center,
            padding: Edges::symmetric(0.0, CHIP_PADDING),
            size: Size {
                width: Dimension::Auto,
                height: Dimension::Px(CHIP_HEIGHT),
            },
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .style(Style {
            fill: Some(Token::new(fill)),
            radius: Some(Token::new(radius::FULL)),
            ..Style::default()
        })
        .child(line(format!("{key}-text"), label, fonts::CAPTION_BOLD, tint))
}

/// The strip under the top bar while a scan runs: what is done and how far, with a thin track.
pub fn progress_strip<Msg>(key: &str, label: &str, percent: Option<u32>) -> Element<Msg> {
    let track = Element::container(format!("{key}-bar"))
        .layout(LayoutStyle {
            size: Size {
                width: Dimension::Percent(100.0),
                height: Dimension::Px(PROGRESS_TRACK),
            },
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .style(Style {
            fill: Some(Token::new(color::SURFACE_VARIANT)),
            radius: Some(Token::new(radius::SM)),
            ..Style::default()
        })
        .child(
            Element::container(format!("{key}-fill"))
                .layout(LayoutStyle {
                    size: Size {
                        width: Dimension::Percent(percent.map_or(100.0, |percent| percent.min(100) as f32)),
                        height: Dimension::Percent(100.0),
                    },
                    ..LayoutStyle::default()
                })
                .style(Style {
                    fill: Some(Token::new(if percent.is_some() {
                        color::ACCENT
                    } else {
                        super::tokens::ACCENT_35
                    })),
                    radius: Some(Token::new(radius::SM)),
                    ..Style::default()
                }),
        );
    Element::container(key.to_owned())
        .layout(LayoutStyle {
            direction: FlexDirection::Column,
            gap: 4.0,
            padding: Edges::symmetric(6.0, 16.0),
            size: Size {
                width: Dimension::Auto,
                height: Dimension::Px(PROGRESS_HEIGHT),
            },
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .style(Style {
            fill: Some(Token::new(color::SURFACE)),
            border: Some(Token::new(super::tokens::DIVIDER)),
            ..Style::default()
        })
        .child(
            Element::container(format!("{key}-line"))
                .layout(LayoutStyle {
                    direction: FlexDirection::Row,
                    justify: Justify::SpaceBetween,
                    ..LayoutStyle::default()
                })
                .child(line(
                    format!("{key}-stage"),
                    label,
                    fonts::BODY,
                    color::ON_SURFACE_MUTED,
                ))
                .child(match percent {
                    Some(percent) => line(
                        format!("{key}-percent"),
                        format!("{percent}%"),
                        fonts::BODY_BOLD,
                        super::tokens::ACCENT_LIGHT,
                    ),
                    None => line(
                        format!("{key}-percent"),
                        INDETERMINATE.to_owned(),
                        fonts::BODY_BOLD,
                        super::tokens::TEXT_DISABLED,
                    ),
                }),
        )
        .child(track)
}

/// The bar of the action buttons of a results list: 52 high, on the elevated color, a line around it.
pub fn action_bar<Msg>(key: &str, children: impl IntoIterator<Item = Element<Msg>>) -> Element<Msg> {
    Element::container(key.to_owned())
        .layout(LayoutStyle {
            direction: FlexDirection::Row,
            align_items: Align::Center,
            gap: 8.0,
            padding: Edges::symmetric(BAR_PADDING_Y, BAR_PADDING),
            size: Size {
                width: Dimension::Auto,
                height: Dimension::Px(52.0),
            },
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .style(Style {
            fill: Some(Token::new(color::SURFACE_VARIANT)),
            border: Some(Token::new(super::tokens::DIVIDER)),
            ..Style::default()
        })
        .with_children(children)
}

/// The round check of a row: a ring in the border color, filled with the accent when checked. `row_fill` is the color
/// of the row behind it, which the inside of the ring takes.
pub fn round_check<Msg: Clone + Send + Sync + 'static>(
    key: &str,
    checked: bool,
    row_fill: &'static str,
    msg: Msg,
) -> Element<Msg> {
    let (ring, inside) = if checked {
        (color::ACCENT, color::ACCENT)
    } else {
        (color::BORDER, row_fill)
    };
    Element::new(key, Role::Checkbox)
        .named("Selected".to_owned())
        .state(State {
            checked: Some(if checked { CheckState::On } else { CheckState::Off }),
            ..State::default()
        })
        .layout(LayoutStyle {
            size: fixed(CHECK, CHECK),
            shrink: 0.0,
            align_items: Align::Center,
            justify: Justify::Center,
            ..LayoutStyle::default()
        })
        .style(Style {
            fill: Some(Token::new(ring)),
            radius: Some(Token::new(radius::FULL)),
            ..Style::default()
        })
        .cursor(Cursor::Pointer)
        .on_press(msg)
        .child(
            Element::container(format!("{key}-inside"))
                .layout(LayoutStyle {
                    size: fixed(CHECK - 2.0 * CHECK_RING, CHECK - 2.0 * CHECK_RING),
                    ..LayoutStyle::default()
                })
                .style(Style {
                    fill: Some(Token::new(inside)),
                    radius: Some(Token::new(radius::FULL)),
                    ..Style::default()
                }),
        )
}

/// A thin bar down the left edge of a row.
pub fn edge_bar<Msg>(key: String, tint: &'static str) -> Element<Msg> {
    Element::container(key)
        .layout(LayoutStyle {
            position: zelazo::ir::Position::Absolute,
            inset: Edges {
                top: Some(0.0),
                left: Some(0.0),
                right: None,
                bottom: Some(0.0),
            },
            size: Size {
                width: Dimension::Px(4.0),
                height: Dimension::Auto,
            },
            ..LayoutStyle::default()
        })
        .style(filled(tint))
}

/// A stretched button shares the width with its neighbours, so a long (translated) label wraps instead of leaving it.
fn label_of<Msg>(key: &str, label: &str, tint: &'static str, wrap: bool) -> Element<Msg> {
    let key = format!("{key}-label");
    if wrap {
        paragraph(&key, label, fonts::TITLE_BOLD, tint).layout(LayoutStyle {
            grow: 1.0,
            min_size: Size {
                width: Dimension::Px(0.0),
                height: Dimension::Auto,
            },
            ..LayoutStyle::default()
        })
    } else {
        line(key, label, fonts::TITLE_BOLD, tint)
    }
}
