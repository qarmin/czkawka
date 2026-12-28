//! The info panel and the strip of the group's files in the compare view.

use zelazo::{
    app::Element,
    ir::{
        Align, Cursor, Dimension, Edges, FlexDirection, Justify, LayoutStyle, Overflow, Position, Role, Size, Style,
        Token,
        tokens::{color, radius},
    },
};

use super::{
    compare::{INFO_HEIGHT, STRIP_HEIGHT, bar, rule, size},
    compare_stage::{centered, placeholder},
};
use crate::{
    Cedinia, Msg, ToolState,
    compare::{Compare, Side, groups},
    data::Row,
    keys,
    look::{fonts, line, tokens},
};

const TILE_WIDTH: f32 = 88.0;
const TILE_PICTURE: f32 = 66.0;
const TILE_BORDER: f32 = 2.0;
const TILE_GAP: f32 = 4.0;
const TILE_RADIUS: &str = "radius.sm";
const SIDE_BUTTON_HEIGHT: f32 = 26.0;

fn info_column(app: &Cedinia, compare: Compare, side: Side, index: usize) -> Element<Msg> {
    let row = app.scan_state(compare.tool).and_then(|state| state.rows.get(index));
    let (name, bytes, dims, directory) = row.map_or_else(Default::default, |row| {
        (
            row.title.clone(),
            humansize::format_size(row.size, humansize::BINARY),
            row.extra.clone(),
            std::path::Path::new(&row.path)
                .parent()
                .map_or_else(String::new, |parent| {
                    czkawka_core::common::text_for_display(&parent.to_string_lossy()).into_owned()
                }),
        )
    });
    let key = format!("compare-info-{}", side.slug());
    Element::container(key.clone())
        .layout(LayoutStyle {
            direction: FlexDirection::Column,
            gap: 2.0,
            grow: 1.0,
            basis: Dimension::Px(0.0),
            min_size: size(0.0, 0.0),
            ..LayoutStyle::default()
        })
        .with_children([
            line(format!("{key}-name"), name, fonts::CAPTION_BOLD, tokens::ACCENT_LIGHT),
            line(format!("{key}-size"), bytes, fonts::MICRO, color::ON_SURFACE_MUTED),
            line(format!("{key}-dims"), dims, fonts::MICRO, tokens::TEXT_DISABLED),
            line(format!("{key}-dir"), directory, fonts::MICRO, tokens::TEXT_DISABLED),
        ])
}

pub(super) fn info_panel(app: &Cedinia, compare: Compare) -> Element<Msg> {
    let Some(rows) = app.scan_state(compare.tool).and_then(|state| compare.rows(state)) else {
        return bar("compare-info", INFO_HEIGHT, color::SURFACE_VARIANT);
    };
    let columns = Element::container("compare-info-columns")
        .layout(LayoutStyle {
            direction: FlexDirection::Row,
            gap: 8.0,
            padding: Edges {
                top: 8.0,
                right: 12.0,
                bottom: 0.0,
                left: 12.0,
            },
            size: Size {
                width: Dimension::Percent(100.0),
                height: Dimension::Auto,
            },
            ..LayoutStyle::default()
        })
        .with_children([
            info_column(app, compare, Side::Left, rows.0),
            info_column(app, compare, Side::Right, rows.1),
        ]);
    bar(keys::COMPARE_INFO_PANEL, INFO_HEIGHT, color::SURFACE_VARIANT)
        .child(rule())
        .child(columns)
}

fn side_button(side: Side, position: usize, active: bool, enabled: bool) -> Element<Msg> {
    let (fill, text) = if active {
        let fill = match side {
            Side::Left => color::ACCENT,
            Side::Right => tokens::COMPARE_RIGHT_MARK,
        };
        (fill, color::ON_ACCENT)
    } else if enabled {
        (color::SURFACE, color::ON_SURFACE_MUTED)
    } else {
        (color::SURFACE, tokens::TEXT_DISABLED)
    };
    let label = match side {
        Side::Left => "L",
        Side::Right => "R",
    };
    let key = keys::compare_set(side, position);
    let button = Element::new(key.clone(), Role::Button)
        .named(label)
        .layout(LayoutStyle {
            align_items: Align::Center,
            justify: Justify::Center,
            grow: 1.0,
            basis: Dimension::Px(0.0),
            size: Size {
                width: Dimension::Auto,
                height: Dimension::Px(SIDE_BUTTON_HEIGHT),
            },
            ..LayoutStyle::default()
        })
        .style(Style {
            fill: Some(Token::new(fill)),
            radius: Some(Token::new(TILE_RADIUS)),
            ..Style::default()
        })
        .child(line(format!("{key}-label"), label, fonts::BODY_BOLD, text));
    if enabled {
        button.cursor(Cursor::Pointer).on_press(Msg::CompareSet(side, position))
    } else {
        button
    }
}

fn thumbnail(state: &ToolState, row: &Row, border: Option<&'static str>, checked: bool, key: &str) -> Element<Msg> {
    let inner = TILE_PICTURE - 2.0 * TILE_BORDER;
    let picture = match state.thumbs.get(&row.path) {
        Some(source) => Element::image(format!("{key}-image"), source.clone()).layout(LayoutStyle {
            size: size(inner, inner),
            shrink: 0.0,
            ..LayoutStyle::default()
        }),
        None => placeholder(key),
    };
    let mut tile = Element::container(format!("{key}-frame"))
        .layout(LayoutStyle {
            padding: Edges::all(TILE_BORDER),
            size: size(TILE_WIDTH, TILE_PICTURE),
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .style(Style {
            fill: border.map(Token::new),
            radius: Some(Token::new(TILE_RADIUS)),
            ..Style::default()
        })
        .child(
            centered(
                &format!("{key}-box"),
                TILE_WIDTH - 2.0 * TILE_BORDER,
                inner,
                color::SURFACE,
            )
            .style(Style {
                fill: Some(Token::new(color::SURFACE)),
                radius: Some(Token::new(TILE_RADIUS)),
                ..Style::default()
            })
            .child(picture),
        );
    if checked {
        tile = tile.child(
            Element::container(format!("{key}-dot"))
                .layout(LayoutStyle {
                    position: Position::Absolute,
                    inset: Edges {
                        top: Some(4.0),
                        right: Some(4.0),
                        left: None,
                        bottom: None,
                    },
                    size: size(18.0, 18.0),
                    ..LayoutStyle::default()
                })
                .style(Style {
                    fill: Some(Token::new(color::ACCENT)),
                    radius: Some(Token::new(radius::FULL)),
                    ..Style::default()
                }),
        );
    }
    tile
}

pub(super) fn strip(app: &Cedinia, compare: Compare) -> Element<Msg> {
    let state = app.scan_state(compare.tool);
    let indices = state
        .and_then(|state| groups(state).into_iter().nth(compare.group).map(|group| group.1))
        .unwrap_or_default();
    let tiles = indices.iter().enumerate().filter_map(|(position, &index)| {
        let state = state?;
        let row = state.rows.get(index)?;
        let border = if position == compare.left {
            Some(tokens::ACCENT_LIGHT)
        } else if position == compare.right {
            Some(tokens::COMPARE_RIGHT_MARK)
        } else {
            None
        };
        let key = format!("compare-tile-{position}");
        Some(
            Element::container(key.clone())
                .layout(LayoutStyle {
                    direction: FlexDirection::Column,
                    gap: 3.0,
                    size: Size {
                        width: Dimension::Px(TILE_WIDTH),
                        height: Dimension::Auto,
                    },
                    shrink: 0.0,
                    ..LayoutStyle::default()
                })
                .child(thumbnail(state, row, border, state.checked.contains(&row.path), &key))
                .child(
                    Element::container(format!("{key}-sides"))
                        .layout(LayoutStyle {
                            direction: FlexDirection::Row,
                            gap: 3.0,
                            size: Size {
                                width: Dimension::Percent(100.0),
                                height: Dimension::Px(SIDE_BUTTON_HEIGHT),
                            },
                            ..LayoutStyle::default()
                        })
                        .with_children([
                            side_button(
                                Side::Left,
                                position,
                                position == compare.left,
                                position != compare.right,
                            ),
                            side_button(
                                Side::Right,
                                position,
                                position == compare.right,
                                position != compare.left,
                            ),
                        ]),
                ),
        )
    });
    let row = Element::container("compare-tiles")
        .layout(LayoutStyle {
            direction: FlexDirection::Row,
            gap: TILE_GAP,
            padding: Edges::all(6.0),
            size: Size {
                width: Dimension::Percent(100.0),
                height: Dimension::Px(STRIP_HEIGHT - 1.0),
            },
            overflow_x: Overflow::ScrollHidden,
            ..LayoutStyle::default()
        })
        .with_children(tiles);
    bar("compare-strip", STRIP_HEIGHT, color::BACKGROUND)
        .child(rule())
        .child(row)
}
