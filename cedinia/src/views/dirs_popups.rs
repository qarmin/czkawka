//! The panels over the directories screen: the volumes, the custom paths and the field of a path to add.

use zelazo::{
    app::{Element, ViewCx},
    ir::{
        Align, Cursor, Dimension, Edges, FlexDirection, Justify, LayoutStyle, Overflow, Position, Role, Size, Style,
        Token,
        tokens::{color, radius},
    },
    widgets::{ElementExt, FieldLook, text_input},
};

use super::directories::divider;
use crate::{
    Cedinia, Msg, PathList, Volume,
    dirs::{self, PathKind},
    edit_menu,
    i18n::{ids, tr},
    keys,
    look::{self, Icon, circle_icon, fonts, icon, line, tokens},
};

const PATH_STATUS_ICON: f32 = 16.0;
const BAR_HEIGHT: f32 = 74.0;
const BAR_BUTTON: f32 = 52.0;
const POPUP_TITLE: f32 = 44.0;
const POPUP_CLOSE: f32 = 36.0;
const POPUP_CLOSE_ICON: f32 = 16.0;
const VOLUME_ROW: f32 = 64.0;
const CUSTOM_ROW: f32 = 72.0;
const PICK_BUTTON: f32 = 42.0;
const VOLUME_BUTTON: f32 = 32.0;
const POPUP_MAX_HEIGHT_PERCENT: f32 = 85.0;

fn px(width: f32, height: f32) -> Size<Dimension> {
    Size {
        width: Dimension::Px(width),
        height: Dimension::Px(height),
    }
}

pub(super) fn popup(title: &str, glyph: Icon, rows: Vec<Element<Msg>>) -> Element<Msg> {
    let title_bar = Element::container(format!("{}-title", keys::DIRS_POPUP))
        .layout(LayoutStyle {
            direction: FlexDirection::Row,
            align_items: Align::Center,
            gap: 8.0,
            padding: Edges {
                top: 0.0,
                right: 8.0,
                bottom: 0.0,
                left: 16.0,
            },
            size: Size {
                width: Dimension::Auto,
                height: Dimension::Px(POPUP_TITLE),
            },
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .style(Style {
            fill: Some(Token::new(color::SURFACE)),
            ..Style::default()
        })
        .child(icon(
            format!("{}-icon", keys::DIRS_POPUP),
            glyph,
            20.0,
            tokens::ACCENT_LIGHT,
        ))
        .child(
            line(
                format!("{}-name", keys::DIRS_POPUP),
                title,
                fonts::LABEL_LG_BOLD,
                tokens::ACCENT_LIGHT,
            )
            .layout(LayoutStyle {
                grow: 1.0,
                ..LayoutStyle::default()
            }),
        )
        .child(circle_icon(
            keys::DIRS_POPUP_CLOSE,
            &tr(ids::CLOSE),
            Icon::Close,
            POPUP_CLOSE,
            POPUP_CLOSE_ICON,
            color::ON_SURFACE_MUTED,
            Msg::CloseDirsPopup,
        ));
    Element::container(keys::DIRS_POPUP)
        .layout(LayoutStyle {
            position: Position::Absolute,
            inset: Edges {
                top: None,
                right: Some(0.0),
                bottom: Some(BAR_HEIGHT),
                left: Some(0.0),
            },
            direction: FlexDirection::Column,
            max_size: Size {
                width: Dimension::Auto,
                height: Dimension::Percent(POPUP_MAX_HEIGHT_PERCENT),
            },
            overflow_y: Overflow::Scroll,
            ..LayoutStyle::default()
        })
        .style(Style {
            fill: Some(Token::new(color::SURFACE_VARIANT)),
            border: Some(Token::new(tokens::DIVIDER)),
            ..Style::default()
        })
        .child(title_bar)
        .child(divider(format!("{}-line", keys::DIRS_POPUP)))
        .with_children(rows)
}

pub(super) fn volume_row(app: &Cedinia, index: usize, volume: &Volume) -> Element<Msg> {
    let key = keys::volume(index);
    let included = app.contains_path(PathList::Included, &volume.path);
    let excluded = app.contains_path(PathList::Excluded, &volume.path);
    let bar_color = if included {
        color::SUCCESS
    } else if excluded {
        color::DANGER
    } else {
        tokens::TEXT_DISABLED
    };
    let bar = Element::container(format!("{key}-bar"))
        .layout(LayoutStyle {
            size: px(4.0, 40.0),
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .style(Style {
            fill: Some(Token::new(bar_color)),
            radius: Some(Token::new(radius::SM)),
            ..Style::default()
        });
    let toggle = |which: PathList,
                  on: bool,
                  soft: &'static str,
                  strong: &'static str,
                  tint: &'static str,
                  on_tint: &'static str,
                  label: String| {
        let (fill, text_tint) = if on { (soft, tint) } else { (strong, on_tint) };
        look::sized_button(
            &keys::volume_toggle(which, index),
            &label,
            fill,
            text_tint,
            VOLUME_BUTTON,
            false,
            Msg::ToggleVolume(which, index),
        )
    };
    let include = (!excluded).then(|| {
        toggle(
            PathList::Included,
            included,
            tokens::SUCCESS_SOFT,
            tokens::SUCCESS_STRONG,
            color::SUCCESS,
            color::ON_ACCENT,
            if included {
                tr(ids::DIRECTORIES_INCLUDED)
            } else {
                format!("+ {}", tr(ids::DIRECTORIES_VOLUME_ADD))
            },
        )
    });
    let exclude = (!included).then(|| {
        toggle(
            PathList::Excluded,
            excluded,
            tokens::DANGER_SOFT,
            tokens::DANGER_STRONG,
            color::DANGER,
            color::ON_DANGER,
            if excluded {
                tr(ids::DIRECTORIES_EXCLUDED_HEADER)
            } else {
                format!("- {}", tr(ids::DIRECTORIES_EXCLUDE_HEADER))
            },
        )
    });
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
                        top: 8.0,
                        right: 8.0,
                        bottom: 8.0,
                        left: 12.0,
                    },
                    size: Size {
                        width: Dimension::Auto,
                        height: Dimension::Px(VOLUME_ROW - 1.0),
                    },
                    ..LayoutStyle::default()
                })
                .style(Style {
                    fill: Some(Token::new(color::SURFACE)),
                    ..Style::default()
                })
                .child(bar)
                .child(volume_text(&key, &volume.kind.label(), &volume.path))
                .with_children(include)
                .with_children(exclude),
        )
        .child(divider(format!("{key}-divider")))
}

fn volume_text(key: &str, name: &str, path: &str) -> Element<Msg> {
    Element::container(format!("{key}-text"))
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
            name,
            fonts::BODY_LG_BOLD,
            color::ON_SURFACE,
        ))
        .child(line(
            format!("{key}-detail"),
            path,
            fonts::CAPTION,
            color::ON_SURFACE_MUTED,
        ))
}

pub(super) fn custom_row(index: usize, volume: &Volume) -> Element<Msg> {
    let key = keys::volume(index);
    let tile = |which: PathList, edit: bool| {
        let (fill, tint) = match which {
            PathList::Included => (tokens::SUCCESS_PICK, color::SUCCESS),
            PathList::Excluded => (tokens::DANGER_PICK, color::DANGER),
        };
        let (tile_key, glyph, msg) = if edit {
            (
                keys::custom_edit(which, index),
                Icon::Edit,
                Msg::OpenPathEdit(which, volume.path.clone()),
            )
        } else {
            (
                keys::custom_pick(which, index),
                Icon::Folder,
                Msg::Browse(which, std::path::PathBuf::from(&volume.path)),
            )
        };
        Element::new(tile_key.as_str(), Role::Button)
            .named(volume.path.clone())
            .layout(LayoutStyle {
                size: Size {
                    width: Dimension::Px(PICK_BUTTON),
                    height: Dimension::Percent(100.0),
                },
                shrink: 0.0,
                align_items: Align::Center,
                justify: Justify::Center,
                ..LayoutStyle::default()
            })
            .style(Style {
                fill: Some(Token::new(fill)),
                radius: Some(Token::new(tokens::RADIUS_BUTTON)),
                ..Style::default()
            })
            .cursor(Cursor::Pointer)
            .on_press(msg)
            .child(icon(format!("{tile_key}-icon"), glyph, 22.0, tint))
    };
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
                    align_items: Align::Stretch,
                    gap: 6.0,
                    padding: Edges {
                        top: 8.0,
                        right: 8.0,
                        bottom: 8.0,
                        left: 12.0,
                    },
                    size: Size {
                        width: Dimension::Auto,
                        height: Dimension::Px(CUSTOM_ROW - 1.0),
                    },
                    ..LayoutStyle::default()
                })
                .style(Style {
                    fill: Some(Token::new(color::SURFACE)),
                    ..Style::default()
                })
                .child(volume_text(&key, &volume.kind.label(), &volume.path))
                .with_children([
                    tile(PathList::Included, false),
                    tile(PathList::Included, true),
                    tile(PathList::Excluded, false),
                    tile(PathList::Excluded, true),
                ]),
        )
        .child(divider(format!("{key}-divider")))
}

pub(super) fn path_edit(app: &Cedinia, cx: &ViewCx, which: PathList) -> Element<Msg> {
    let (title, add, fill, tint, name) = match which {
        PathList::Included => (
            tr(ids::PATH_EDIT_TITLE_INCLUDE),
            tr(ids::DIRECTORIES_ADD),
            tokens::SUCCESS_STRONG,
            color::ON_ACCENT,
            color::SUCCESS,
        ),
        PathList::Excluded => (
            tr(ids::PATH_EDIT_TITLE_EXCLUDE),
            tr(ids::DIRECTORIES_ADD),
            tokens::DANGER_STRONG,
            color::ON_DANGER,
            color::DANGER,
        ),
    };
    let input = text_input(cx, keys::PATH_INPUT, "Directory path", app.path_input.clone())
        .placeholder(tr(ids::PATH_EDIT_PLACEHOLDER))
        .build()
        .on_input(Msg::PathInput)
        .on_submit(|_| Msg::PathSubmit);
    let input = edit_menu::attach(cx, app, input, keys::PATH_INPUT, &app.path_input, &FieldLook::of(cx));
    let enter_error = app.path_enter_error.then(|| {
        line(
            format!("{}-enter-error", keys::PATH_EDIT),
            format!("E {}", tr(ids::PATH_EDIT_NO_NEWLINES)),
            fonts::BODY,
            color::DANGER,
        )
    });
    let status = (!app.path_input.is_empty()).then(|| path_status(&app.path_input));
    let buttons = Element::container("directories-path-edit-buttons")
        .layout(LayoutStyle {
            direction: FlexDirection::Row,
            gap: 8.0,
            ..LayoutStyle::default()
        })
        .child(look::sized_button(
            keys::PATH_EDIT_CANCEL,
            &tr(ids::CANCEL),
            color::SURFACE_VARIANT,
            color::ON_SURFACE,
            BAR_BUTTON,
            true,
            Msg::ClosePathEdit,
        ))
        .child(look::sized_button(
            keys::PATH_EDIT_ADD,
            &format!("+ {add}"),
            fill,
            tint,
            BAR_BUTTON,
            true,
            Msg::AddPath(which),
        ));
    look::dialog_card(
        keys::PATH_EDIT,
        &title,
        look::DialogLook::PANEL,
        [
            line(
                format!("{}-title", keys::PATH_EDIT),
                title.clone(),
                fonts::LABEL_LG_BOLD,
                name,
            ),
            input,
        ]
        .into_iter()
        .chain(enter_error)
        .chain(status)
        .chain([buttons]),
    )
}

fn path_status(path: &str) -> Element<Msg> {
    let (glyph, text, tint) = match dirs::path_kind(path) {
        PathKind::Directory => (Icon::Folder, tr(ids::PATH_EDIT_IS_DIR), color::SUCCESS),
        PathKind::File => (Icon::File, tr(ids::PATH_EDIT_IS_FILE), color::SUCCESS),
        PathKind::Missing => (Icon::Close, tr(ids::PATH_EDIT_NOT_EXISTS), color::DANGER),
    };
    let key = format!("{}-status", keys::PATH_EDIT);
    Element::container(key.clone())
        .layout(LayoutStyle {
            direction: FlexDirection::Row,
            align_items: Align::Center,
            gap: 6.0,
            ..LayoutStyle::default()
        })
        .child(icon(format!("{key}-icon"), glyph, PATH_STATUS_ICON, tint))
        .child(line(format!("{key}-text"), text, fonts::BODY, tint))
}
