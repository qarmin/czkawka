//! The dialogs of the info tab: the confirmation before a cache is cleared, the result of the file access test and the
//! result of the log export.

use zelazo::{
    app::Element,
    ir::{Align, FlexDirection, Justify, LayoutStyle, tokens::color},
};

use crate::{
    Clear, Msg,
    access::{Report, duration_text},
    i18n::{ids, tr},
    keys,
    look::{self, DialogLook, divider, fonts, line, tokens},
};

const BUTTON_HEIGHT: f32 = 44.0;
const BUTTON_GAP: f32 = 12.0;

const BORDERED: DialogLook = DialogLook {
    bordered: true,
    ..DialogLook::CONFIRM
};

fn title(key: &str, text: &str, tint: &'static str) -> Element<Msg> {
    look::paragraph(key, text, fonts::TITLE_LG_BOLD, tint)
}

fn ok_button(key: &str, msg: Msg) -> Element<Msg> {
    look::sized_button(
        key,
        &tr(ids::OK),
        color::ACCENT,
        color::ON_ACCENT,
        BUTTON_HEIGHT,
        true,
        msg,
    )
}

pub fn clear_dialog(what: Clear) -> Element<Msg> {
    let (question, confirm) = match what {
        Clear::Thumbnails => (ids::DIAG_CONFIRM_CLEAR_THUMBNAILS, Msg::ClearThumbnails),
        Clear::Cache => (ids::DIAG_CONFIRM_CLEAR_CACHE, Msg::ClearCache),
    };
    look::dialog_card(
        keys::CLEAR_DIALOG,
        &tr(question),
        BORDERED,
        [
            look::paragraph(
                keys::CLEAR_QUESTION,
                &tr(question),
                fonts::LABEL_LG_SEMIBOLD,
                color::ON_SURFACE,
            ),
            Element::container("clear-buttons")
                .layout(LayoutStyle {
                    direction: FlexDirection::Row,
                    gap: BUTTON_GAP,
                    ..LayoutStyle::default()
                })
                .child(look::sized_button(
                    keys::CLEAR_CANCEL,
                    &tr(ids::CANCEL),
                    color::SURFACE,
                    color::ON_SURFACE_MUTED,
                    BUTTON_HEIGHT,
                    true,
                    Msg::CancelClear,
                ))
                .child(look::sized_button(
                    keys::CLEAR_CONFIRM,
                    &tr(ids::OK),
                    color::DANGER,
                    color::ON_DANGER,
                    BUTTON_HEIGHT,
                    true,
                    confirm,
                )),
        ],
    )
}

/// The question at start when the app cannot read all files.
pub fn permission_dialog() -> Element<Msg> {
    look::dialog_card(
        keys::PERMISSION_DIALOG,
        &tr(ids::PERMISSION_TITLE),
        BORDERED,
        [
            title(
                keys::PERMISSION_DIALOG_TITLE,
                &tr(ids::PERMISSION_TITLE),
                color::WARNING,
            ),
            look::paragraph(
                keys::PERMISSION_TEXT,
                &tr(ids::PERMISSION_BODY),
                fonts::BODY_LG,
                color::ON_SURFACE_MUTED,
            ),
            Element::container("permission-buttons")
                .layout(LayoutStyle {
                    direction: FlexDirection::Row,
                    gap: BUTTON_GAP,
                    ..LayoutStyle::default()
                })
                .child(look::sized_button(
                    keys::PERMISSION_CANCEL,
                    &tr(ids::CANCEL),
                    color::SURFACE,
                    color::ON_SURFACE_MUTED,
                    BUTTON_HEIGHT,
                    true,
                    Msg::DismissPermission,
                ))
                .child(look::sized_button(
                    keys::PERMISSION_GRANT,
                    &tr(ids::GRANT),
                    color::ACCENT,
                    color::ON_ACCENT,
                    BUTTON_HEIGHT,
                    true,
                    Msg::GrantPermission,
                )),
        ],
    )
}

fn stat_row(name: &str, label: &str, value: String) -> Element<Msg> {
    let key = format!("{}-{name}", keys::ACCESS_DIALOG);
    Element::container(key.clone())
        .layout(LayoutStyle {
            direction: FlexDirection::Row,
            align_items: Align::Center,
            justify: Justify::SpaceBetween,
            ..LayoutStyle::default()
        })
        .child(line(
            format!("{key}-label"),
            label,
            fonts::SUBTITLE,
            color::ON_SURFACE_MUTED,
        ))
        .child(line(
            format!("{key}-value"),
            value,
            fonts::SUBTITLE_BOLD,
            color::ON_SURFACE,
        ))
}

pub fn access_dialog(report: Report) -> Element<Msg> {
    let heading = tr(ids::COLLECT_TEST_TITLE);
    look::dialog_card(
        keys::ACCESS_DIALOG,
        &heading,
        BORDERED,
        [
            title("access-dialog-title", &heading, tokens::ACCENT_LIGHT),
            divider("access-dialog-divider"),
            stat_row("volumes", &tr(ids::COLLECT_TEST_VOLUMES), report.volumes.to_string()),
            stat_row("folders", &tr(ids::COLLECT_TEST_FOLDERS), report.folders.to_string()),
            stat_row("files", &tr(ids::COLLECT_TEST_FILES), report.files.to_string()),
            stat_row("time", &tr(ids::COLLECT_TEST_TIME), duration_text(report.millis)),
            ok_button(keys::ACCESS_OK, Msg::DismissAccessResult),
        ],
    )
}

pub fn logs_dialog(result: &Result<String, String>) -> Element<Msg> {
    let heading = tr(ids::LOGS_EXPORT_TITLE);
    let (tint, text) = match result {
        Ok(_) => (tokens::ACCENT_LIGHT, tr(ids::LOGS_EXPORT_SAVED)),
        Err(_) => (color::DANGER, tr(ids::LOGS_EXPORT_FAILED)),
    };
    let mut body = vec![
        title("logs-dialog-title", &heading, tint),
        divider("logs-dialog-divider"),
        look::paragraph(keys::LOGS_DIALOG_TEXT, &text, fonts::SUBTITLE, color::ON_SURFACE_MUTED),
    ];
    let mut buttons = Element::container("logs-buttons").layout(LayoutStyle {
        direction: FlexDirection::Row,
        gap: BUTTON_GAP,
        ..LayoutStyle::default()
    });
    if let Ok(folder) = result {
        body.push(look::paragraph(
            keys::LOGS_DIALOG_PATH,
            folder,
            fonts::BODY_SEMIBOLD,
            color::ON_SURFACE,
        ));
        buttons = buttons.child(look::sized_button(
            keys::LOGS_OPEN_FOLDER,
            &tr(ids::DIAGNOSTICS_OPEN_CACHE_FOLDER),
            color::SURFACE,
            color::ON_SURFACE_MUTED,
            BUTTON_HEIGHT,
            true,
            Msg::OpenLogFolder,
        ));
    }
    body.push(buttons.child(ok_button(keys::LOGS_OK, Msg::DismissLogExport)));
    look::dialog_card(keys::LOGS_DIALOG, &heading, BORDERED, body)
}
