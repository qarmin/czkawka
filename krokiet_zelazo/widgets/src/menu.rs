//! Krokiet's popup menus: a column of grey buttons on the popup background (Select, Sort), and the right-click menu
//! with a thin border and dim bars between its groups. A press outside or Escape closes them.

use zelazo::{
    app::{Element, Key},
    ir::{
        Align, Cursor, Edges, FlexDirection, Layer, LayoutStyle, Overflow, Position, Role, Style, TextAlign,
        TextOverflow, Token,
        tokens::{color, radius, typography},
    },
};

use crate::{
    controls::{absolute, fixed, style, text_line},
    tokens,
};

pub const ITEM: f32 = 28.0;
const ITEM_PAD: f32 = 12.0;
const CONTEXT_ITEM_PAD: f32 = 8.0;
/// The bar between two groups of the right-click menu.
pub const DIVIDER: f32 = 5.0;

/// Slint paints the frame's border over its items, which fill the whole frame; a last child covering it does the same.
fn border_overlay<Msg>(key: &str) -> Element<Msg> {
    let edge = Some(0.0);
    Element::container(format!("{key}-border"))
        .layout(LayoutStyle {
            position: Position::Absolute,
            inset: Edges {
                top: edge,
                right: edge,
                bottom: edge,
                left: edge,
            },
            ..LayoutStyle::default()
        })
        .style(style(None, Some(tokens::DIALOG_BORDER), Some(radius::MD)))
}

pub fn item<Msg: Clone + 'static>(key: String, label: &str, width: f32, msg: Msg) -> Element<Msg> {
    let label_key = format!("{key}-label");
    Element::new(key, Role::MenuItem)
        .named(label.to_owned())
        .layout(LayoutStyle {
            size: fixed(width, ITEM),
            padding: Edges::symmetric(0.0, ITEM_PAD),
            align_items: Align::Center,
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .style(style(
            Some(tokens::MENU_ITEM),
            Some(tokens::MENU_ITEM_BORDER),
            Some(radius::SM),
        ))
        .cursor(Cursor::Pointer)
        .on_press(msg)
        .child(
            text_line(label_key, label, typography::BODY, color::ON_SURFACE)
                .style(
                    Style {
                        typography: Some(Token::new(typography::BODY)),
                        foreground: Some(Token::new(color::ON_SURFACE)),
                        ..Style::default()
                    }
                    .text_overflow(TextOverflow::Clip)
                    .text_align(TextAlign::Center)
                    .part(),
                )
                .layout(LayoutStyle {
                    grow: 1.0,
                    shrink: 0.0,
                    ..LayoutStyle::default()
                }),
        )
}

/// A row of the right-click menu: the text at the left, no frame, a faint fill under the pointer, red when it destroys.
pub fn context_item<Msg: Clone + 'static>(
    key: String,
    label: &str,
    width: f32,
    destructive: bool,
    msg: Msg,
) -> Element<Msg> {
    let label_key = format!("{key}-label");
    let foreground = if destructive {
        tokens::DESTRUCTIVE
    } else {
        color::ON_SURFACE
    };
    Element::new(key, Role::MenuItem)
        .named(label.to_owned())
        .layout(LayoutStyle {
            size: fixed(width, ITEM),
            padding: Edges::symmetric(0.0, CONTEXT_ITEM_PAD),
            align_items: Align::Center,
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .style(style(Some(tokens::MENU_ROW), None, Some(radius::SM)))
        .cursor(Cursor::Pointer)
        .on_press(msg)
        .child(
            text_line(label_key, label, typography::BODY, foreground)
                .style(
                    Style {
                        typography: Some(Token::new(typography::BODY)),
                        foreground: Some(Token::new(foreground)),
                        ..Style::default()
                    }
                    .text_overflow(TextOverflow::Ellipsis)
                    .part(),
                )
                .layout(LayoutStyle {
                    grow: 1.0,
                    ..LayoutStyle::default()
                }),
        )
}

fn popup<Msg: Clone + Send + Sync + 'static>(key: &str, name: &str, close: Msg) -> Element<Msg> {
    let escape = close.clone();
    Element::new(key, Role::Menu)
        .named(name.to_owned())
        .layer(Layer::Popup)
        .on_press_outside(close)
        .on_key(move |key, _| (key == Key::Escape).then(|| escape.clone()))
}

/// A column of items `gap` apart on the popup background, `left`, `top` from its parent's corner.
pub fn menu<Msg: Clone + Send + Sync + 'static>(
    key: &str,
    (left, top): (f32, f32),
    width: f32,
    gap: f32,
    items: Vec<Element<Msg>>,
    close: Msg,
) -> Element<Msg> {
    let height = items.len() as f32 * (ITEM + gap) - gap;
    popup(key, key, close)
        .layout(LayoutStyle {
            direction: FlexDirection::Column,
            gap,
            overflow_x: Overflow::Clip,
            overflow_y: Overflow::Clip,
            ..absolute(left, top, width, height)
        })
        .style(style(Some(tokens::POPUP), None, Some(radius::MD)))
        .with_children(items)
}

/// The right-click menu: groups of items with a dim bar between them, framed, at `left`, `top`.
pub fn context_menu<Msg: Clone + Send + Sync + 'static>(
    key: &str,
    name: &str,
    (left, top): (f32, f32),
    width: f32,
    groups: Vec<Vec<Element<Msg>>>,
    close: Msg,
) -> Element<Msg> {
    let count = groups.len();
    let rows: usize = groups.iter().map(Vec::len).sum();
    let height = rows as f32 * ITEM + count.saturating_sub(1) as f32 * DIVIDER;
    let mut children = Vec::new();
    for (index, group) in groups.into_iter().enumerate() {
        if index > 0 {
            children.push(
                Element::container(format!("{key}-divider-{index}"))
                    .layout(LayoutStyle {
                        size: fixed(width, DIVIDER),
                        shrink: 0.0,
                        ..LayoutStyle::default()
                    })
                    .style(style(Some(tokens::DIVIDER_BAR), None, None)),
            );
        }
        children.extend(group);
    }
    popup(key, name, close)
        .layout(LayoutStyle {
            direction: FlexDirection::Column,
            overflow_x: Overflow::Clip,
            overflow_y: Overflow::Clip,
            ..absolute(left, top, width, height)
        })
        .style(style(Some(tokens::POPUP), None, Some(radius::MD)))
        // Opened on a row near the bottom or the right edge, it moves into the window, as Slint's popup does.
        .kept_in_window()
        .with_children(children)
        .child(border_overlay(key))
}
