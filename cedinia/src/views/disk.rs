//! The disk usage screen as Cedinia draws it: the summary, the breadcrumb and rows with the share of the folder behind.

use zelazo::{
    app::{Element, ViewCx},
    ir::{
        Align, Cursor, Dimension, Edges, FlexDirection, Justify, LayoutStyle, Overflow, Position, Role, Size, Style,
        Token,
        tokens::{color, radius},
    },
    widgets::virtual_list,
};

use super::guttered;
use crate::{
    Msg, ToolState,
    data::{Row, Tool},
    disk::{Disk, SHARE_SCALE},
    i18n::{ids, tr},
    keys,
    look::{Icon, category, fonts, icon, line, tokens},
};

pub const ROW_HEIGHT: f32 = 56.0;
const HEADER_HEIGHT: f32 = 36.0;
const SUMMARY_HEIGHT: f32 = 52.0;
const BREADCRUMB_HEIGHT: f32 = 44.0;
const ICON: f32 = 26.0;
const ROW_LEFT: f32 = 12.0;
const ROW_GAP: f32 = 10.0;
const DOTS_WIDTH: f32 = 44.0;
const DOT: f32 = 4.0;
const DOT_GAP: f32 = 4.0;
const SHARE_OPACITY: u8 = 28;
const SIZE_DECIMALS: usize = 2;
const CHEVRON: f32 = 14.0;
const SEGMENT_PADDING: f32 = 8.0;
const PERCENT_OF_SCALE: f32 = 100.0;

fn fixed(width: f32, height: f32) -> Size<Dimension> {
    Size {
        width: Dimension::Px(width),
        height: Dimension::Px(height),
    }
}

/// The line over the list: what the scan found, on the elevated color with a border.
pub fn summary(disk: &Disk) -> Element<Msg> {
    Element::container("disk-summary")
        .layout(LayoutStyle {
            direction: FlexDirection::Row,
            align_items: Align::Center,
            padding: Edges::symmetric(0.0, ROW_LEFT),
            size: Size {
                width: Dimension::Auto,
                height: Dimension::Px(SUMMARY_HEIGHT),
            },
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .style(Style {
            fill: Some(Token::new(color::SURFACE_VARIANT)),
            border: Some(Token::new(tokens::DIVIDER)),
            ..Style::default()
        })
        .child(line(
            "disk-summary-text".to_owned(),
            disk.summary.clone(),
            fonts::BODY_LG,
            color::ON_SURFACE_MUTED,
        ))
}

/// The path of the shown folder: every part takes back to it, the last one is in gold and bold.
pub fn breadcrumb(disk: &Disk) -> Element<Msg> {
    let segments = disk.breadcrumb(&tr(ids::DISK_USAGE_ALL));
    let last = segments.len() - 1;
    let items = segments.into_iter().enumerate().map(|(level, name)| {
        let current = level == last;
        let mut item = Element::new(keys::breadcrumb(level), Role::Button)
            .named(name.clone())
            .layout(LayoutStyle {
                direction: FlexDirection::Row,
                align_items: Align::Center,
                gap: 4.0,
                padding: Edges::symmetric(0.0, SEGMENT_PADDING),
                shrink: 0.0,
                ..LayoutStyle::default()
            })
            .cursor(Cursor::Pointer)
            .on_press(Msg::DiskUp(level));
        if level != 0 {
            item = item.child(icon(
                format!("{}-arrow", keys::breadcrumb(level)),
                Icon::ChevronRight,
                CHEVRON,
                color::ON_SURFACE_MUTED,
            ));
        }
        item.child(line(
            format!("{}-text", keys::breadcrumb(level)),
            name,
            if current { fonts::BODY_LG_BOLD } else { fonts::BODY_LG },
            if current {
                tokens::ACCENT_LIGHT
            } else {
                color::ON_SURFACE_MUTED
            },
        ))
    });
    Element::container(keys::BREADCRUMB)
        .layout(LayoutStyle {
            direction: FlexDirection::Row,
            align_items: Align::Center,
            padding: Edges::symmetric(0.0, SEGMENT_PADDING),
            size: Size {
                width: Dimension::Auto,
                height: Dimension::Px(BREADCRUMB_HEIGHT),
            },
            overflow_x: Overflow::ScrollHidden,
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .style(Style {
            fill: Some(Token::new(color::SURFACE)),
            ..Style::default()
        })
        .with_children(items)
}

fn dots(tool: Tool, index: usize) -> Element<Msg> {
    let dot = |dot: usize| {
        Element::container(format!("{}-dot-{dot}", keys::result_open(tool, index)))
            .layout(LayoutStyle {
                size: fixed(DOT, DOT),
                shrink: 0.0,
                ..LayoutStyle::default()
            })
            .style(Style {
                fill: Some(Token::new(color::ACCENT)),
                radius: Some(Token::new(radius::FULL)),
                ..Style::default()
            })
    };
    Element::new(keys::result_menu(tool, index), Role::Button)
        .named("Menu".to_owned())
        .layout(LayoutStyle {
            direction: FlexDirection::Column,
            align_items: Align::Center,
            justify: Justify::Center,
            gap: DOT_GAP,
            size: Size {
                width: Dimension::Px(DOTS_WIDTH),
                height: Dimension::Percent(100.0),
            },
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .cursor(Cursor::Pointer)
        .on_press(Msg::OpenMenu(tool, index))
        .with_children((0..3).map(dot))
}

fn icon_tint(row: &Row) -> &'static str {
    if row.dir {
        color::ACCENT
    } else {
        category::tint(row.category)
    }
}

fn share_fill(key: &str, row: &Row) -> Element<Msg> {
    let mut style = Style {
        fill: Some(Token::new(icon_tint(row))),
        ..Style::default()
    };
    style.effects.opacity = Some(SHARE_OPACITY);
    Element::container(format!("{key}-share"))
        .layout(LayoutStyle {
            position: Position::Absolute,
            inset: Edges {
                top: Some(0.0),
                left: Some(0.0),
                right: None,
                bottom: Some(0.0),
            },
            size: Size {
                width: Dimension::Percent(row.share as f32 * PERCENT_OF_SCALE / SHARE_SCALE as f32),
                height: Dimension::Auto,
            },
            ..LayoutStyle::default()
        })
        .style(style)
}

fn entry(tool: Tool, index: usize, row: &Row, key: &str) -> Element<Msg> {
    let fill = if index.is_multiple_of(2) {
        tokens::CARD
    } else {
        color::BACKGROUND
    };
    let glyph = if row.dir {
        Icon::NavFolder
    } else {
        category::icon(row.category)
    };
    let size = humansize::format_size(row.size, humansize::BINARY.decimal_places(SIZE_DECIMALS));
    let text = Element::container(keys::result_open(tool, index))
        .layout(LayoutStyle {
            direction: FlexDirection::Column,
            justify: Justify::Center,
            gap: 2.0,
            grow: 1.0,
            min_size: Size {
                width: Dimension::Px(0.0),
                height: Dimension::Auto,
            },
            ..LayoutStyle::default()
        })
        .child(line(
            format!("{key}-title"),
            &row.title,
            fonts::LABEL_LG,
            color::ON_SURFACE,
        ))
        .child(line(
            format!("{key}-detail"),
            &row.detail,
            fonts::BODY,
            color::ON_SURFACE_MUTED,
        ));
    let entry = Element::new(key.to_owned(), Role::Button)
        .named(row.title.clone())
        .layout(LayoutStyle {
            direction: FlexDirection::Row,
            align_items: Align::Center,
            gap: ROW_GAP,
            padding: Edges {
                top: 0.0,
                right: 0.0,
                bottom: 0.0,
                left: ROW_LEFT,
            },
            size: Size {
                width: Dimension::Auto,
                height: Dimension::Px(ROW_HEIGHT),
            },
            ..LayoutStyle::default()
        })
        .style(Style {
            fill: Some(Token::new(fill)),
            ..Style::default()
        })
        .child(share_fill(key, row))
        .child(icon(format!("{key}-kind"), glyph, ICON, icon_tint(row)))
        .child(text)
        .child(
            line(format!("{key}-size"), size, fonts::BODY_LG_BOLD, color::ON_SURFACE).layout(LayoutStyle {
                shrink: 0.0,
                ..LayoutStyle::default()
            }),
        );
    if row.inert {
        entry
    } else {
        // The whole row opens it, the size and the icon too; the dots keep their own menu.
        entry
            .cursor(Cursor::Pointer)
            .on_press(if row.dir {
                Msg::DiskEnter(index)
            } else {
                Msg::OpenMenu(tool, index)
            })
            .child(dots(tool, index))
    }
}

fn header(key: &str, title: &str) -> Element<Msg> {
    Element::container(key.to_owned())
        .layout(LayoutStyle {
            direction: FlexDirection::Row,
            align_items: Align::Center,
            padding: Edges::symmetric(0.0, ROW_LEFT),
            size: Size {
                width: Dimension::Auto,
                height: Dimension::Px(HEADER_HEIGHT),
            },
            ..LayoutStyle::default()
        })
        .style(Style {
            fill: Some(Token::new(tokens::ROW_HEADER)),
            ..Style::default()
        })
        .child(line(
            format!("{key}-text"),
            title,
            fonts::BODY_BOLD,
            color::ON_SURFACE_MUTED,
        ))
}

pub fn list(cx: &ViewCx, tool: Tool, state: &ToolState) -> Element<Msg> {
    let heights = state.row_heights(|row| if row.header { HEADER_HEIGHT } else { ROW_HEIGHT });
    virtual_list(cx, keys::results(tool), "Results", state.rows.len(), ROW_HEIGHT)
        .row_heights(&heights)
        .build(|index| {
            let key = keys::result_row(tool, index);
            match state.rows.get(index) {
                Some(row) if row.header => guttered(&key, header(&key, &row.title)),
                Some(row) => guttered(&key, entry(tool, index, row, &key)),
                None => Element::container(format!("{key}-missing")),
            }
        })
        .style(Style {
            fill: Some(Token::new(color::BACKGROUND)),
            ..Style::default()
        })
}
