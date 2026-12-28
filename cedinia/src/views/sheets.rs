use zelazo::{
    app::Element,
    ir::{Align, Dimension, Edges, FlexDirection, Justify, LayoutStyle, Size, tokens::color},
};

use crate::{
    Batch, Cedinia, Msg,
    compare::gallery_deletion,
    data::{Fix, Tool},
    i18n::{ids, tr, tr_with},
    keys,
    look::{self, DialogLook, fonts, line, tokens},
    rename,
    selection::{DeselectMode, SelectMode},
};

const SHEET_BUTTON: f32 = 44.0;
// This much more is left under the name and under the folder than its spacing says.
const MENU_TEXT_GAP: f32 = 12.0;
const SHEET_CLOSE: f32 = 40.0;
const DIALOG_BUTTON: f32 = 44.0;

/// A button of a sheet: 44 high on the surface color, the text in the given color.
fn sheet_button(key: &str, label: &str, tint: &'static str, msg: Msg) -> Element<Msg> {
    look::sized_button(key, label, color::SURFACE, tint, SHEET_BUTTON, false, msg).layout(full_width(SHEET_BUTTON))
}

fn close_button(key: &str, label: &str, msg: Msg) -> Element<Msg> {
    look::sized_button(
        key,
        label,
        color::SURFACE_VARIANT,
        tokens::TEXT_DISABLED,
        SHEET_CLOSE,
        false,
        msg,
    )
    .layout(full_width(SHEET_CLOSE))
}

fn full_width(height: f32) -> LayoutStyle {
    LayoutStyle {
        direction: FlexDirection::Row,
        align_items: Align::Center,
        justify: Justify::Center,
        size: Size {
            width: Dimension::Percent(100.0),
            height: Dimension::Px(height),
        },
        shrink: 0.0,
        ..LayoutStyle::default()
    }
}

fn sheet_title(key: &str, text: &str) -> Element<Msg> {
    look::paragraph(key, text, fonts::BODY_BOLD, color::ON_SURFACE_MUTED)
}

/// The sheet with the ways to check files.
pub fn selection_sheet(tool: Tool) -> Element<Msg> {
    let (invert, others): (Vec<_>, Vec<_>) = SelectMode::of(tool)
        .into_iter()
        .partition(|mode| *mode == SelectMode::Invert);
    let tint = |mode: SelectMode| {
        if mode == SelectMode::All {
            color::ON_SURFACE
        } else {
            tokens::ACCENT_LIGHT
        }
    };
    let mut body = vec![sheet_title("selection-sheet-title", &tr(ids::SELECTION_POPUP_TITLE))];
    body.extend(others.into_iter().map(|mode| {
        sheet_button(
            &keys::select_mode(tool, mode),
            &mode.label(),
            tint(mode),
            Msg::Select(tool, mode),
        )
    }));
    body.extend(invert.into_iter().map(|mode| {
        sheet_button(
            &keys::select_mode(tool, mode),
            &mode.label(),
            color::ON_SURFACE_MUTED,
            Msg::Select(tool, mode),
        )
    }));
    body.push(close_button(
        keys::SELECTION_CLOSE,
        &tr(ids::CLOSE),
        Msg::CloseSelection,
    ));
    look::dialog_card(
        keys::SELECTION_SHEET,
        &tr(ids::SELECTION_POPUP_TITLE),
        DialogLook::SHEET,
        body,
    )
}

/// The sheet with the ways to uncheck files.
pub fn deselection_sheet(tool: Tool) -> Element<Msg> {
    let mut body = vec![sheet_title(
        "deselection-sheet-title",
        &tr(ids::DESELECTION_POPUP_TITLE),
    )];
    body.extend(DeselectMode::of(tool).into_iter().map(|mode| {
        let tint = if mode == DeselectMode::All {
            color::ON_SURFACE
        } else {
            tokens::ACCENT_LIGHT
        };
        sheet_button(
            &keys::deselect_mode(tool, mode),
            &mode.label(),
            tint,
            Msg::Deselect(tool, mode),
        )
    }));
    body.push(close_button(
        keys::SELECTION_CLOSE,
        &tr(ids::CLOSE),
        Msg::CloseSelection,
    ));
    look::dialog_card(
        keys::DESELECTION_SHEET,
        &tr(ids::DESELECTION_POPUP_TITLE),
        DialogLook::SHEET,
        body,
    )
}

/// The two buttons under the question of a confirmation: cancel and the one that does it.
fn confirm_buttons(
    cancel_key: &str,
    ok_key: &str,
    ok: &str,
    cancel_label: &str,
    fill: &'static str,
    tint: &'static str,
    cancel: Msg,
    confirm: Msg,
) -> Element<Msg> {
    Element::container(format!("{ok_key}-row"))
        .layout(LayoutStyle {
            direction: FlexDirection::Row,
            gap: 8.0,
            ..LayoutStyle::default()
        })
        .child(look::sized_button(
            cancel_key,
            cancel_label,
            color::SURFACE,
            color::ON_SURFACE_MUTED,
            DIALOG_BUTTON,
            true,
            cancel,
        ))
        .child(look::sized_button(ok_key, ok, fill, tint, DIALOG_BUTTON, true, confirm))
}

/// The question before the checked files are gone for good.
pub fn delete_dialog(app: &Cedinia, tool: Tool) -> Element<Msg> {
    let state = app.scan_state(tool);
    let count = state.map_or(0, |state| state.checked.len());
    let gallery = app.gallery && tool.compares_resolutions();
    let question = match state {
        Some(state) if gallery => {
            let deletion = gallery_deletion(state);
            tr_with(
                ids::GALLERY_CONFIRM_DELETE_MSG,
                &[
                    ("total_images", deletion.images.into()),
                    ("total_groups", deletion.groups.into()),
                ],
            )
        }
        Some(_) if tool == Tool::FileSearch => {
            let summary = app.delete_summary.clone().unwrap_or_default();
            tr_with(
                ids::FILE_SEARCH_CONFIRM_DELETE,
                &[
                    ("files", summary.files.into()),
                    ("directories", summary.directories.into()),
                    ("size", humansize::format_size(summary.bytes, humansize::BINARY).into()),
                ],
            )
        }
        _ => tr_with(ids::CONFIRM_DELETE_ITEMS, &[("n", count.into())]),
    };
    let unsafe_groups = state
        .filter(|_| gallery)
        .map_or(0, |state| gallery_deletion(state).unsafe_groups);
    let (cancel_label, confirm_label) = if gallery {
        (ids::GALLERY_BACK, ids::GALLERY_CONFIRM_DELETE)
    } else {
        (ids::CANCEL, ids::DELETE)
    };
    let mut body = vec![look::paragraph(
        keys::DELETE_QUESTION,
        &question,
        fonts::LABEL_LG_SEMIBOLD,
        color::ON_SURFACE,
    )];
    if unsafe_groups > 0 {
        body.push(look::paragraph(
            keys::DELETE_WARNING,
            &tr_with(
                ids::GALLERY_CONFIRM_DELETE_WARNING,
                &[("unsafe_groups", unsafe_groups.into())],
            ),
            fonts::BODY_LG,
            color::WARNING,
        ));
    }
    body.push(confirm_buttons(
        keys::DELETE_CANCEL,
        keys::DELETE_CONFIRM,
        &tr(confirm_label),
        &tr(cancel_label),
        color::DANGER,
        color::ON_DANGER,
        Msg::CancelDelete,
        Msg::ConfirmDelete(tool),
    ));
    look::dialog_card(keys::DELETE_DIALOG, &tr(ids::DELETE), DialogLook::CONFIRM, body)
}

/// The question before an entry of the disk usage tool is deleted from the disk.
pub fn disk_delete_dialog(name: &str) -> Element<Msg> {
    look::dialog_card(
        keys::DISK_DELETE_DIALOG,
        &tr(ids::DELETE),
        DialogLook::CONFIRM,
        [
            look::paragraph(
                keys::DISK_DELETE_QUESTION,
                &tr_with(ids::DISK_USAGE_CONFIRM_DELETE, &[("name", name.into())]),
                fonts::LABEL_LG_SEMIBOLD,
                color::ON_SURFACE,
            ),
            confirm_buttons(
                keys::DISK_DELETE_CANCEL,
                keys::DISK_DELETE_CONFIRM,
                &tr(ids::DELETE),
                &tr(ids::CANCEL),
                color::DANGER,
                color::ON_DANGER,
                Msg::CancelDiskDelete,
                Msg::ConfirmDiskDelete,
            ),
        ],
    )
}

use std::fmt::Write as _;

/// The most failures the dialog lists before it only counts the rest, as in Cedinia.
const MAX_FAILURES: usize = 10;

/// The text of the failures dialog: the first lines of `failures`, then how many more there are.
pub fn failures_text(failures: &[String]) -> String {
    let mut text = failures
        .iter()
        .take(MAX_FAILURES)
        .cloned()
        .collect::<Vec<_>>()
        .join("\n\n");
    if failures.len() > MAX_FAILURES {
        let _ = write!(
            text,
            "\n\n{} {} {}",
            tr(ids::AND_MORE_PREFIX),
            failures.len() - MAX_FAILURES,
            tr(ids::AND_MORE_SUFFIX)
        );
    }
    text
}

/// The modal over a running delete, rename or clean: the count and a Stop button.
pub fn batch_dialog(batch: &Batch) -> Element<Msg> {
    look::dialog_card(
        keys::BATCH_DIALOG,
        &tr(ids::DELETING_FILES),
        DialogLook::CONFIRM,
        [
            look::paragraph(
                keys::BATCH_TITLE,
                &tr(ids::DELETING_FILES),
                fonts::LABEL_LG_SEMIBOLD,
                color::ON_SURFACE,
            ),
            look::paragraph(
                keys::BATCH_COUNT,
                &format!("{} / {}", batch.done, batch.total),
                fonts::BODY_LG,
                color::ON_SURFACE_MUTED,
            ),
            look::sized_button(
                keys::BATCH_STOP,
                &tr(ids::STOP),
                color::WARNING,
                color::ON_ACCENT,
                DIALOG_BUTTON,
                true,
                Msg::StopBatch,
            ),
        ],
    )
}

/// The blocking card while a stopped scan finishes its current step.
pub fn stopping_dialog() -> Element<Msg> {
    look::dialog_card(
        keys::STOPPING_DIALOG,
        &tr(ids::STOPPING_OVERLAY_TITLE),
        DialogLook::CONFIRM,
        [
            look::paragraph(
                keys::STOPPING_TITLE,
                &tr(ids::STOPPING_OVERLAY_TITLE),
                fonts::LABEL_LG_SEMIBOLD,
                color::ON_SURFACE,
            ),
            look::paragraph(
                keys::STOPPING_BODY,
                &tr(ids::STOPPING_OVERLAY_BODY),
                fonts::BODY_LG,
                color::ON_SURFACE_MUTED,
            ),
        ],
    )
}

/// What could not be deleted, renamed or cleaned, with an OK button.
pub fn failures_dialog(failures: &[String]) -> Element<Msg> {
    look::dialog_card(
        keys::FAILURES_DIALOG,
        &tr(ids::DELETE_ERRORS_TITLE),
        DialogLook::CONFIRM,
        [
            look::paragraph(
                keys::FAILURES_TEXT,
                &failures_text(failures),
                fonts::BODY,
                color::DANGER,
            ),
            look::sized_button(
                keys::FAILURES_OK,
                &tr(ids::OK),
                tokens::ACCENT_MUTED,
                tokens::ACCENT_LIGHT,
                DIALOG_BUTTON,
                true,
                Msg::DismissFailures,
            ),
        ],
    )
}

/// The question before files are renamed or their tags cleaned.
pub fn fix_dialog(app: &Cedinia, tool: Tool) -> Element<Msg> {
    let count = app.scan_state(tool).map_or(0, |state| state.checked.len());
    let (title, id) = match tool.fix() {
        Some(Fix::ExifTags) => (fix_label(Fix::ExifTags), ids::CONFIRM_CLEAN_EXIF),
        Some(fix) => (fix_label(fix), ids::CONFIRM_RENAME_ITEMS),
        None => (String::new(), ids::CONFIRM_RENAME_ITEMS),
    };
    look::dialog_card(
        keys::FIX_DIALOG,
        &title,
        DialogLook::CONFIRM,
        [
            look::paragraph(
                keys::FIX_QUESTION,
                &tr_with(id, &[("n", count.into())]),
                fonts::LABEL_LG_SEMIBOLD,
                color::ON_SURFACE,
            ),
            confirm_buttons(
                keys::FIX_CANCEL,
                keys::FIX_CONFIRM,
                &title,
                &tr(ids::CANCEL),
                tokens::ACCENT_MUTED,
                tokens::ACCENT_LIGHT,
                Msg::CancelFix,
                Msg::ConfirmFix(tool),
            ),
        ],
    )
}

pub(super) fn fix_label(fix: Fix) -> String {
    match fix {
        Fix::Extension | Fix::Name => tr(ids::RENAME),
        Fix::ExifTags => "Clean tags".to_owned(),
    }
}

/// The sheet of one result row: what it is, where it lies, and the ways to open it.
pub fn row_menu(app: &Cedinia, tool: Tool, index: usize) -> Element<Msg> {
    let row = app.scan_state(tool).and_then(|state| state.rows.get(index));
    let title = row.map_or("", |row| row.title.as_str());
    let path = row.map_or("", |row| row.path.as_str());
    let folder = std::path::Path::new(path)
        .parent()
        .map_or("", |parent| parent.to_str().unwrap_or_default());
    let folder = &*czkawka_core::common::text_for_display(folder);
    let mut body = Vec::new();
    let spaced = |element: Element<Msg>| {
        element.layout(LayoutStyle {
            margin: Edges {
                bottom: MENU_TEXT_GAP,
                ..Edges::all(0.0)
            },
            ..LayoutStyle::default()
        })
    };
    body.push(spaced(look::paragraph(
        keys::MENU_TITLE,
        title,
        fonts::BODY_LG_BOLD,
        color::ON_SURFACE,
    )));
    body.push(spaced(look::paragraph(
        keys::MENU_PATH,
        folder,
        fonts::MICRO,
        tokens::TEXT_DISABLED,
    )));
    if let Some(error) = &app.notice {
        body.push(line(
            keys::MENU_ERROR.to_owned(),
            error.clone(),
            fonts::BODY,
            color::DANGER,
        ));
    }
    body.push(sheet_button(
        keys::MENU_OPEN_FILE,
        &tr(ids::CTX_OPEN_FILE),
        color::ON_SURFACE,
        Msg::OpenFile(tool, index),
    ));
    body.push(sheet_button(
        keys::MENU_OPEN_FOLDER,
        &tr(ids::CTX_OPEN_FOLDER),
        tokens::ACCENT_LIGHT,
        Msg::OpenFolder(tool, index),
    ));
    if tool == Tool::DiskUsage {
        body.push(sheet_button(
            keys::MENU_DELETE,
            &tr(ids::DELETE),
            color::DANGER,
            Msg::AskDiskDelete(index),
        ));
    }
    if rename::SHARE_AVAILABLE {
        body.push(sheet_button(
            keys::MENU_SHARE,
            "Share",
            tokens::ACCENT_LIGHT,
            Msg::ShareFile(tool, index),
        ));
    }
    body.push(close_button(keys::MENU_CLOSE, &tr(ids::CLOSE), Msg::CloseMenu));
    look::dialog_card(keys::MENU_SHEET, title, DialogLook::SHEET, body)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn failures_text_lists_ten_and_counts_the_rest() {
        let failures: Vec<String> = (0..13).map(|index| format!("f{index}")).collect();
        let text = failures_text(&failures);
        assert!(text.contains("f9"));
        assert!(!text.contains("f10"));
        assert!(text.ends_with(&format!("3 {}", tr(ids::AND_MORE_SUFFIX))));
    }
}
