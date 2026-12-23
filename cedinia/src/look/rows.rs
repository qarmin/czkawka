//! Rows made of text and small round icon buttons: the directories and the volumes.

use zelazo::{
    app::Element,
    ir::{Align, Cursor, Dimension, LayoutStyle, Role, Size},
};

use super::icons::{Icon, icon};

/// A round button with no background, only an icon: the open and remove buttons of a directory row.
pub fn circle_icon<Msg: Clone + Send + Sync + 'static>(
    key: &str,
    name: &str,
    glyph: Icon,
    size: f32,
    icon_size: f32,
    tint: &'static str,
    msg: Msg,
) -> Element<Msg> {
    Element::new(key, Role::Button)
        .named(name.to_owned())
        .layout(LayoutStyle {
            size: Size {
                width: Dimension::Px(size),
                height: Dimension::Px(size),
            },
            shrink: 0.0,
            align_items: Align::Center,
            justify: zelazo::ir::Justify::Center,
            ..LayoutStyle::default()
        })
        .cursor(Cursor::Pointer)
        .on_press(msg)
        .child(icon(format!("{key}-icon"), glyph, icon_size, tint))
}
