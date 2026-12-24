//! The screens: one module each, built from the state of the application.

mod compare;
mod compare_stage;
mod compare_strip;
mod diag_dialogs;
mod dir_check;
mod directories;
mod dirs_popups;
mod disk;
mod gallery;
mod home;
mod info;
mod licenses;
mod results;
mod search;
mod settings;
mod sheets;

pub use compare::compare;
pub use diag_dialogs::{access_dialog, clear_dialog, logs_dialog, permission_dialog};
pub use dir_check::dir_check_dialog;
pub use directories::directories;
pub use home::home;
pub(crate) use home::style as tool_style;
pub use licenses::licenses_popup;
pub use results::{scan_strip, tool};
pub use settings::settings;
pub use sheets::{
    batch_dialog, delete_dialog, deselection_sheet, disk_delete_dialog, failures_dialog, fix_dialog, row_menu,
    selection_sheet, stopping_dialog,
};
use zelazo::{
    app::{Element, ViewCx},
    ir::{Dimension, Edges, FlexDirection, LayoutStyle, Size},
};

/// A screen between the top bar and the bottom bar: the room they leave, with the safe area at the sides. Anything that
/// floats over it (the scan button, a panel) is a child too, placed absolutely.
pub fn page<Msg>(cx: &ViewCx, key: &str, children: impl IntoIterator<Item = Element<Msg>>) -> Element<Msg> {
    let covered = cx.safe_area();
    Element::container(key)
        .layout(LayoutStyle {
            direction: FlexDirection::Column,
            grow: 1.0,
            basis: Dimension::Px(0.0),
            min_size: Size {
                width: Dimension::Px(0.0),
                height: Dimension::Px(0.0),
            },
            padding: Edges {
                top: 0.0,
                right: covered.right,
                bottom: 0.0,
                left: covered.left,
            },
            ..LayoutStyle::default()
        })
        .with_children(children)
}

/// The width kept at the right for the scroll bar: the rows end before it.
const LIST_GUTTER: f32 = 12.0;

/// A row of a list with the room for the scroll bar at its right.
pub fn guttered<Msg>(key: &str, row: Element<Msg>) -> Element<Msg> {
    Element::container(format!("{key}-gutter"))
        .layout(LayoutStyle {
            direction: FlexDirection::Column,
            margin: Edges {
                top: 0.0,
                right: LIST_GUTTER,
                bottom: 0.0,
                left: 0.0,
            },
            ..LayoutStyle::default()
        })
        .child(row)
}
