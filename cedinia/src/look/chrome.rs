//! What frames every screen: the bar at the top, the bar at the bottom and the scan button.

use zelazo::{
    app::{Element, ViewCx},
    ir::{
        Align, Cursor, Dimension, Edges, FlexDirection, Justify, LayoutStyle, Position, Role, Size, Style, Token,
        tokens::{color, radius},
    },
    svg::SvgSource,
};

use super::{
    fonts,
    icons::{Icon, icon},
    tokens,
    widgets::{filled, fixed, line},
};

pub const BAR_HEIGHT: f32 = 56.0;
const LOGO: f32 = 48.0;
pub const NAV_HEIGHT: f32 = 64.0;
const NAV_ICON: f32 = 35.0;
const NAV_MARK: f32 = 5.0;
const NAV_GAP: f32 = 3.0;
const NAV_LABEL_GAP: f32 = 1.0;
const NAV_PADDING_BOTTOM: f32 = 8.0;
// The text of Noto sits lower in its line than the text of the previous font: blocks of text are lifted by it.
pub(super) const FONT_LIFT: f32 = 3.0;
const FAB_SIZE: f32 = 56.0;
const FAB_ICON: f32 = 26.0;
const FAB_MARGIN: f32 = 16.0;

/// The bar at the top: the logo, the title in the light accent and a muted status line under it (empty, but its room
/// kept, when there is nothing to say).
pub fn top_bar<Msg>(cx: &ViewCx, title: &str, status: &str) -> Element<Msg> {
    let covered = cx.safe_area();
    let logo = Element::image(
        "top-logo",
        SvgSource::new("nav_logo", LOGO as u32, LOGO as u32)
            .colors()
            .to_string(),
    )
    .layout(LayoutStyle {
        size: fixed(LOGO, LOGO),
        shrink: 0.0,
        ..LayoutStyle::default()
    });
    Element::container("top-bar")
        .layout(LayoutStyle {
            direction: FlexDirection::Row,
            align_items: Align::Center,
            gap: 10.0,
            shrink: 0.0,
            padding: Edges {
                top: covered.top,
                right: covered.right + 12.0,
                bottom: 0.0,
                left: covered.left + 16.0,
            },
            size: Size {
                width: Dimension::Auto,
                height: Dimension::Px(BAR_HEIGHT + covered.top),
            },
            ..LayoutStyle::default()
        })
        .style(filled(color::SURFACE_VARIANT))
        .child(logo)
        .child(
            Element::container("top-bar-text")
                .layout(LayoutStyle {
                    direction: FlexDirection::Column,
                    gap: 2.0,
                    grow: 1.0,
                    justify: Justify::Center,
                    padding: Edges {
                        bottom: FONT_LIFT * 2.0,
                        ..Edges::default()
                    },
                    min_size: Size {
                        width: Dimension::Px(0.0),
                        height: Dimension::Auto,
                    },
                    ..LayoutStyle::default()
                })
                .child(line(
                    "top-title".to_owned(),
                    title,
                    fonts::TITLE_LG_BOLD,
                    tokens::ACCENT_LIGHT,
                ))
                .child(line(
                    "top-status".to_owned(),
                    status,
                    fonts::CAPTION,
                    color::ON_SURFACE_MUTED,
                )),
        )
}

/// One place of the bottom bar.
pub struct NavItem<Msg> {
    pub key: String,
    pub label: String,
    pub icon: Icon,
    pub active: bool,
    pub msg: Msg,
}

/// The bar at the bottom: a bar on top that is gold over the active place, an icon and a small label, a line around it all.
pub fn nav_bar<Msg: Clone + Send + Sync + 'static>(cx: &ViewCx, items: Vec<NavItem<Msg>>) -> Element<Msg> {
    let covered = cx.safe_area();
    let tabs = items.into_iter().map(|item| {
        let (tint, size) = if item.active {
            (color::ACCENT, fonts::MICRO_BOLD)
        } else {
            (tokens::NAV_INACTIVE, fonts::MICRO)
        };
        let mark = Element::container(format!("{}-mark", item.key))
            .layout(LayoutStyle {
                size: Size {
                    width: Dimension::Percent(100.0),
                    height: Dimension::Px(NAV_MARK),
                },
                shrink: 0.0,
                ..LayoutStyle::default()
            })
            .style(if item.active {
                filled(color::ACCENT)
            } else {
                Style::default()
            });
        let body = Element::container(format!("{}-body", item.key))
            .layout(LayoutStyle {
                direction: FlexDirection::Column,
                align_items: Align::Center,
                justify: Justify::Center,
                gap: NAV_LABEL_GAP,
                grow: 1.0,
                padding: Edges {
                    top: NAV_GAP,
                    right: 0.0,
                    bottom: NAV_PADDING_BOTTOM,
                    left: 0.0,
                },
                ..LayoutStyle::default()
            })
            .child(icon(format!("{}-icon", item.key), item.icon, NAV_ICON, tint))
            .child(line(format!("{}-label", item.key), item.label.clone(), size, tint));
        Element::new(item.key.clone(), Role::Button)
            .named(item.label)
            .layout(LayoutStyle {
                direction: FlexDirection::Column,
                grow: 1.0,
                size: Size {
                    width: Dimension::Auto,
                    height: Dimension::Px(NAV_HEIGHT),
                },
                ..LayoutStyle::default()
            })
            .style(Style {
                effects: zelazo::ir::Effects {
                    motion: Some(Token::new(tokens::MOTION_150)),
                    ..zelazo::ir::Effects::default()
                }
                .into(),
                ..Style::default()
            })
            .cursor(Cursor::Pointer)
            .on_press(item.msg)
            .child(mark)
            .child(body)
    });
    let bar = Element::container("nav-bar")
        .layout(LayoutStyle {
            direction: FlexDirection::Row,
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .style(Style {
            border: Some(Token::new(tokens::DIVIDER)),
            ..Style::default()
        })
        .with_children(tabs);
    // The system bar's inset is filled with the nav color but stays outside the border.
    Element::container("nav")
        .layout(LayoutStyle {
            direction: FlexDirection::Column,
            shrink: 0.0,
            padding: Edges {
                top: 0.0,
                right: covered.right,
                bottom: covered.bottom,
                left: covered.left,
            },
            ..LayoutStyle::default()
        })
        .style(Style {
            fill: Some(Token::new(tokens::NAV_BG)),
            ..Style::default()
        })
        .child(bar)
}

/// The round gold button over the content, at the bottom right.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum FabState {
    Ready,
    Busy,
    Blocked,
}

pub fn fab<Msg: Clone + Send + Sync + 'static>(
    key: &str,
    name: &str,
    glyph: Icon,
    right: f32,
    state: FabState,
    msg: Msg,
) -> Element<Msg> {
    let (fill, glyph_color) = match state {
        FabState::Ready => (color::ACCENT, color::ON_ACCENT),
        FabState::Busy => (color::WARNING, color::ON_ACCENT),
        FabState::Blocked => (tokens::TEXT_DISABLED, color::ON_ACCENT),
    };
    let button = Element::new(key, Role::Button)
        .named(name.to_owned())
        .layout(LayoutStyle {
            position: Position::Absolute,
            inset: Edges {
                top: None,
                left: None,
                right: Some(right + FAB_MARGIN),
                bottom: Some(FAB_MARGIN),
            },
            size: fixed(FAB_SIZE, FAB_SIZE),
            align_items: Align::Center,
            justify: Justify::Center,
            ..LayoutStyle::default()
        })
        .style(Style {
            fill: Some(Token::new(fill)),
            radius: Some(Token::new(radius::FULL)),
            effects: zelazo::ir::Effects {
                motion: Some(Token::new(tokens::MOTION_200)),
                ..zelazo::ir::Effects::default()
            }
            .into(),
            ..Style::default()
        })
        .child(icon(format!("{key}-icon"), glyph, FAB_ICON, glyph_color));
    if state == FabState::Blocked {
        button
    } else {
        button.cursor(Cursor::Pointer).on_press(msg)
    }
}
