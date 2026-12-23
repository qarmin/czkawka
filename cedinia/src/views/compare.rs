//! The compare view as Cedinia draws it: a full-screen overlay with an action bar, the pictures, the mode selector and
//! a strip of the group's files.

use zelazo::{
    app::{Element, ViewCx},
    ir::{
        Align, Cursor, Dimension, Edges, FlexDirection, Justify, Layer, LayoutStyle, Position, Role, Size, Style,
        Token, tokens::color,
    },
    widgets::{SliderLook, slider},
};

use super::{
    compare_stage::stage_area,
    compare_strip::{info_panel, strip},
};
use crate::{
    Cedinia, Msg,
    compare::{Compare, Mode},
    i18n::{ids, tr},
    keys,
    look::{Icon, fonts, icon, line, tokens},
};

pub(super) const BAR_HEIGHT: f32 = 56.0;
pub(super) const MODES_HEIGHT: f32 = 48.0;
pub(super) const STRIP_HEIGHT: f32 = 118.0;
pub(super) const SLIDER_HEIGHT: f32 = 52.0;
pub(super) const INFO_HEIGHT: f32 = 76.0;
const BUTTON_WIDTH: f32 = 52.0;
const BUTTON_HEIGHT: f32 = 44.0;
const BUTTON_RADIUS: &str = "radius.md";
const BUTTON_ICON: f32 = 24.0;
const MODE_HEIGHT: f32 = 36.0;
const MODE_PADDING: f32 = 12.0;
const WARN_HEIGHT: f32 = 26.0;
const SLIDER_STEP: f64 = 0.01;
const SLIDER_PADDING: f32 = 12.0;
const SLIDER_THUMB: f32 = 20.0;
const SLIDER_TRACK: f32 = 4.0;

pub(super) fn size(width: f32, height: f32) -> Size<Dimension> {
    Size {
        width: Dimension::Px(width),
        height: Dimension::Px(height),
    }
}

pub(super) fn bar(key: &str, height: f32, fill: &'static str) -> Element<Msg> {
    Element::container(key.to_owned())
        .layout(LayoutStyle {
            direction: FlexDirection::Column,
            size: Size {
                width: Dimension::Percent(100.0),
                height: Dimension::Px(height),
            },
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .style(Style {
            fill: Some(Token::new(fill)),
            ..Style::default()
        })
}

pub(super) fn rule() -> Element<Msg> {
    Element::container("compare-rule")
        .layout(LayoutStyle {
            size: Size {
                width: Dimension::Percent(100.0),
                height: Dimension::Px(1.0),
            },
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .style(Style {
            fill: Some(Token::new(tokens::DIVIDER)),
            ..Style::default()
        })
}

struct BarButton {
    key: &'static str,
    name: &'static str,
    glyph: Icon,
    msg: Msg,
    fill: Option<&'static str>,
    tint: &'static str,
}

fn bar_button(button: BarButton) -> Element<Msg> {
    Element::new(button.key, Role::Button)
        .named(button.name)
        .layout(LayoutStyle {
            align_items: Align::Center,
            justify: Justify::Center,
            size: size(BUTTON_WIDTH, BUTTON_HEIGHT),
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .style(Style {
            fill: button.fill.map(Token::new),
            radius: Some(Token::new(BUTTON_RADIUS)),
            ..Style::default()
        })
        .cursor(Cursor::Pointer)
        .on_press(button.msg)
        .child(icon(
            format!("{}-icon", button.key),
            button.glyph,
            BUTTON_ICON,
            button.tint,
        ))
}

fn spacer(key: &str) -> Element<Msg> {
    Element::container(key.to_owned()).layout(LayoutStyle {
        grow: 1.0,
        ..LayoutStyle::default()
    })
}

fn action_bar(compare: Compare) -> Element<Msg> {
    let plain = |key, name, glyph, msg| {
        bar_button(BarButton {
            key,
            name,
            glyph,
            msg,
            fill: None,
            tint: color::ON_SURFACE_MUTED,
        })
    };
    let info = bar_button(BarButton {
        key: keys::COMPARE_INFO,
        name: "Info",
        glyph: Icon::Info,
        msg: Msg::CompareInfo,
        fill: compare.info.then_some(tokens::ACCENT_MUTED),
        tint: if compare.info {
            tokens::ACCENT_LIGHT
        } else {
            color::ON_SURFACE_MUTED
        },
    });
    let row = Element::container("compare-actions")
        .layout(LayoutStyle {
            direction: FlexDirection::Row,
            align_items: Align::Center,
            gap: 2.0,
            padding: Edges::all(6.0),
            size: Size {
                width: Dimension::Percent(100.0),
                height: Dimension::Px(BAR_HEIGHT - 1.0),
            },
            ..LayoutStyle::default()
        })
        .with_children([
            plain(
                keys::COMPARE_PREV_GROUP,
                "Previous group",
                Icon::ComparePrev,
                Msg::CompareGroup(false),
            ),
            spacer("compare-spacer-left"),
            plain(keys::COMPARE_SWAP, "Swap", Icon::CompareSwap, Msg::CompareSwap),
            bar_button(BarButton {
                key: keys::COMPARE_CLOSE,
                name: "Close",
                glyph: Icon::CompareBack,
                msg: Msg::CloseCompare,
                fill: Some(tokens::COMPARE_CLOSE_BG),
                tint: tokens::COMPARE_CLOSE_ICON,
            }),
            info,
            spacer("compare-spacer-right"),
            plain(
                keys::COMPARE_NEXT_GROUP,
                "Next group",
                Icon::CompareNext,
                Msg::CompareGroup(true),
            ),
        ]);
    bar("compare-bar", BAR_HEIGHT, color::SURFACE_VARIANT)
        .child(row)
        .child(rule())
}

fn modes(active: Mode) -> Element<Msg> {
    let buttons = Mode::ALL.into_iter().map(|mode| {
        let on = mode == active;
        Element::new(keys::compare_mode(mode), Role::Button)
            .named(tr(mode.label()))
            .layout(LayoutStyle {
                align_items: Align::Center,
                justify: Justify::Center,
                padding: Edges::symmetric(0.0, MODE_PADDING),
                size: Size {
                    width: Dimension::Auto,
                    height: Dimension::Px(MODE_HEIGHT),
                },
                ..LayoutStyle::default()
            })
            .style(Style {
                fill: on.then(|| Token::new(tokens::ACCENT_MUTED)),
                radius: Some(Token::new(tokens::RADIUS_BUTTON)),
                ..Style::default()
            })
            .cursor(Cursor::Pointer)
            .on_press(Msg::CompareMode(mode))
            .child(line(
                format!("{}-label", keys::compare_mode(mode)),
                tr(mode.label()),
                fonts::BODY_SEMIBOLD,
                if on {
                    tokens::ACCENT_LIGHT
                } else {
                    color::ON_SURFACE_MUTED
                },
            ))
    });
    let row = Element::container("compare-modes")
        .layout(LayoutStyle {
            direction: FlexDirection::Row,
            align_items: Align::Center,
            justify: Justify::Center,
            gap: 6.0,
            padding: Edges::all(6.0),
            size: Size {
                width: Dimension::Percent(100.0),
                height: Dimension::Px(MODES_HEIGHT - 1.0),
            },
            ..LayoutStyle::default()
        })
        .with_children(buttons);
    bar("compare-modes-bar", MODES_HEIGHT, color::SURFACE_VARIANT)
        .child(rule())
        .child(row)
}

fn warning() -> Element<Msg> {
    bar("compare-mismatch-bar", WARN_HEIGHT, tokens::COMPARE_WARN_BANNER)
        .layout(LayoutStyle {
            align_items: Align::Center,
            justify: Justify::Center,
            size: Size {
                width: Dimension::Percent(100.0),
                height: Dimension::Px(WARN_HEIGHT),
            },
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .child(line(
            "compare-mismatch".to_owned(),
            tr(ids::COMPARE_RES_MISMATCH),
            fonts::MICRO,
            color::WARNING,
        ))
}

fn slider_bar(compare: Compare, width: f32) -> Element<Msg> {
    bar("compare-slider-bar", SLIDER_HEIGHT, color::SURFACE_VARIANT)
        .layout(LayoutStyle {
            direction: FlexDirection::Column,
            justify: Justify::Center,
            padding: Edges::all(SLIDER_PADDING),
            size: Size {
                width: Dimension::Percent(100.0),
                height: Dimension::Px(SLIDER_HEIGHT),
            },
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .child(
            slider(keys::COMPARE_SLIDER, "Position", compare.slider, 0.0..=1.0)
                .step(SLIDER_STEP)
                .look(SliderLook {
                    fill: tokens::SLIDER_FILL,
                    track: tokens::SLIDER_TRACK,
                    thumb: tokens::SLIDER_FILL,
                    thumb_size: SLIDER_THUMB,
                    track_height: SLIDER_TRACK,
                })
                .width(width - 2.0 * SLIDER_PADDING)
                .on_change(Msg::CompareSlider),
        )
}

pub fn compare(app: &Cedinia, cx: &ViewCx, compare: Compare) -> Element<Msg> {
    let state = app.scan_state(compare.tool);
    let pair = state.and_then(|state| compare.rows(state).map(|pair| (state, pair)));
    let mismatch = pair.is_some_and(|(state, (left, right))| {
        matches!((state.rows.get(left), state.rows.get(right)), (Some(a), Some(b)) if a.pixels != b.pixels)
    });
    let mut children = vec![action_bar(compare)];
    if compare.mode == Mode::Diff && mismatch {
        children.push(warning());
    }
    children.push(stage_area(app, cx, compare, mismatch));
    if compare.mode.has_slider() {
        children.push(slider_bar(compare, cx.window_size().0));
    }
    if compare.info {
        children.push(info_panel(app, compare));
    }
    children.push(modes(compare.mode));
    children.push(strip(app, compare));
    Element::container(keys::COMPARE_SHEET)
        .layer(Layer::Modal)
        .keeps_focus()
        .layout(LayoutStyle {
            position: Position::Absolute,
            inset: Edges {
                top: Some(cx.safe_area().top),
                right: Some(0.0),
                bottom: Some(cx.safe_area().bottom),
                left: Some(0.0),
            },
            direction: FlexDirection::Column,
            ..LayoutStyle::default()
        })
        .style(Style {
            fill: Some(Token::new(color::BACKGROUND)),
            ..Style::default()
        })
        .with_children(children)
}
