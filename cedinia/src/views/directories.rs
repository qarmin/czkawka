//! The directories screen as Cedinia draws it: the included and excluded lists, the bar of three buttons under them and
//! the panels (volumes, custom paths) that open above that bar.

use std::path::Path;

use zelazo::{
    app::{Element, ViewCx},
    ir::{
        Align, CheckState, Cursor, Dimension, Edges, FlexDirection, Justify, LayoutStyle, Overflow, Role, Size, State,
        Style, Token,
        tokens::{color, radius},
    },
};

use super::{
    dirs_popups::{custom_row, path_edit, popup, volume_row},
    page,
};
use crate::{
    Cedinia, DirsPopup, Msg, PathList, Source,
    i18n::{ids, tr},
    keys,
    look::{self, Icon, card_row, circle_icon, fonts, icon, line, tokens, two_lines},
};

// The lists start 6 px short of the left edge and keep 12 px at the right for the scroll bar.
const LIST_LEFT: f32 = 6.0;
const LIST_GUTTER: f32 = 12.0;
const SECTION_HEIGHT: f32 = 32.0;
const ROW_MIN_HEIGHT: f32 = 52.0;
const COLOR_BAR: Size<Dimension> = Size {
    width: Dimension::Px(4.0),
    height: Dimension::Px(36.0),
};
const REFERENCE_SLOT: f32 = 36.0;
const REFERENCE_BOX: f32 = 22.0;
const REFERENCE_RING: f32 = 2.0;
const ROUND_BUTTON: f32 = 40.0;
const ROUND_ICON: f32 = 18.0;
const BAR_HEIGHT: f32 = 74.0;
const BAR_PADDING: f32 = 10.0;
const BAR_BUTTON: f32 = 52.0;
const EMPTY_INCLUDED: f32 = 80.0;
const EMPTY_EXCLUDED: f32 = 48.0;
const EMPTY_ICON: f32 = 28.0;

fn px(width: f32, height: f32) -> Size<Dimension> {
    Size {
        width: Dimension::Px(width),
        height: Dimension::Px(height),
    }
}

pub(super) fn divider(key: String) -> Element<Msg> {
    Element::container(key)
        .layout(LayoutStyle {
            size: Size {
                width: Dimension::Auto,
                height: Dimension::Px(1.0),
            },
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .style(Style {
            fill: Some(Token::new(tokens::DIVIDER)),
            ..Style::default()
        })
}

fn section(key: &str, text: &str) -> Element<Msg> {
    Element::container(key.to_owned())
        .layout(LayoutStyle {
            direction: FlexDirection::Column,
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .child(
            Element::container(format!("{key}-body"))
                .layout(LayoutStyle {
                    direction: FlexDirection::Row,
                    align_items: Align::Center,
                    padding: Edges::symmetric(0.0, LIST_LEFT),
                    size: Size {
                        width: Dimension::Auto,
                        height: Dimension::Px(SECTION_HEIGHT - 1.0),
                    },
                    ..LayoutStyle::default()
                })
                .style(Style {
                    fill: Some(Token::new(color::SURFACE_VARIANT)),
                    ..Style::default()
                })
                .child(line(
                    format!("{key}-text"),
                    text,
                    fonts::CAPTION_BOLD,
                    color::ON_SURFACE_MUTED,
                )),
        )
        .child(divider(format!("{key}-line")))
}

fn empty_message(which: PathList) -> Element<Msg> {
    let key = keys::list_empty(which);
    let height = if which == PathList::Included {
        EMPTY_INCLUDED
    } else {
        EMPTY_EXCLUDED
    };
    let mut column = Element::container(key.clone()).layout(LayoutStyle {
        direction: FlexDirection::Column,
        align_items: Align::Center,
        justify: Justify::Center,
        gap: 4.0,
        size: Size {
            width: Dimension::Auto,
            height: Dimension::Px(height),
        },
        shrink: 0.0,
        ..LayoutStyle::default()
    });
    if which == PathList::Included {
        column = column.child(icon(
            format!("{key}-icon"),
            Icon::FolderOpen,
            EMPTY_ICON,
            tokens::TEXT_DISABLED,
        ));
    }
    column.child(line(
        format!("{key}-text"),
        PathList::empty(),
        fonts::BODY,
        tokens::TEXT_DISABLED,
    ))
}

/// The box that marks a folder as referenced: a ring, with an R in it when on.
fn reference_box(key: &str, name: &str, on: bool, msg: Msg) -> Element<Msg> {
    let (ring, inside) = if on {
        (color::ACCENT, tokens::ACCENT_MUTED)
    } else {
        (tokens::TEXT_DISABLED, color::BACKGROUND)
    };
    let mut inner = Element::container(format!("{key}-inside"))
        .layout(LayoutStyle {
            size: px(
                REFERENCE_BOX - 2.0 * REFERENCE_RING,
                REFERENCE_BOX - 2.0 * REFERENCE_RING,
            ),
            align_items: Align::Center,
            justify: Justify::Center,
            ..LayoutStyle::default()
        })
        .style(Style {
            fill: Some(Token::new(inside)),
            radius: Some(Token::new(radius::SM)),
            ..Style::default()
        });
    if on {
        inner = inner.child(line(format!("{key}-r"), "R", fonts::CAPTION_BOLD, tokens::ACCENT_LIGHT));
    }
    Element::new(key, Role::Checkbox)
        .named(name.to_owned())
        .state(State {
            checked: Some(if on { CheckState::On } else { CheckState::Off }),
            ..State::default()
        })
        .layout(LayoutStyle {
            size: px(REFERENCE_SLOT, REFERENCE_BOX),
            shrink: 0.0,
            align_items: Align::Center,
            justify: Justify::Center,
            ..LayoutStyle::default()
        })
        .cursor(Cursor::Pointer)
        .on_press(msg)
        .child(
            Element::container(format!("{key}-ring"))
                .layout(LayoutStyle {
                    size: px(REFERENCE_BOX, REFERENCE_BOX),
                    align_items: Align::Center,
                    justify: Justify::Center,
                    ..LayoutStyle::default()
                })
                .style(Style {
                    fill: Some(Token::new(ring)),
                    radius: Some(Token::new(radius::SM)),
                    ..Style::default()
                })
                .child(inner),
        )
}

fn dir_row(app: &Cedinia, which: PathList, index: usize, path: &str) -> Element<Msg> {
    let key = keys::path_row(which, index);
    let included = which == PathList::Included;
    let missing = app.source == Source::Real && !Path::new(path).exists();
    let referenced = included && app.is_referenced(path);
    let bar_color = if missing {
        color::WARNING
    } else if included {
        color::SUCCESS
    } else {
        color::DANGER
    };
    let bar = Element::container(format!("{key}-bar"))
        .layout(LayoutStyle {
            size: COLOR_BAR,
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .style(Style {
            fill: Some(Token::new(bar_color)),
            radius: Some(Token::new(radius::SM)),
            ..Style::default()
        });
    let reference = included.then(|| {
        reference_box(
            &keys::path_reference(index),
            &tr(ids::DIRECTORIES_REFERENCED_TOOLTIP),
            referenced,
            Msg::ToggleReferenced(index),
        )
    });
    let mut text = Element::container(format!("{key}-text"))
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
        .child(Element::text(format!("{key}-path"), path.to_owned()).style(Style {
            typography: Some(Token::new(fonts::BODY_LG)),
            foreground: Some(Token::new(if missing {
                color::ON_SURFACE_MUTED
            } else {
                color::ON_SURFACE
            })),
            ..Style::default()
        }));
    if missing {
        text = text.child(line(
            format!("{key}-missing"),
            tr(ids::PATH_EDIT_NOT_EXISTS),
            fonts::MICRO,
            color::WARNING,
        ));
    }
    if referenced {
        text = text.child(line(
            format!("{key}-referenced"),
            tr(ids::DIRECTORIES_REFERENCED_TOOLTIP),
            fonts::MICRO,
            tokens::ACCENT_LIGHT,
        ));
    }
    let open = circle_icon(
        &keys::path_open(which, index),
        &format!("{} {path}", tr(ids::DIR_OPEN_FOLDER)),
        Icon::ExternalLink,
        ROUND_BUTTON,
        ROUND_ICON,
        color::ON_SURFACE_MUTED,
        Msg::OpenPath(which, index),
    );
    let remove = circle_icon(
        &keys::path_remove(which, index),
        &format!("{} {path}", tr(ids::DELETE)),
        Icon::Close,
        ROUND_BUTTON,
        ROUND_ICON,
        color::DANGER,
        Msg::RemovePath(which, index),
    );
    Element::container(key.clone())
        .layout(LayoutStyle {
            direction: FlexDirection::Column,
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .child(
            Element::container(format!("{key}-line"))
                .layout(LayoutStyle {
                    direction: FlexDirection::Row,
                    align_items: Align::Center,
                    gap: 8.0,
                    padding: Edges {
                        top: 6.0,
                        right: 8.0,
                        bottom: 6.0,
                        left: LIST_LEFT,
                    },
                    min_size: Size {
                        width: Dimension::Auto,
                        height: Dimension::Px(ROW_MIN_HEIGHT - 1.0),
                    },
                    ..LayoutStyle::default()
                })
                .with_children(std::iter::once(bar).chain(reference).chain([text, open, remove])),
        )
        .child(divider(format!("{key}-divider")))
}

fn list(app: &Cedinia, which: PathList) -> Vec<Element<Msg>> {
    let (key, title) = match which {
        PathList::Included => (keys::list_title(which), tr(ids::DIRECTORIES_INCLUDE_SECTION_HEADER)),
        PathList::Excluded => (keys::list_title(which), tr(ids::DIRECTORIES_EXCLUDE_SECTION_HEADER)),
    };
    let paths = app.paths(which);
    let mut children = vec![section(&key, &title)];
    if paths.is_empty() {
        children.push(empty_message(which));
    }
    children.extend(
        paths
            .iter()
            .enumerate()
            .map(|(index, path)| dir_row(app, which, index, path)),
    );
    children
}

fn bar_button(key: &str, label: &str, active: bool, msg: Msg) -> Element<Msg> {
    let (fill, tint) = if active {
        (tokens::ACCENT_MUTED, tokens::ACCENT_LIGHT)
    } else {
        (color::SURFACE_VARIANT, color::ON_SURFACE)
    };
    look::sized_button(key, label, fill, tint, BAR_BUTTON, true, msg)
}

fn button_bar(app: &Cedinia) -> Element<Msg> {
    Element::container(keys::DIRS_BAR)
        .layout(LayoutStyle {
            direction: FlexDirection::Row,
            align_items: Align::Center,
            gap: BAR_PADDING,
            padding: Edges::all(BAR_PADDING),
            size: Size {
                width: Dimension::Auto,
                height: Dimension::Auto,
            },
            min_size: Size {
                width: Dimension::Auto,
                height: Dimension::Px(BAR_HEIGHT),
            },
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .style(Style {
            fill: Some(Token::new(color::SURFACE)),
            border: Some(Token::new(tokens::DIVIDER)),
            ..Style::default()
        })
        .with_children([
            bar_button(
                keys::DIRS_VOLUMES_BUTTON,
                &tr(ids::DIRECTORIES_VOLUME_HEADER),
                app.dirs_popup == Some(DirsPopup::Volumes),
                Msg::ToggleDirsPopup(DirsPopup::Volumes),
            ),
            bar_button(
                keys::DIRS_CUSTOM_BUTTON,
                &tr(ids::DIRECTORIES_CUSTOM_PATHS),
                app.dirs_popup == Some(DirsPopup::CustomPaths),
                Msg::ToggleDirsPopup(DirsPopup::CustomPaths),
            ),
            bar_button(
                keys::DIR_CHECK_OPEN,
                &tr(ids::DIRECTORIES_CHECK_BUTTON),
                app.dir_check.is_some(),
                Msg::OpenDirCheck,
            ),
        ])
}

pub fn directories(app: &Cedinia, cx: &ViewCx) -> Element<Msg> {
    let access = (app.files_access == Some(false)).then(|| {
        card_row(
            keys::FILES_ACCESS,
            &tr(ids::PERMISSION_TITLE),
            Msg::RequestFilesAccess,
            [two_lines(
                keys::FILES_ACCESS_GRANT,
                &tr(ids::PERMISSION_TITLE),
                &tr(ids::PERMISSION_BODY),
            )],
        )
    });
    let notice = app
        .notice
        .as_ref()
        .map(|text| line(keys::NOTICE.to_owned(), text.clone(), fonts::CAPTION, color::DANGER));
    let lists = Element::container(keys::DIRECTORIES_BODY)
        .layout(LayoutStyle {
            direction: FlexDirection::Column,
            overflow_y: Overflow::Scroll,
            grow: 1.0,
            basis: Dimension::Px(0.0),
            padding: Edges {
                top: 0.0,
                right: LIST_GUTTER,
                bottom: 0.0,
                left: 0.0,
            },
            ..LayoutStyle::default()
        })
        .with_children(access)
        .with_children(notice)
        .with_children(list(app, PathList::Included))
        .with_children(list(app, PathList::Excluded));
    let mut children = vec![lists, button_bar(app)];
    match app.dirs_popup {
        Some(DirsPopup::Volumes) => children.push(popup(
            &tr(ids::DIRECTORIES_VOLUME_HEADER),
            Icon::Save,
            app.volumes
                .iter()
                .enumerate()
                .map(|(index, volume)| volume_row(app, index, volume))
                .collect(),
        )),
        Some(DirsPopup::CustomPaths) => children.push(popup(
            &tr(ids::DIRECTORIES_CUSTOM_PATHS),
            Icon::Folder,
            app.volumes
                .iter()
                .enumerate()
                .map(|(index, volume)| custom_row(index, volume))
                .collect(),
        )),
        None => {}
    }
    if let Some(which) = app.path_edit {
        children.push(path_edit(app, cx, which));
    }
    page(cx, keys::DIRECTORIES, children)
}
