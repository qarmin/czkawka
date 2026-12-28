//! The gallery of a grouped image tool as Cedinia draws it: a gold header with a Compare button over a row of tiles.

use zelazo::{
    app::{Element, ViewCx},
    ir::{
        Align, Cursor, Dimension, Edges, FlexDirection, Justify, LayoutStyle, Overflow, Position, Role, Size, Style,
        Token,
        tokens::{color, radius},
    },
    widgets::{RowHeights, virtual_list},
};

use crate::{
    Msg, ToolState,
    compare::groups,
    data::{Row, Tool},
    i18n::{ids, tr},
    keys,
    look::{self, Icon, fonts, icon, line, tokens},
};

const TILE_WIDTH: f32 = 170.0;
const TILE_PADDING: f32 = 4.0;
const PICTURE_HEIGHT: f32 = 140.0;
const PICTURE_RADIUS_INSET: f32 = 3.0;
const TILE_GAP: f32 = 6.0;
const CELL_HEIGHT: f32 = 244.0;
const HEADER_HEIGHT: f32 = 34.0;
const COMPARE_HEIGHT: f32 = 28.0;
const COMPARE_MARGIN: f32 = 6.0;
const COMPARE_PADDING: f32 = 10.0;
const GROUP_PADDING_TOP: f32 = 8.0;
const GROUP_PADDING_BOTTOM: f32 = 4.0;
const GROUP_PADDING_SIDE: f32 = 8.0;
const GROUP_GAP: f32 = 6.0;
const GROUP_HEIGHT: f32 =
    GROUP_PADDING_TOP + HEADER_HEIGHT + GROUP_GAP + CELL_HEIGHT + GROUP_GAP + 1.0 + GROUP_PADDING_BOTTOM;
const PLACEHOLDER_ICON: f32 = 40.0;
const BADGE: f32 = 24.0;
const BADGE_ICON: f32 = 14.0;
const BADGE_MARGIN: f32 = 6.0;

fn fixed(width: f32, height: f32) -> Size<Dimension> {
    Size {
        width: Dimension::Px(width),
        height: Dimension::Px(height),
    }
}

const PATH_GAP: f32 = 14.0;

fn picture(key: &str, state: &ToolState, index: usize, side: f32) -> Element<Msg> {
    let size = fixed(side, side);
    match state.rows.get(index).and_then(|row| state.thumbs.get(&row.path)) {
        Some(source) => Element::image(format!("{key}-picture"), source.clone()).layout(LayoutStyle {
            size,
            shrink: 0.0,
            ..LayoutStyle::default()
        }),
        None => Element::container(format!("{key}-picture"))
            .layout(LayoutStyle {
                size,
                shrink: 0.0,
                align_items: Align::Center,
                justify: Justify::Center,
                ..LayoutStyle::default()
            })
            .child(icon(
                format!("{key}-placeholder"),
                Icon::Image,
                PLACEHOLDER_ICON,
                color::ON_SURFACE_MUTED,
            )),
    }
}

fn badge(key: &str) -> Element<Msg> {
    Element::container(format!("{key}-badge"))
        .layout(LayoutStyle {
            position: Position::Absolute,
            inset: Edges {
                top: Some(BADGE_MARGIN),
                right: Some(BADGE_MARGIN),
                left: None,
                bottom: None,
            },
            size: fixed(BADGE, BADGE),
            align_items: Align::Center,
            justify: Justify::Center,
            ..LayoutStyle::default()
        })
        .style(Style {
            fill: Some(Token::new(color::ACCENT)),
            radius: Some(Token::new(radius::FULL)),
            ..Style::default()
        })
        .child(icon(
            format!("{key}-badge-icon"),
            Icon::Check,
            BADGE_ICON,
            color::ON_ACCENT,
        ))
}

/// The picture box: a frame in gold (selected) or blue (the original of a referenced folder) around the picture.
fn picture_box(key: &str, state: &ToolState, index: usize, row: &Row, checked: bool) -> Element<Msg> {
    let frame = if row.reference {
        Some(tokens::REFERENCE_BORDER)
    } else {
        checked.then_some(color::ACCENT)
    };
    let inset = if frame.is_some() { PICTURE_RADIUS_INSET } else { 0.0 };
    let inner = Element::container(format!("{key}-box"))
        .layout(LayoutStyle {
            align_items: Align::Center,
            justify: Justify::Center,
            size: Size {
                width: Dimension::Percent(100.0),
                height: Dimension::Percent(100.0),
            },
            overflow_x: Overflow::Clip,
            overflow_y: Overflow::Clip,
            ..LayoutStyle::default()
        })
        .style(Style {
            fill: Some(Token::new(color::SURFACE_VARIANT)),
            radius: Some(Token::new(radius::SM)),
            ..Style::default()
        })
        .child(picture(key, state, index, PICTURE_HEIGHT - 2.0 * inset));
    let mut outer = Element::container(format!("{key}-frame"))
        .layout(LayoutStyle {
            padding: Edges::all(inset),
            size: Size {
                width: Dimension::Percent(100.0),
                height: Dimension::Px(PICTURE_HEIGHT),
            },
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .style(Style {
            fill: frame.map(Token::new),
            radius: Some(Token::new(radius::SM)),
            ..Style::default()
        })
        .child(inner);
    if checked {
        outer = outer.child(badge(key));
    }
    outer
}

fn cell(tool: Tool, state: &ToolState, index: usize) -> Element<Msg> {
    let key = format!("gallery-{}-{index}", tool.slug());
    let Some(row) = state.rows.get(index) else {
        return Element::container(key);
    };
    let checked = state.checked.contains(&row.path);
    let directory = std::path::Path::new(&row.path)
        .parent()
        .map_or(String::new(), |parent| {
            czkawka_core::common::text_for_display(&parent.to_string_lossy()).into_owned()
        });
    let size = if row.extra.is_empty() {
        humansize::format_size(row.size, humansize::BINARY)
    } else {
        format!("{}  {}", humansize::format_size(row.size, humansize::BINARY), row.extra)
    };
    let text = |suffix: &str, text: String, font, tint| look::paragraph(&format!("{key}-{suffix}"), &text, font, tint);
    Element::new(keys::gallery_tile(tool, index), Role::Button)
        .named(row.title.clone())
        .layout(LayoutStyle {
            direction: FlexDirection::Column,
            gap: 4.0,
            padding: Edges::all(TILE_PADDING),
            size: Size {
                width: Dimension::Px(TILE_WIDTH),
                height: Dimension::Px(CELL_HEIGHT),
            },
            shrink: 0.0,
            overflow_y: Overflow::Clip,
            ..LayoutStyle::default()
        })
        .cursor(Cursor::Pointer)
        .on_press(Msg::ToggleRow(tool, index))
        .on_context_menu(move |_| Msg::OpenMenu(tool, index))
        .child(picture_box(&key, state, index, row, checked))
        .child(text(
            "name",
            row.title.clone(),
            fonts::CAPTION,
            if checked {
                tokens::ACCENT_LIGHT
            } else {
                color::ON_SURFACE
            },
        ))
        .child(text("size", size, fonts::MICRO, color::ON_SURFACE_MUTED))
        .child(
            Element::text(format!("{key}-path"), directory)
                .style(Style {
                    typography: Some(Token::new(fonts::MICRO)),
                    foreground: Some(Token::new(tokens::TEXT_DISABLED)),
                    ..Style::default()
                })
                .layout(LayoutStyle {
                    margin: Edges {
                        top: PATH_GAP,
                        ..Edges::all(0.0)
                    },
                    ..LayoutStyle::default()
                }),
        )
}

fn header(key: &str, tool: Tool, group: usize, title: &str) -> Element<Msg> {
    let compare = Element::new(format!("{key}-compare"), Role::Button)
        .named(tr(ids::COMPARE_LABEL))
        .layout(LayoutStyle {
            direction: FlexDirection::Row,
            align_items: Align::Center,
            justify: Justify::Center,
            padding: Edges::symmetric(0.0, COMPARE_PADDING),
            size: Size {
                width: Dimension::Auto,
                height: Dimension::Px(COMPARE_HEIGHT),
            },
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .style(Style {
            fill: Some(Token::new(tokens::ACCENT_75)),
            radius: Some(Token::new(radius::SM)),
            ..Style::default()
        })
        .cursor(Cursor::Pointer)
        .on_press(Msg::OpenCompareGroup(tool, group))
        .child(line(
            format!("{key}-compare-text"),
            tr(ids::COMPARE_LABEL),
            fonts::CAPTION_BOLD,
            color::ON_ACCENT,
        ));
    Element::container(format!("{key}-header"))
        .layout(LayoutStyle {
            direction: FlexDirection::Row,
            align_items: Align::Center,
            justify: Justify::SpaceBetween,
            padding: Edges {
                top: 0.0,
                right: COMPARE_MARGIN,
                bottom: 0.0,
                left: 12.0,
            },
            size: Size {
                width: Dimension::Auto,
                height: Dimension::Px(HEADER_HEIGHT),
            },
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .style(Style {
            fill: Some(Token::new(tokens::ACCENT_85)),
            radius: Some(Token::new(radius::SM)),
            ..Style::default()
        })
        .child(line(
            format!("{key}-title"),
            title,
            fonts::BODY_LG_BOLD,
            color::ON_ACCENT,
        ))
        .child(compare)
}

pub fn gallery(cx: &ViewCx, tool: Tool, state: &ToolState) -> Element<Msg> {
    let groups = groups(state);
    let heights = RowHeights::new(groups.iter().map(|_| GROUP_HEIGHT));
    virtual_list(cx, keys::results(tool), "Gallery", groups.len(), GROUP_HEIGHT)
        .row_heights(&heights)
        .build(|group| {
            let key = keys::result_row(tool, group);
            let Some((title, files)) = groups.get(group) else {
                return Element::container(format!("{key}-missing"));
            };
            let tiles = Element::container(format!("{key}-tiles"))
                .layout(LayoutStyle {
                    direction: FlexDirection::Row,
                    gap: TILE_GAP,
                    size: Size {
                        width: Dimension::Auto,
                        height: Dimension::Px(CELL_HEIGHT),
                    },
                    overflow_x: Overflow::ScrollHidden,
                    shrink: 0.0,
                    ..LayoutStyle::default()
                })
                .with_children(files.iter().map(|index| cell(tool, state, *index)));
            Element::container(key.clone())
                .layout(LayoutStyle {
                    direction: FlexDirection::Column,
                    gap: GROUP_GAP,
                    padding: Edges {
                        top: GROUP_PADDING_TOP,
                        right: GROUP_PADDING_SIDE,
                        bottom: GROUP_PADDING_BOTTOM,
                        left: GROUP_PADDING_SIDE,
                    },
                    size: Size {
                        width: Dimension::Auto,
                        height: Dimension::Px(GROUP_HEIGHT),
                    },
                    ..LayoutStyle::default()
                })
                .child(header(&key, tool, group, title))
                .child(tiles)
                .child(look::divider(&format!("{key}-divider")))
        })
        .on_visible(move |groups| Msg::GalleryVisible(tool, groups))
        .style(Style {
            fill: Some(Token::new(color::BACKGROUND)),
            ..Style::default()
        })
}
