//! The confirmations of the action buttons (Delete, Trash, Move, Save, Hardlink, Softlink, Rename, Clean,
//! Optimize), as Krokiet's popups: a title, the question, the options of Move, Clean and Optimize, OK and Cancel.
//! What OK does is in `confirm_actions`.

use zelazo::{
    app::{Element, Key, ViewCx},
    ir::{
        Align, Dimension, Edges, FlexDirection, Justify, LayoutStyle, Overflow, Position, Role, Size,
        tokens::{color, radius, typography},
    },
    widgets::{ElementExt, FieldLook, text_area},
};

use crate::{
    Krokiet, Msg, Popup,
    options::{DialogOption, Switch},
    widgets::{
        controls::{
            BUTTON_HEIGHT, accent_button, button_in, checkbox, close_button, destructive_button, dialog_button,
            focus_line, style, text,
        },
        tokens,
    },
};

pub const WIDTH: f32 = 350.0;
pub const MIN_HEIGHT: f32 = 150.0;
const TITLE_HEIGHT: f32 = 30.0;
const FOOTER_PAD: f32 = 22.0;
const TALL_FOOTER_EXTRA: f32 = 4.0;
const PLAIN_TITLE_HEIGHT: f32 = 27.0;
const PLAIN_FOOTER_HEIGHT: f32 = 48.0;
const PLAIN_BODY_PADDING: Edges<f32> = Edges {
    top: 17.0,
    right: 20.0,
    bottom: 0.0,
    left: 20.0,
};
const MANUAL_SIZE: (f32, Option<f32>) = (350.0, Some(200.0));
/// Krokiet gives the Clean EXIF popup its own width and minimum height.
const CLEAN_SIZE: (f32, Option<f32>) = (420.0, Some(200.0));
/// Krokiet's trash note runs the whole width of the popup, wider than the other questions.
const TRASH_TEXT_PADDING: Edges<f32> = Edges {
    top: 2.0,
    right: 0.0,
    bottom: 2.0,
    left: 0.0,
};
/// The space Krokiet leaves between the question and the options of Move.
const MOVE_GAP: f32 = 23.0;
const MOVE_OPTION_PITCH: f32 = 23.0;
const OPTION_PITCH: f32 = 26.0;
const TIGHT_OPTION_HEIGHT: f32 = 18.0;
/// No fixed height: the chosen folder adds a line, and a fixed one pushed the buttons out of the dialog.
const MOVE_SIZE: (f32, Option<f32>) = (500.0, None);
const MOVE_BODY_PADDING: Edges<f32> = Edges::symmetric(12.0, 10.0);

/// Where the mock pretends the chosen folder of Move is: it has no folder chooser.
pub(crate) const MOVE_TARGET: &str = "/home/user/Moved";

/// The title and the question of a confirmation; `None` for a popup that is not one.
fn wording(popup: Popup) -> Option<(&'static str, String)> {
    Some(match popup {
        Popup::Delete => (
            "Delete items",
            "Are you sure you want to delete the selected items?".to_owned(),
        ),
        Popup::Trash => (
            "Move items to trash",
            format!(
                "Are you sure you want to move the selected items to trash?\n\n{}",
                crate::widgets::i18n::fl(
                    "rust_trash_confirmation_unsupported_volumes",
                    &[],
                    "Note: not all volumes support moving to trash. For unsupported volumes, this operation will always fail.".to_owned(),
                )
            ),
        ),
        Popup::Move => (
            "Moving files",
            "Are you sure you want to move the selected items?\n ".to_owned(),
        ),
        Popup::Save => (
            "Saving results",
            "This will save results to 3 different files\n\nDo you want to continue?".to_owned(),
        ),
        Popup::Hardlink => (
            "Create hardlinks",
            "Are you sure you want to create hardlinks for the selected items?".to_owned(),
        ),
        Popup::Softlink => (
            "Create softlinks",
            "Are you sure you want to create symlinks for the selected items?".to_owned(),
        ),
        Popup::Rename => (
            "Renaming files",
            "Are you sure you want to rename the selected items?".to_owned(),
        ),
        Popup::Clean => (
            "Clean EXIF data",
            "Are you sure you want to remove EXIF data from the selected items?".to_owned(),
        ),
        Popup::Optimize => (
            "Re-encode videos",
            "Are you sure you want to re-encode the selected videos?".to_owned(),
        ),
        _ => return None,
    })
}

/// The open confirmation, in the middle of the window over everything.
pub fn view(app: &Krokiet, cx: &ViewCx) -> Option<Element<Msg>> {
    let popup = app.popup?;
    if let Popup::ManualPath(_) = popup {
        return Some(manual_path(app, cx));
    }
    if let Popup::RenameFile(row) = popup {
        return Some(crate::rename_file::view(app, cx, row));
    }
    if popup == Popup::Optimize {
        return Some(crate::optimize_dialog::view(app, cx));
    }
    if popup == Popup::Repair {
        return Some(crate::repair_dialog::view(app, cx));
    }
    if popup == Popup::References {
        return None;
    }
    let (title, mut question) = wording(popup)?;
    if matches!(popup, Popup::Delete | Popup::Trash)
        && app.tool == crate::data::Tool::FileSearch
        && let Some(summary) = app.file_search_removal_summary()
    {
        question = format!("{question}\n\n{summary}");
    }
    if popup == Popup::Move && app.checked() > 0 {
        let count = count_text(popup, app.checked(), 0);
        let folder = app
            .move_target
            .as_deref()
            .map_or_else(String::new, |folder| format!("{folder}\n"));
        question = question.replacen("\n ", &format!("\n{count}\n{folder} "), 1);
    }
    let mut lines: Vec<Element<Msg>> = question
        .lines()
        .enumerate()
        .map(|(index, line)| {
            text(
                format!("dialog-question-{index}"),
                line,
                typography::BODY,
                color::ON_SURFACE,
            )
            .style(
                zelazo::ir::Style {
                    typography: Some(zelazo::ir::Token::new(typography::BODY)),
                    foreground: Some(zelazo::ir::Token::new(color::ON_SURFACE)),
                    ..zelazo::ir::Style::default()
                }
                .text_align(zelazo::ir::TextAlign::Center),
            )
        })
        .collect();
    let (checked, groups) = (app.checked(), app.groups_with_checks());
    if checked > 0 && !matches!(popup, Popup::Move | Popup::Save) && app.tool != crate::data::Tool::FileSearch {
        lines.push(text(
            "dialog-count",
            count_text(popup, checked, groups),
            typography::BODY,
            color::ON_SURFACE,
        ));
        if popup.warns_all_in_group() {
            let all = app.groups_with_all_checked();
            if all > 0 {
                lines.push(text(
                    "dialog-all-in-group",
                    crate::widgets::i18n::fl(
                        &format!("rust_{}_confirmation_selected_all_in_group", popup.ftl_stem()),
                        &[("groups", all.to_string())],
                        format!("All items selected in {all} groups."),
                    ),
                    typography::BODY,
                    color::ON_SURFACE,
                ));
            }
        }
    }
    if popup == Popup::Move {
        lines.pop();
        lines.push(Element::container("dialog-move-gap").layout(LayoutStyle {
            size: Size {
                width: Dimension::Auto,
                height: Dimension::Px(MOVE_GAP),
            },
            shrink: 0.0,
            ..LayoutStyle::default()
        }));
    }
    let options: &[DialogOption] = match popup {
        Popup::Move => &DialogOption::MOVE,
        Popup::Clean => &DialogOption::CLEAN,
        Popup::Optimize => &DialogOption::OPTIMIZE,
        _ => &[],
    };
    let option_justify = Justify::Start;
    if popup == Popup::Move {
        lines.push(
            Element::container("dialog-move-options")
                .layout(LayoutStyle {
                    direction: FlexDirection::Column,
                    align_self: Some(Align::Center),
                    shrink: 0.0,
                    ..LayoutStyle::default()
                })
                .with_children(
                    options
                        .iter()
                        .map(|option| option_row_pitched(app, *option, Justify::Start, MOVE_OPTION_PITCH)),
                ),
        );
    } else {
        lines.extend(
            options
                .iter()
                .map(|option| option_row_aligned(app, *option, option_justify)),
        );
    }
    let ok = if matches!(popup, Popup::Delete | Popup::Trash) {
        destructive_button("dialog-ok", "OK", Msg::Confirm).destructive()
    } else {
        let ok = accent_button("dialog-ok", "OK", Msg::Confirm);
        if popup.changes_files() { ok.destructive() } else { ok }
    };
    if popup == Popup::Clean {
        return Some(frame_sized(title, CLEAN_SIZE, lines, Some(ok)));
    }
    if popup == Popup::Move {
        return Some(frame_tall_footer(title, MOVE_SIZE, lines, Some(ok)));
    }
    let padding = (popup == Popup::Trash).then_some(TRASH_TEXT_PADDING);
    Some(frame_with(title, size_of(popup), lines, Some(ok), padding))
}

/// Krokiet's width and minimum height of each confirmation popup.
fn size_of(popup: Popup) -> (f32, Option<f32>) {
    match popup {
        Popup::Trash => (400.0, Some(200.0)),
        Popup::Save | Popup::Rename => (500.0, Some(150.0)),
        _ => (WIDTH, Some(150.0)),
    }
}

/// A checkbox of a confirmation with its label, across the dialog.
pub(crate) fn option_row(app: &Krokiet, option: DialogOption) -> Element<Msg> {
    option_row_aligned(app, option, Justify::Start)
}

/// An option row as tall as its checkbox, for lists that put their own spacing between rows.
pub(crate) fn tight_option_row(app: &Krokiet, option: DialogOption) -> Element<Msg> {
    option_row_pitched(app, option, Justify::Start, TIGHT_OPTION_HEIGHT)
}

fn option_row_aligned(app: &Krokiet, option: DialogOption, justify: Justify) -> Element<Msg> {
    let pitch = if justify == Justify::Center {
        MOVE_OPTION_PITCH
    } else {
        OPTION_PITCH
    };
    option_row_pitched(app, option, justify, pitch)
}

fn option_row_pitched(app: &Krokiet, option: DialogOption, justify: Justify, pitch: f32) -> Element<Msg> {
    let switch = Switch::Dialog(option);
    let key = format!("dialog-option-{}", crate::settings::slug(&switch.path()));
    Element::container(key.clone())
        .layout(LayoutStyle {
            gap: 10.0,
            align_items: Align::Center,
            justify,
            size: Size {
                width: Dimension::Percent(100.0),
                height: Dimension::Auto,
            },
            min_size: Size {
                width: Dimension::Auto,
                height: Dimension::Px(pitch),
            },
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .child(checkbox(
            &format!("{key}-box"),
            option.label(),
            app.settings.is_on(switch),
            Msg::Switch(switch),
        ))
        .child(text(
            format!("{key}-label"),
            option.label(),
            typography::BODY,
            color::ON_SURFACE,
        ))
}

const MANUAL_PADDING: f32 = 6.0;

fn manual_path(app: &Krokiet, cx: &ViewCx) -> Element<Msg> {
    let height =
        MANUAL_SIZE.1.unwrap_or_default() - 2.0 * DIALOG_BORDER_WIDTH - TITLE_HEIGHT - BUTTON_HEIGHT - FOOTER_PAD;
    let input = text_area(cx, "manual-path", "Path", app.manual_draft.clone())
        .look(FieldLook {
            style: style(Some(tokens::TEXT_EDIT), None, None),
            padding: Edges::all(MANUAL_PADDING),
            height,
            ..FieldLook::default()
        })
        .build()
        .on_input(Msg::ManualDraft)
        .style(style(Some(tokens::TEXT_EDIT), None, None))
        .layout(LayoutStyle {
            size: Size {
                width: Dimension::Px(MANUAL_SIZE.0 - 2.0 * DIALOG_BORDER_WIDTH),
                height: Dimension::Px(height),
            },
            overflow_y: Overflow::ScrollHidden,
            padding: Edges::all(MANUAL_PADDING),
            direction: FlexDirection::Column,
            ..LayoutStyle::default()
        });
    let input = focus_line(cx, "manual-path", false, input);
    let ok = if app.manual_draft.trim().is_empty() {
        button_in("dialog-ok", None, "OK", (false, true), Msg::Confirm)
    } else {
        accent_button("dialog-ok", "OK", Msg::Confirm)
    };
    frame_with(
        "Please add paths one per line",
        MANUAL_SIZE,
        vec![input],
        Some(ok),
        Some(Edges::all(0.0)),
    )
}

pub const DIALOG_BORDER_WIDTH: f32 = 2.0;
const CLOSE_RIGHT: f32 = 6.0;

/// The cross of a title bar, `CLOSE_RIGHT` px from its right edge and centred in its height.
pub fn close_in_title(key: &str) -> Element<Msg> {
    Element::container(format!("{key}-slot"))
        .layout(LayoutStyle {
            position: Position::Absolute,
            inset: Edges {
                top: Some(0.0),
                bottom: Some(0.0),
                right: Some(CLOSE_RIGHT),
                left: None,
            },
            align_items: Align::Center,
            ..LayoutStyle::default()
        })
        .child(close_button(key, Msg::ClosePopup))
}

/// A popup's border is painted over its content; a last child covering the dialog does that.
pub fn border_overlay(key: &str) -> Element<Msg> {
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
        .style(style(None, Some(tokens::DIALOG_BORDER), Some(radius::LG)).border_width(DIALOG_BORDER_WIDTH))
}

/// A dialog of the given width and, when it is `Some`, height; without `ok` the footer holds only Cancel, at the end.
pub fn frame_sized(
    title: &str,
    size: (f32, Option<f32>),
    lines: Vec<Element<Msg>>,
    ok: Option<Element<Msg>>,
) -> Element<Msg> {
    frame_with(title, size, lines, ok, None)
}

/// [`frame_sized`] with the padding of the body given (the default leaves room around the lines).
fn frame_with(
    title: &str,
    size: (f32, Option<f32>),
    lines: Vec<Element<Msg>>,
    ok: Option<Element<Msg>>,
    body_padding: Option<Edges<f32>>,
) -> Element<Msg> {
    scrim(dialog_box(title, size, lines, ok, body_padding))
}

/// The dialog without the dim layer around it, as the gallery shows it.
pub fn dialog_box(
    title: &str,
    size: (f32, Option<f32>),
    lines: Vec<Element<Msg>>,
    ok: Option<Element<Msg>>,
    body_padding: Option<Edges<f32>>,
) -> Element<Msg> {
    build_dialog(title, size, lines, ok, body_padding, Look::Banded, "", Cancel::Enabled)
}

/// A banded dialog whose element keys carry a suffix, for pages that show several dialogs at once.
pub fn dialog_box_suffixed(
    title: &str,
    size: (f32, Option<f32>),
    lines: Vec<Element<Msg>>,
    ok: Option<Element<Msg>>,
    id_suffix: &str,
) -> Element<Msg> {
    build_dialog(title, size, lines, ok, None, Look::Banded, id_suffix, Cancel::Enabled)
}

/// How the dialog's footer is drawn.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Look {
    /// The footer is a darker band under the body.
    Banded,
    /// A banded footer that took its share of the room Krokiet's minimum height leaves over.
    TallFooter,
    /// The footer shares the body colour and the text starts at the top, as in Krokiet's own popups.
    Plain,
}

/// A banded dialog of the given size with the text centred on top, as Krokiet's Clean Outdated Cache popup; Cancel
/// can be switched off while something runs that it would not stop.
pub fn frame_plain_locked(
    title: &str,
    size: (f32, Option<f32>),
    lines: Vec<Element<Msg>>,
    ok: Option<Element<Msg>>,
    cancel_enabled: bool,
) -> Element<Msg> {
    scrim(build_dialog(
        title,
        size,
        lines,
        ok,
        Some(PLAIN_BODY_PADDING),
        Look::Plain,
        "",
        if cancel_enabled {
            Cancel::Enabled
        } else {
            Cancel::Disabled
        },
    ))
}

/// [`frame_sized`] with the taller footer of Krokiet's Move popup.
fn frame_tall_footer(
    title: &str,
    size: (f32, Option<f32>),
    lines: Vec<Element<Msg>>,
    ok: Option<Element<Msg>>,
) -> Element<Msg> {
    scrim(build_dialog(
        title,
        size,
        lines,
        ok,
        Some(MOVE_BODY_PADDING),
        Look::TallFooter,
        "",
        Cancel::Enabled,
    ))
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Cancel {
    Enabled,
    Disabled,
    Hidden,
}

/// A dialog of the given size with its own body padding and an OK made by the caller.
pub fn frame_sized_padded(
    title: &str,
    size: (f32, Option<f32>),
    lines: Vec<Element<Msg>>,
    ok: Element<Msg>,
    padding: Edges<f32>,
) -> Element<Msg> {
    frame_with(title, size, lines, Some(ok), Some(padding))
}

/// A banded dialog with only an OK button, as Krokiet's popups without a Cancel.
pub fn frame_ok_only(
    title: &str,
    size: (f32, Option<f32>),
    lines: Vec<Element<Msg>>,
    ok: Element<Msg>,
    padding: Edges<f32>,
    id_suffix: &str,
) -> Element<Msg> {
    scrim_suffixed(
        build_dialog(
            title,
            size,
            lines,
            Some(ok),
            Some(padding),
            Look::Banded,
            id_suffix,
            Cancel::Hidden,
        ),
        id_suffix,
    )
}

fn build_dialog(
    title: &str,
    (width, height): (f32, Option<f32>),
    lines: Vec<Element<Msg>>,
    ok: Option<Element<Msg>>,
    body_padding: Option<Edges<f32>>,
    look: Look,
    id_suffix: &str,
    cancel: Cancel,
) -> Element<Msg> {
    let id = |name: &str| format!("{name}{id_suffix}");
    let plain = look == Look::Plain;
    let title_bar = Element::container(id("dialog-title"))
        .layout(LayoutStyle {
            size: Size {
                width: Dimension::Auto,
                height: Dimension::Px(if plain { PLAIN_TITLE_HEIGHT } else { TITLE_HEIGHT }),
            },
            align_items: Align::Center,
            justify: Justify::Center,
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .style(style(Some(tokens::DIALOG_TITLE), None, None))
        .child(text(id("dialog-title-text"), title, tokens::BOLD, color::ON_SURFACE))
        .child(close_in_title(&id("dialog-close")));
    let body = Element::container(id("dialog-body"))
        .layout(LayoutStyle {
            direction: FlexDirection::Column,
            align_items: Align::Center,
            justify: if plain { Justify::Start } else { Justify::Center },
            padding: if let Some(padding) = body_padding {
                padding
            } else if height.is_some() {
                Edges::symmetric(2.0, 10.0)
            } else {
                Edges::symmetric(14.0, 10.0)
            },
            grow: 1.0,
            overflow_y: zelazo::ir::Overflow::Scroll,
            ..LayoutStyle::default()
        })
        .style(style(Some(tokens::DIALOG_BODY), None, None))
        .with_children(lines);
    let has_ok = ok.is_some();
    let footer = Element::container(id("dialog-footer"))
        .layout(LayoutStyle {
            justify: if has_ok { Justify::SpaceBetween } else { Justify::End },
            align_items: Align::Center,
            padding: Edges::symmetric(0.0, 10.0),
            size: Size {
                width: Dimension::Auto,
                height: Dimension::Px(match look {
                    Look::Plain => PLAIN_FOOTER_HEIGHT,
                    Look::TallFooter => BUTTON_HEIGHT + FOOTER_PAD + TALL_FOOTER_EXTRA,
                    Look::Banded => BUTTON_HEIGHT + FOOTER_PAD,
                }),
            },
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .style(style(
            Some(if plain {
                tokens::DIALOG_BODY
            } else {
                tokens::DIALOG_FOOTER
            }),
            None,
            None,
        ))
        .with_children(ok)
        .with_children((cancel != Cancel::Hidden).then(|| {
            dialog_button(
                &id("dialog-cancel"),
                None,
                "Cancel",
                cancel == Cancel::Enabled,
                Msg::ClosePopup,
            )
        }));
    Element::new(id("dialog"), Role::Dialog)
        .named(title)
        .layout(LayoutStyle {
            direction: FlexDirection::Column,
            padding: Edges::all(DIALOG_BORDER_WIDTH),
            size: Size {
                width: Dimension::Px(width),
                height: height.map_or(Dimension::Auto, Dimension::Px),
            },
            max_size: Size {
                width: Dimension::Percent(100.0),
                height: Dimension::Percent(100.0),
            },
            overflow_x: zelazo::ir::Overflow::Clip,
            overflow_y: zelazo::ir::Overflow::Clip,
            ..LayoutStyle::default()
        })
        .style(
            style(Some(tokens::DIALOG_BODY), Some(tokens::DIALOG_BORDER), Some(radius::LG))
                .border_width(DIALOG_BORDER_WIDTH),
        )
        .on_key(|key, _| match key {
            Key::Escape => Some(Msg::ClosePopup),
            Key::Enter => Some(Msg::Confirm),
            _ => None,
        })
        .child(title_bar)
        .child(body)
        .child(footer)
}

/// The room a dialog leaves around itself in a small window, where it shrinks and its body scrolls.
pub(crate) const SCRIM_MARGIN: f32 = 8.0;

/// The dim layer over the window with `dialog` in its middle.
pub fn scrim(dialog: Element<Msg>) -> Element<Msg> {
    scrim_suffixed(dialog, "")
}

/// [`scrim`] whose key carries a suffix, for a dialog shown under another one.
pub fn scrim_suffixed(dialog: Element<Msg>, id_suffix: &str) -> Element<Msg> {
    Element::container(format!("dialog-scrim{id_suffix}"))
        .layer(zelazo::ir::Layer::Modal)
        .layout(LayoutStyle {
            position: Position::Absolute,
            inset: Edges {
                top: Some(0.0),
                right: Some(0.0),
                bottom: Some(0.0),
                left: Some(0.0),
            },
            padding: Edges::all(SCRIM_MARGIN),
            align_items: Align::Center,
            justify: Justify::Center,
            ..LayoutStyle::default()
        })
        .style(style(Some(tokens::BACKDROP), None, None))
        .child(dialog)
}

fn count_text(popup: Popup, checked: usize, groups: usize) -> String {
    let stem = popup.ftl_stem();
    if groups > 0 {
        crate::widgets::i18n::fl(
            &format!("rust_{stem}_confirmation_number_groups"),
            &[("items", checked.to_string()), ("groups", groups.to_string())],
            format!("{checked} items selected in {groups} groups."),
        )
    } else {
        crate::widgets::i18n::fl(
            &format!("rust_{stem}_confirmation_number_simple"),
            &[("items", checked.to_string())],
            format!("{checked} items selected."),
        )
    }
}

impl Popup {
    /// Krokiet's fluent key stem of the confirmation texts.
    fn ftl_stem(self) -> &'static str {
        match self {
            Self::Trash => "trash",
            Self::Move => "move",
            Self::Clean => "clean_exif",
            Self::Repair => "repair",
            Self::Optimize => "optimize_video",
            Self::Hardlink => "hardlink",
            Self::Softlink => "symlink",
            Self::Rename => "rename",
            _ => "delete",
        }
    }

    fn warns_all_in_group(self) -> bool {
        matches!(self, Self::Delete | Self::Trash)
    }
}

/// The (source, link) pairs of a link action: in a reference group every checked file links to the original, in
/// another group the first checked file is the source of the other checked ones.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        confirm_actions::link_pairs,
        data::{Row, Tool},
    };

    fn file(name: &str, checked: bool) -> Row {
        let mut row = Row::of(&["1 KiB", name, "/x", "d"]);
        row.checked = checked;
        row
    }

    #[test]
    fn a_link_goes_from_the_first_checked_file_or_from_the_reference_original() {
        let tool = Tool::DuplicateFiles;
        let rows = vec![
            Row::header(),
            file("a", false),
            file("b", true),
            file("c", true),
            file("d", true),
            Row::of(&["1 KiB", "ref", "/r", "d"]).into_header(),
            file("e", true),
            file("f", false),
            file("g", true),
        ];
        let pairs = link_pairs(tool, &rows);
        let native = |path: &str| {
            let (folder, name) = path.rsplit_once('/').unwrap();
            format!("{folder}{}{name}", std::path::MAIN_SEPARATOR)
        };
        let expected = [
            ("/x/b", "/x/c"),
            ("/x/b", "/x/d"),
            ("/r/ref", "/x/e"),
            ("/r/ref", "/x/g"),
        ];
        assert_eq!(
            pairs,
            expected
                .iter()
                .map(|(from, to)| (native(from), native(to)))
                .collect::<Vec<_>>()
        );
    }

    #[test]
    fn the_all_selected_warning_is_off_in_reference_mode() {
        let mut app = Krokiet::mock();
        app.tool = Tool::DuplicateFiles;
        app.results.insert(
            Tool::DuplicateFiles,
            vec![Row::of(&["1 KiB", "ref", "/r", "d"]).into_header(), file("e", true)],
        );
        assert_eq!(app.groups_with_all_checked(), 0);
    }
}
