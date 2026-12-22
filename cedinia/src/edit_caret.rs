//! What a focused text field shows for touch editing: a handle under the caret, or under both ends of a selection,
//! that a finger drags, and the place the edit toolbar floats at. The geometry is the one of the field's own caret
//! and selection marks: the shaped offsets of its text, its left padding and its scroll.

use std::sync::Arc;

use zelazo::{
    app::{Element, ViewCx},
    behavior::nearest_boundary,
    ir::{
        Align, Anchor, AnchorAlign, AnchorSide, Dimension, Edges, FlexDirection, Justify, Layer, LayoutStyle, Position,
        Size, Style, Token,
        tokens::{color, radius},
    },
    widgets::FieldLook,
};

use crate::Msg;

const HANDLE_TARGET: f32 = 44.0;
const HANDLE_DOT: f32 = 16.0;
const MARKER_WIDTH: f32 = 1.0;

/// Which end of the selection a handle moves; the handle of the caret stays the caret's when it passes the anchor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum End {
    Anchor,
    Caret,
}

impl End {
    const fn slug(self) -> &'static str {
        match self {
            Self::Anchor => "anchor",
            Self::Caret => "caret",
        }
    }
}

pub fn handle_key(field: &str, end: End) -> String {
    format!("{field}-handle-{}", end.slug())
}

pub fn marker_key(field: &str) -> String {
    format!("{field}-edit-anchor")
}

/// The text of a field as touch editing sees it: where each char boundary stands in the field.
pub struct Line {
    offsets: Arc<[f32]>,
    /// Add to an offset of the text to get its place in the field.
    shift: f32,
    pad_top: f32,
    height: f32,
    width: f32,
    chars: usize,
}

impl Line {
    pub fn of(cx: &ViewCx, key: &str, value: &str, look: &FieldLook) -> Option<Self> {
        let offsets = cx.caret_offsets(value, look.typography.as_str())?;
        let chars = value.chars().count();
        (offsets.len() > chars).then(|| Self {
            offsets,
            shift: look.padding.left - cx.scroll(key).x as f32,
            pad_top: look.padding.top,
            height: look.height - look.padding.top - look.padding.bottom,
            width: cx.viewport(key).map_or(f32::MAX, |size| size.width),
            chars,
        })
    }

    pub const fn chars(&self) -> usize {
        self.chars
    }

    fn at(&self, index: usize) -> f32 {
        self.shift + self.offsets.get(index).copied().unwrap_or_default()
    }

    /// The char boundary nearest to a place in the field.
    fn index_at(&self, x: f32) -> usize {
        nearest_boundary(self.offsets.get(..=self.chars).unwrap_or(&self.offsets), x - self.shift)
    }

    /// Where a dragged handle reaches: past an edge of the field it goes one char beyond what shows there, so the
    /// field scrolls on with the finger instead of jumping to the text its distance would name.
    fn reach(&self, x: f32) -> usize {
        if x > self.width {
            (self.index_at(self.width) + 1).min(self.chars)
        } else if x < 0.0 {
            self.index_at(0.0).saturating_sub(1)
        } else {
            self.index_at(x)
        }
    }

    /// An invisible box over the line from char `from` to char `to`, which what floats at it is anchored to; kept in
    /// the part of the field that shows, so a caret scrolled out of view takes its toolbar and handle with it.
    pub fn marker(&self, field: &str, from: usize, to: usize) -> Element<Msg> {
        let left = self.at(from.min(to)).max(0.0);
        let right = self.at(from.max(to)).min(self.width).max(left);
        Element::container(marker_key(field)).layout(LayoutStyle {
            position: Position::Absolute,
            inset: Edges {
                left: Some(left),
                top: Some(self.pad_top),
                right: None,
                bottom: None,
            },
            size: Size {
                width: Dimension::Px((right - left).max(MARKER_WIDTH)),
                height: Dimension::Px(self.height),
            },
            ..LayoutStyle::default()
        })
    }

    /// A handle under char `index` of the field `key`, as a marker of its own with the handle anchored below it.
    /// Dragging it selects up to the char under the finger, with `other` the char at the opposite end.
    pub fn handle(&self, field: &str, end: End, index: usize, other: usize) -> Element<Msg> {
        let key = field.to_owned();
        let left = self.at(index) - HANDLE_TARGET / 2.0;
        let this = self.clone_geometry();
        let selecting = other != index;
        let handle = Element::container(handle_key(field, end))
            .layout(LayoutStyle {
                direction: FlexDirection::Row,
                align_items: Align::Start,
                justify: Justify::Center,
                size: Size {
                    width: Dimension::Px(HANDLE_TARGET),
                    height: Dimension::Px(HANDLE_TARGET),
                },
                shrink: 0.0,
                ..LayoutStyle::default()
            })
            .layer(Layer::Popup)
            .anchored(Anchor {
                gap: 0.0,
                margin: 0.0,
                ..Anchor::new(AnchorSide::Bottom).align(AnchorAlign::Center)
            })
            .keeps_focus()
            .on_drag(move |drag| {
                let reached = this.reach(left + drag.x);
                if !selecting {
                    return Msg::EditSelect(key.clone(), reached, reached);
                }
                let reached = apart(reached, other, this.chars);
                match end {
                    End::Caret => Msg::EditSelect(key.clone(), other, reached),
                    End::Anchor => Msg::EditSelect(key.clone(), reached, other),
                }
            })
            .child(
                Element::container(format!("{}-dot", handle_key(field, end)))
                    .layout(dot())
                    .style(dot_style()),
            );
        self.marker(&format!("{field}-{}", end.slug()), index, index)
            .child(handle)
    }

    fn clone_geometry(&self) -> Self {
        Self {
            offsets: Arc::clone(&self.offsets),
            ..*self
        }
    }
}

/// A selection handle never closes the selection it belongs to: a dragged end stops a char short of the other.
fn apart(reached: usize, other: usize, chars: usize) -> usize {
    if reached == other {
        if other > 0 { other - 1 } else { (other + 1).min(chars) }
    } else {
        reached
    }
}

fn dot() -> LayoutStyle {
    LayoutStyle {
        size: Size {
            width: Dimension::Px(HANDLE_DOT),
            height: Dimension::Px(HANDLE_DOT),
        },
        ..LayoutStyle::default()
    }
}

fn dot_style() -> Style {
    Style {
        fill: Some(Token::new(color::ACCENT)),
        radius: Some(Token::new(radius::FULL)),
        ..Style::default()
    }
}
