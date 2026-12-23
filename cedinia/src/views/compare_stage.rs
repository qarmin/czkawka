//! The parts of the compare view that show files: the pictures, the info panel and the strip of thumbnails.

use zelazo::{
    app::{Element, ViewCx},
    ir::{
        Align, Cursor, Dimension, Edges, FlexDirection, Justify, LayoutStyle, Overflow, Position, Role, Size, Style,
        Token,
        tokens::{color, radius},
    },
};

use super::compare::{BAR_HEIGHT, INFO_HEIGHT, MODES_HEIGHT, SLIDER_HEIGHT, STRIP_HEIGHT, size};
use crate::{
    Cedinia, Msg,
    compare::{Compare, Mode, Side},
    data::Row,
    keys,
    look::{Icon, fonts, icon, line, tokens},
    thumbs::Preview,
};

const WARN_HEIGHT: f32 = 26.0;
const DIVIDER: f32 = 2.0;
const PERCENT: f64 = 100.0;
const PLACEHOLDER_ICON: f32 = 48.0;
const MARK: f32 = 36.0;
const MARK_BORDER: f32 = 2.0;
const MARK_MARGIN: f32 = 8.0;
const MARK_BOTTOM: f32 = 44.0;
const MARK_ICON: f32 = 18.0;

fn place(left: f32, top: f32, width: f32, height: f32) -> LayoutStyle {
    LayoutStyle {
        position: Position::Absolute,
        inset: Edges {
            top: Some(top),
            left: Some(left),
            right: None,
            bottom: None,
        },
        size: size(width, height),
        shrink: 0.0,
        ..LayoutStyle::default()
    }
}

fn layer(key: &str, source: &str, at: (f32, f32), width: f32, height: f32) -> Element<Msg> {
    Element::image(key, source).layout(place(at.0, at.1, width, height))
}

fn fit(preview: &Preview, width: f32, height: f32) -> (f32, f32) {
    let scale = (width / preview.width.max(1) as f32).min(height / preview.height.max(1) as f32);
    (preview.width as f32 * scale, preview.height as f32 * scale)
}

pub(super) fn centered(key: &str, width: f32, height: f32, fill: &'static str) -> Element<Msg> {
    Element::container(key.to_owned())
        .layout(LayoutStyle {
            align_items: Align::Center,
            justify: Justify::Center,
            size: size(width, height),
            shrink: 0.0,
            overflow_x: Overflow::Clip,
            overflow_y: Overflow::Clip,
            ..LayoutStyle::default()
        })
        .style(Style {
            fill: Some(Token::new(fill)),
            ..Style::default()
        })
}

pub(super) fn placeholder(key: &str) -> Element<Msg> {
    icon(
        format!("{key}-placeholder"),
        Icon::Image,
        PLACEHOLDER_ICON,
        color::ON_SURFACE_MUTED,
    )
}

fn picture(key: &str, preview: Option<&Preview>, width: f32, height: f32) -> Element<Msg> {
    match preview {
        Some(preview) => {
            let (width, height) = fit(preview, width, height);
            Element::image(key.to_owned(), preview.source.clone()).layout(LayoutStyle {
                size: size(width, height),
                shrink: 0.0,
                ..LayoutStyle::default()
            })
        }
        None => placeholder(key),
    }
}

fn mark(side: Side, checked: bool, position: usize, tool: crate::data::Tool, width: f32) -> Element<Msg> {
    let left = match side {
        Side::Left => width - MARK - MARK_MARGIN,
        Side::Right => MARK_MARGIN,
    };
    let (ring, fill) = if checked {
        (color::ACCENT, color::ACCENT)
    } else {
        (color::BORDER, color::SURFACE_VARIANT)
    };
    let mut disc = Element::container(format!("compare-check-disc-{}", side.slug()))
        .layout(LayoutStyle {
            align_items: Align::Center,
            justify: Justify::Center,
            size: size(MARK - 2.0 * MARK_BORDER, MARK - 2.0 * MARK_BORDER),
            ..LayoutStyle::default()
        })
        .style(Style {
            fill: Some(Token::new(fill)),
            radius: Some(Token::new(radius::FULL)),
            ..Style::default()
        });
    if checked {
        disc = disc.child(icon(
            format!("compare-check-icon-{}", side.slug()),
            Icon::Check,
            MARK_ICON,
            color::ON_ACCENT,
        ));
    }
    Element::new(format!("compare-check-{}", side.slug()), Role::Button)
        .layout(LayoutStyle {
            position: Position::Absolute,
            inset: Edges {
                top: None,
                left: Some(left),
                right: None,
                bottom: Some(MARK_BOTTOM - MARK),
            },
            padding: Edges::all(MARK_BORDER),
            size: size(MARK, MARK),
            ..LayoutStyle::default()
        })
        .style(Style {
            fill: Some(Token::new(ring)),
            radius: Some(Token::new(radius::FULL)),
            ..Style::default()
        })
        .cursor(Cursor::Pointer)
        .on_press(Msg::ToggleRow(tool, position))
        .child(disc)
}

fn half(app: &Cedinia, compare: Compare, side: Side, index: usize, width: f32, height: f32) -> Element<Msg> {
    let state = app.scan_state(compare.tool);
    let row = state.and_then(|state| state.rows.get(index));
    let preview = row.and_then(|row| app.previews.get(&row.path));
    let mut half = centered(&format!("compare-half-{}", side.slug()), width, height, color::SURFACE).child(picture(
        &keys::compare_picture(side),
        preview,
        width,
        height,
    ));
    if let (Some(state), Some(row)) = (state, row)
        && !row.reference
    {
        half = half.child(mark(
            side,
            state.checked.contains(&row.path),
            index,
            compare.tool,
            width,
        ));
    }
    half
}

fn divider() -> Element<Msg> {
    Element::container("compare-center-line")
        .layout(LayoutStyle {
            size: Size {
                width: Dimension::Px(1.0),
                height: Dimension::Percent(100.0),
            },
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .style(Style {
            fill: Some(Token::new(tokens::DIVIDER)),
            ..Style::default()
        })
}

/// The box of the pictures: what the window leaves between the bars of the view.
fn room(cx: &ViewCx, compare: Compare, mismatch: bool) -> (f32, f32) {
    let (width, height) = cx.window_size();
    let covered = cx.safe_area();
    let mut taken = BAR_HEIGHT + MODES_HEIGHT + STRIP_HEIGHT + covered.top + covered.bottom;
    if compare.mode == Mode::Diff && mismatch {
        taken += WARN_HEIGHT;
    }
    if compare.mode.has_slider() {
        taken += SLIDER_HEIGHT;
    }
    if compare.info {
        taken += INFO_HEIGHT;
    }
    (width, (height - taken).max(1.0))
}

pub(super) fn stage_area(app: &Cedinia, cx: &ViewCx, compare: Compare, mismatch: bool) -> Element<Msg> {
    let (width, height) = room(cx, compare, mismatch);
    let state = app.scan_state(compare.tool);
    let rows = state.and_then(|state| compare.rows(state));
    let background = match compare.mode {
        Mode::Diff => tokens::COMPARE_DIFF_BG,
        Mode::Side | Mode::Split | Mode::Overlay => color::SURFACE,
    };
    let mut area = Element::container(keys::COMPARE_STAGE)
        .layout(LayoutStyle {
            direction: FlexDirection::Row,
            align_items: Align::Center,
            justify: Justify::Center,
            grow: 1.0,
            basis: Dimension::Px(0.0),
            size: Size {
                width: Dimension::Percent(100.0),
                height: Dimension::Auto,
            },
            min_size: size(0.0, 0.0),
            overflow_x: Overflow::Clip,
            overflow_y: Overflow::Clip,
            ..LayoutStyle::default()
        })
        .style(Style {
            fill: Some(Token::new(background)),
            ..Style::default()
        });
    let Some((left, right)) = rows else {
        return area;
    };
    if compare.mode == Mode::Side {
        let side = (width - 1.0) / 2.0;
        return area.with_children([
            half(app, compare, Side::Left, left, side, height),
            divider(),
            half(app, compare, Side::Right, right, side, height),
        ]);
    }
    if let Some(state) = state
        && let (Some(a), Some(b)) = (state.rows.get(left), state.rows.get(right))
        && let (Some(first), Some(second)) = (app.previews.get(&a.path), app.previews.get(&b.path))
    {
        area = area.child(blend(app, compare, (a, b), (first, second), (width, height)));
    }
    area
}

fn blend(
    app: &Cedinia,
    compare: Compare,
    rows: (&Row, &Row),
    previews: (&Preview, &Preview),
    room: (f32, f32),
) -> Element<Msg> {
    let (first, second) = previews;
    let (width, height) = fit(first, room.0, room.1);
    let origin = ((room.0 - width) / 2.0, (room.1 - height) / 2.0);
    let slider = compare.slider as f32;
    let layers = match compare.mode {
        Mode::Side => Vec::new(),
        Mode::Split => {
            let cut = room.0 * slider;
            vec![
                Element::container("compare-split-left-clip")
                    .layout(LayoutStyle {
                        overflow_x: Overflow::Clip,
                        overflow_y: Overflow::Clip,
                        ..place(0.0, 0.0, cut, room.1)
                    })
                    .child(layer("compare-split-left", &first.source, origin, width, height)),
                Element::container("compare-split-right-clip")
                    .layout(LayoutStyle {
                        overflow_x: Overflow::Clip,
                        overflow_y: Overflow::Clip,
                        ..place(cut, 0.0, room.0 - cut, room.1)
                    })
                    .child(layer(
                        "compare-split-right",
                        &second.source,
                        (origin.0 - cut, origin.1),
                        width,
                        height,
                    )),
                Element::container("compare-split-line")
                    .layout(place(cut - DIVIDER / 2.0, 0.0, DIVIDER, room.1))
                    .style(Style {
                        fill: Some(Token::new(tokens::SPLIT_LINE)),
                        ..Style::default()
                    }),
            ]
        }
        Mode::Overlay => vec![
            layer("compare-overlay-left", &first.source, origin, width, height),
            layer("compare-overlay-right", &second.source, origin, width, height).style_with(|mut style| {
                style.effects.opacity = Some((compare.slider * PERCENT).round().clamp(0.0, PERCENT) as u8);
                style
            }),
        ],
        Mode::Diff => match app.diff.as_ref().filter(|diff| diff.is_of(&rows.0.path, &rows.1.path)) {
            Some(diff) => vec![layer("compare-diff", &diff.picture.source, origin, width, height)],
            None => vec![line(
                "compare-computing".to_owned(),
                crate::i18n::tr(crate::i18n::ids::COMPARE_COMPUTING),
                fonts::SUBTITLE,
                tokens::TEXT_DISABLED,
            )],
        },
    };
    Element::container("compare-blend")
        .layout(LayoutStyle {
            size: size(room.0, room.1),
            shrink: 0.0,
            overflow_x: Overflow::Clip,
            overflow_y: Overflow::Clip,
            ..LayoutStyle::default()
        })
        .with_children(layers)
}
