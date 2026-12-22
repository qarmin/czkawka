//! Fluent's slider, stretched to the room it gets: a press or a drag puts the value under the pointer.

use std::sync::Arc;

use zelazo::{
    app::Element,
    ir::{
        Align, Dimension, Edges, Justify, LayoutStyle, Position, Role, Size, State,
        tokens::{color, radius},
    },
};

use crate::{
    controls::{fixed, style},
    tokens,
};

const THUMB: f32 = 20.0;
const HEIGHT: f32 = 20.0;
const DOT: f32 = 12.0;
const DOT_HOVERED: f32 = 14.0;
const DOT_PRESSED: f32 = 10.0;

/// Slint's dot is 12 px at rest, 14 px under the pointer and 10 px pressed; each size is a layer that only shows in its
/// state through its `-hover` and `-pressed` colors.
fn dots<Msg: 'static>(key: &str, enabled: bool) -> Vec<Element<Msg>> {
    let dot = |name: &str, size: f32, token: &'static str| {
        let inset = (THUMB - size) / 2.0;
        Element::container(format!("{key}-{name}"))
            .layout(LayoutStyle {
                position: Position::Absolute,
                inset: Edges {
                    top: Some(inset),
                    left: Some(inset),
                    right: Some(inset),
                    bottom: Some(inset),
                },
                ..LayoutStyle::default()
            })
            .style(style(Some(token), None, Some(radius::FULL)).part())
    };
    if enabled {
        vec![
            dot("dot-hovered", DOT_HOVERED, tokens::SLIDER_DOT_HOVERED),
            dot("dot", DOT, tokens::SLIDER_DOT),
            dot("dot-pressed", DOT_PRESSED, tokens::SLIDER_DOT_PRESSED),
        ]
    } else {
        vec![dot("dot", DOT, tokens::SLIDER_DOT_DISABLED)]
    }
}

/// The value at `x` on a slider `width` wide: the thumb's centre travels the width less the thumb.
pub fn at((min, max): (f32, f32), x: f32, width: f32) -> f32 {
    let travel = (width - THUMB).max(1.0);
    let fraction = ((x - THUMB / 2.0) / travel).clamp(0.0, 1.0);
    min + fraction * (max - min)
}

/// The value after a press at `x`: one on the thumb keeps it, one elsewhere puts the value at the plain fraction of the
/// width, as Slint's slider base does (unlike a drag, which maps along the travel of the thumb).
pub fn on_press((min, max): (f32, f32), value: f32, x: f32, width: f32) -> f32 {
    let fraction = ((value - min) / (max - min)).clamp(0.0, 1.0);
    let thumb_left = fraction * (width - THUMB);
    if (thumb_left..=thumb_left + THUMB).contains(&x) {
        value
    } else {
        min + (x / width).clamp(0.0, 1.0) * (max - min)
    }
}

/// Fluent's slider: a grey track, the accent up to the thumb, a dark ring around an accent dot. The thumb sits
/// between two spacers that share the track by the value, so it travels the track minus its own width, as in Slint.
pub fn slider<Msg: 'static>(
    key: &str,
    name: &str,
    value: f32,
    range: (f32, f32),
    on_change: impl Fn(f32) -> Msg + Send + Sync + 'static,
) -> Element<Msg> {
    slider_enabled(key, name, value, range, true, on_change)
}

/// A slider that ignores the pointer and is drawn grey when `enabled` is false.
pub fn slider_enabled<Msg: 'static>(
    key: &str,
    name: &str,
    value: f32,
    range: (f32, f32),
    enabled: bool,
    on_change: impl Fn(f32) -> Msg + Send + Sync + 'static,
) -> Element<Msg> {
    let fraction = ((value - range.0) / (range.1 - range.0)).clamp(0.0, 1.0);
    let track = |part: &str, fill: &'static str, grow: f32, leading: bool| {
        let (left, right) = if leading {
            (THUMB / 2.0, 0.0)
        } else {
            (0.0, THUMB / 2.0)
        };
        Element::container(format!("{key}-{part}"))
            .layout(LayoutStyle {
                grow,
                basis: Dimension::Px(0.0),
                align_items: Align::Center,
                size: Size {
                    width: Dimension::Auto,
                    height: Dimension::Px(HEIGHT),
                },
                ..LayoutStyle::default()
            })
            .child(
                Element::container(format!("{key}-{part}-bar"))
                    .layout(LayoutStyle {
                        grow: 1.0,
                        margin: Edges {
                            left,
                            right,
                            top: 0.0,
                            bottom: 0.0,
                        },
                        size: Size {
                            width: Dimension::Auto,
                            height: Dimension::Px(4.0),
                        },
                        ..LayoutStyle::default()
                    })
                    .style(style(Some(fill), None, Some(radius::FULL))),
            )
    };
    let thumb = Element::container(format!("{key}-thumb"))
        .layout(LayoutStyle {
            size: fixed(THUMB, THUMB),
            justify: Justify::Center,
            align_items: Align::Center,
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .style(style(
            Some(tokens::SLIDER_THUMB),
            Some(tokens::BUTTON_BORDER),
            Some(radius::FULL),
        ))
        .with_children(dots(key, enabled));
    let on_change = Arc::new(on_change);
    let on_drag = Arc::clone(&on_change);
    let mut slider = Element::new(key.to_owned(), Role::Slider)
        .named(name.to_owned())
        .state(State {
            value: Some(zelazo::ir::Value::Number(f64::from(value))),
            ..State::default()
        })
        .layout(LayoutStyle {
            grow: 1.0,
            align_items: Align::Center,
            size: Size {
                width: Dimension::Auto,
                height: Dimension::Px(HEIGHT),
            },
            ..LayoutStyle::default()
        })
        .child(track(
            "fill",
            if enabled {
                color::ACCENT
            } else {
                tokens::SLIDER_FILL_DISABLED
            },
            fraction,
            true,
        ))
        .child(thumb)
        .child(track(
            "rest",
            if enabled {
                tokens::SLIDER_TRACK
            } else {
                tokens::SLIDER_RAIL_DISABLED
            },
            1.0 - fraction,
            false,
        ));
    if enabled {
        slider = slider
            .on_pointer_down(move |press| on_change(on_press(range, value, press.x, press.width)))
            .on_drag(move |drag| on_drag(at(range, drag.x, drag.width)));
    }
    slider
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_press_on_the_thumb_keeps_the_value_and_one_elsewhere_uses_the_plain_fraction() {
        assert!((on_press((0.0, 1.0), 0.5, 110.0, 220.0) - 0.5).abs() < 1e-6);
        assert!((on_press((0.0, 1.0), 0.5, 40.0, 220.0) - 40.0 / 220.0).abs() < 1e-6);
    }

    #[test]
    fn the_pointer_maps_to_the_value_along_the_travel_of_the_thumb() {
        assert!((at((0.5, 3.0), 10.0, 220.0) - 0.5).abs() < 1e-6);
        assert!((at((0.5, 3.0), 210.0, 220.0) - 3.0).abs() < 1e-6);
        assert!((at((0.5, 3.0), 110.0, 220.0) - 1.75).abs() < 1e-6);
        assert!((at((0.5, 3.0), -50.0, 220.0) - 0.5).abs() < 1e-6);
    }
}
