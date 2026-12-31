//! Fluent's combo box: the value and a chevron on a button; pressed, a list of every value opens under it, the
//! chosen one marked with an accent bar. A press outside or Escape closes the list without a choice.

use std::sync::Arc;

use zelazo::{
    app::{Element, Key},
    ir::{
        Align, Cursor, Dimension, Edges, FlexDirection, Justify, Layer, LayoutStyle, Overflow, Position, Role, Size,
        State, Style, Token,
        tokens::{color, radius, typography},
    },
};

use crate::widgets::{
    controls::{dimmed_when_pressed, fixed, style, text},
    icons::{Icon, source_in},
    tokens,
};

pub const HEIGHT: f32 = 28.0;
const ITEM: f32 = 28.0;
const CHEVRON_WIDTH: f32 = 12.0;
const CHEVRON_HEIGHT: f32 = 8.0;
/// The list shows this many values at most and scrolls for the rest.
const SHOWN: usize = 8;

/// One combo box: its key, the values, which one is chosen and whether its list is open.
pub struct Combo<'a> {
    pub key: &'a str,
    pub values: &'a [&'a str],
    pub chosen: usize,
    pub open: bool,
    /// The box's height: [`HEIGHT`] in the settings, a little more in the tool settings popup.
    pub height: f32,
    /// Greyed out and not opening.
    pub disabled: bool,
}

fn chevron<Msg>(key: String, disabled: bool) -> Element<Msg> {
    let token = if disabled {
        tokens::COMBO_CHEVRON_DISABLED
    } else {
        tokens::COMBO_CHEVRON
    };
    Element::image(key, source_in(Icon::Dropdown, CHEVRON_WIDTH, CHEVRON_HEIGHT))
        .layout(LayoutStyle {
            size: fixed(CHEVRON_WIDTH, CHEVRON_HEIGHT),
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .style(Style {
            foreground: Some(Token::new(token)),
            ..Style::default().part()
        })
}

fn item<Msg: Clone + 'static>(key: &str, label: &str, chosen: bool, msg: Msg) -> Element<Msg> {
    let mut item = Element::new(key, Role::ListItem)
        .named(label.to_owned())
        .state(State {
            selected: chosen,
            ..State::default()
        })
        .layout(LayoutStyle {
            size: Size {
                width: Dimension::Auto,
                height: Dimension::Px(ITEM),
            },
            align_items: Align::Center,
            padding: Edges::symmetric(0.0, 11.0),
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .style(style(Some(tokens::TAB_ITEM), None, Some(radius::SM)))
        .cursor(Cursor::Pointer)
        .on_press(msg)
        .child(text(format!("{key}-label"), label, typography::BODY, color::ON_SURFACE));
    if chosen {
        item = item.child(
            Element::container(format!("{key}-marker"))
                .layout(LayoutStyle {
                    position: Position::Absolute,
                    inset: Edges {
                        top: Some((ITEM - 16.0) / 2.0),
                        left: Some(1.0),
                        right: None,
                        bottom: None,
                    },
                    size: fixed(3.0, 16.0),
                    ..LayoutStyle::default()
                })
                .style(style(Some(color::ACCENT), None, Some(radius::FULL))),
        );
    }
    item
}

impl Combo<'_> {
    /// `toggle` opens and closes the list, `close` closes it from outside, `choose(index)` picks a value.
    pub fn view<Msg: Clone + Send + Sync + 'static>(
        &self,
        toggle: Msg,
        close: Msg,
        choose: impl Fn(usize) -> Msg + Send + Sync + 'static,
    ) -> Element<Msg> {
        let key = self.key;
        let value = self.values.get(self.chosen).copied().unwrap_or("");
        let mut combo = Element::new(key.to_owned(), Role::ComboBox)
            .named(value.to_owned())
            .state(State {
                expanded: Some(self.open),
                ..State::default()
            })
            .layout(LayoutStyle {
                grow: 1.0,
                align_items: Align::Center,
                justify: Justify::SpaceBetween,
                padding: Edges::symmetric(0.0, 11.0),
                size: Size {
                    width: Dimension::Auto,
                    height: Dimension::Px(self.height),
                },
                ..LayoutStyle::default()
            })
            .style(style(
                Some(if self.disabled {
                    tokens::COMBO_FILL_DISABLED
                } else {
                    tokens::COMBO_FILL
                }),
                Some(if self.disabled {
                    tokens::COMBO_BORDER_DISABLED
                } else {
                    tokens::COMBO_BORDER
                }),
                Some(radius::SM),
            ))
            .child(dimmed_when_pressed(
                format!("{key}-value"),
                value,
                typography::BODY,
                if self.disabled {
                    tokens::COMBO_TEXT_DISABLED
                } else {
                    color::ON_SURFACE
                },
            ))
            .child(chevron(format!("{key}-chevron"), self.disabled));
        if !self.disabled {
            combo = combo.cursor(Cursor::Pointer).on_press(toggle);
        }
        if self.open {
            let choose = Arc::new(choose);
            let items = self.values.iter().enumerate().map(|(index, label)| {
                item(
                    &format!("{key}-item-{index}"),
                    label,
                    index == self.chosen,
                    choose(index),
                )
            });
            let height = self.values.len().min(SHOWN) as f32 * ITEM + 6.0;
            let escape = close.clone();
            combo = combo.child(
                Element::new(format!("{key}-list"), Role::List)
                    .named(format!("{value} choices"))
                    .layer(Layer::Keyboard)
                    .layout(LayoutStyle {
                        position: Position::Absolute,
                        inset: Edges {
                            top: Some(self.height + 2.0),
                            left: Some(0.0),
                            right: None,
                            bottom: None,
                        },
                        // As wide as the longest value, never narrower than the box: a short box with long values
                        // (the repair level in a dialog) would otherwise clip them.
                        size: Size {
                            width: Dimension::Auto,
                            height: Dimension::Px(height),
                        },
                        min_size: Size {
                            width: Dimension::Percent(100.0),
                            height: Dimension::Auto,
                        },
                        direction: FlexDirection::Column,
                        padding: Edges::symmetric(3.0, 3.0),
                        overflow_x: Overflow::Clip,
                        overflow_y: Overflow::Scroll,
                        ..LayoutStyle::default()
                    })
                    .style(style(
                        Some(tokens::POPUP),
                        Some(tokens::DIALOG_BORDER),
                        Some(radius::MD),
                    ))
                    .on_press_outside(close)
                    .on_key(move |key, _| (key == Key::Escape).then(|| escape.clone()))
                    .with_children(items),
            );
        }
        combo
    }
}
