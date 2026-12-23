//! The dialogs of Cedinia: a dimmed screen with a card in the middle, as its `ScrimDialog` draws them.

use zelazo::{
    app::Element,
    ir::{
        Align, Dimension, Edges, FlexDirection, Justify, Layer, LayoutStyle, Position, Role, Size, Style, Token,
        tokens::color,
    },
};

use super::{
    chrome::{BAR_HEIGHT, NAV_HEIGHT},
    tokens,
};

/// What a dialog card looks like: the sizes and colors that Cedinia's dialogs differ in.
#[derive(Clone, Copy, Debug)]
pub struct DialogLook {
    pub max_width: f32,
    /// Both sides together: the room the card leaves at the edges of a narrow screen.
    pub side_margin: f32,
    pub radius: &'static str,
    pub padding: f32,
    pub spacing: f32,
    pub fill: &'static str,
    pub scrim: &'static str,
    pub bordered: bool,
    /// `Layer::Modal` blocks the whole window; `Layer::Base` keeps what is drawn after the dialog (the bottom nav) usable.
    pub layer: Layer,
}

impl DialogLook {
    /// The sheets that list the ways to select, and the one of a row.
    pub const SHEET: Self = Self {
        max_width: 300.0,
        side_margin: 48.0,
        radius: tokens::RADIUS_DIALOG_MEDIUM,
        padding: 12.0,
        spacing: 6.0,
        fill: color::SURFACE_VARIANT,
        scrim: tokens::SCRIM,
        bordered: false,
        layer: Layer::Modal,
    };
    /// The confirmation before something is deleted.
    pub const CONFIRM: Self = Self {
        max_width: 400.0,
        side_margin: 32.0,
        radius: tokens::RADIUS_DIALOG_MEDIUM,
        padding: 20.0,
        spacing: 12.0,
        fill: color::SURFACE_VARIANT,
        scrim: tokens::SCRIM_STRONG,
        bordered: false,
        layer: Layer::Modal,
    };
    /// The panels of the directories screen: the statistics and the path to add.
    pub const PANEL: Self = Self {
        max_width: 420.0,
        side_margin: 32.0,
        radius: tokens::RADIUS_DIALOG_SMALL,
        padding: 16.0,
        spacing: 10.0,
        fill: color::SURFACE,
        scrim: tokens::SHADOW_SMALL,
        bordered: false,
        layer: Layer::Base,
    };
}

/// The card of a dialog over a dimmed screen. The backdrop covers only the content between the bars, and is a modal layer: nothing behind it takes a press.
pub fn dialog_card<Msg>(
    key: &str,
    name: &str,
    look: DialogLook,
    children: impl IntoIterator<Item = Element<Msg>>,
) -> Element<Msg> {
    let card = Element::new(key, Role::Dialog)
        .named(name.to_owned())
        .layout(LayoutStyle {
            direction: FlexDirection::Column,
            gap: look.spacing,
            padding: Edges::all(look.padding),
            size: Size {
                width: Dimension::Percent(100.0),
                height: Dimension::Auto,
            },
            max_size: Size {
                width: Dimension::Px(look.max_width),
                height: Dimension::Auto,
            },
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .style(Style {
            fill: Some(Token::new(look.fill)),
            border: look.bordered.then(|| Token::new(tokens::DIVIDER)),
            radius: Some(Token::new(look.radius)),
            ..Style::default()
        })
        .with_children(children);
    Element::container(format!("{key}-backdrop"))
        .layer(look.layer)
        .keeps_focus()
        .layout(LayoutStyle {
            position: Position::Absolute,
            inset: Edges {
                top: Some(BAR_HEIGHT),
                right: Some(0.0),
                bottom: Some(NAV_HEIGHT),
                left: Some(0.0),
            },
            direction: FlexDirection::Column,
            justify: Justify::Center,
            align_items: Align::Center,
            padding: Edges::symmetric(0.0, look.side_margin / 2.0),
            ..LayoutStyle::default()
        })
        .style(Style {
            fill: Some(Token::new(look.scrim)),
            ..Style::default()
        })
        .child(card)
}
