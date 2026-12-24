//! The popup that analyzes the chosen folders: counts and sizes of included, excluded and referenced files.

use zelazo::{
    app::Element,
    ir::{Align, Dimension, Edges, FlexDirection, LayoutStyle, Size, Style, Token, tokens::color},
};

use crate::{
    Msg,
    dircheck::{DirCheck, Tally},
    i18n::{ids, tr},
    keys,
    look::{self, DialogLook, divider, fonts, line, tokens},
};

const STAT_HEIGHT: f32 = 28.0;
const STAT_LABEL_WIDTH: f32 = 160.0;
const CLOSE_HEIGHT: f32 = 44.0;
// The card is 32 px taller than its content: a gap under the button on top of the padding
const BOTTOM_GAP: f32 = 22.0;
const BUTTON_HEIGHT: f32 = 52.0;
/// The value shown before the analysis has run.
const NO_VALUE: &str = "-";

const KB: f64 = 1024.0;
const MB: f64 = KB * 1024.0;
const GB: f64 = MB * 1024.0;

/// KB, MB and GB are binary here.
fn size_text(bytes: u64) -> String {
    let value = bytes as f64;
    if value < KB {
        format!("{bytes} B")
    } else if value < MB {
        format!("{:.1} KB", value / KB)
    } else if value < GB {
        format!("{:.1} MB", value / MB)
    } else {
        format!("{:.2} GB", value / GB)
    }
}

fn tally_text(tally: Option<Tally>) -> String {
    tally.map_or_else(
        || NO_VALUE.to_owned(),
        |tally| format!("{}  ({})", tally.count, size_text(tally.bytes)),
    )
}

fn stat_row(name: &str, label: &str, tint: &'static str, tally: Option<Tally>) -> Element<Msg> {
    let key = keys::dir_check_stat(name);
    Element::container(key.clone())
        .layout(LayoutStyle {
            direction: FlexDirection::Row,
            align_items: Align::Center,
            gap: 8.0,
            padding: Edges::symmetric(0.0, 4.0),
            size: Size {
                width: Dimension::Auto,
                height: Dimension::Px(STAT_HEIGHT),
            },
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .child(
            line(format!("{key}-label"), label, fonts::BODY_LG, color::ON_SURFACE_MUTED).layout(LayoutStyle {
                size: Size {
                    width: Dimension::Px(STAT_LABEL_WIDTH),
                    height: Dimension::Auto,
                },
                shrink: 0.0,
                ..LayoutStyle::default()
            }),
        )
        .child(
            line(format!("{key}-value"), tally_text(tally), fonts::BODY_LG_SEMIBOLD, tint).layout(LayoutStyle {
                grow: 1.0,
                ..LayoutStyle::default()
            }),
        )
}

pub fn dir_check_dialog(check: DirCheck) -> Element<Msg> {
    let stats = match check {
        DirCheck::Done(stats) => Some(stats),
        DirCheck::Idle | DirCheck::Running(_) => None,
    };
    let title = Element::container("dir-check-title")
        .layout(LayoutStyle {
            direction: FlexDirection::Row,
            align_items: Align::Center,
            gap: 8.0,
            ..LayoutStyle::default()
        })
        .child(
            line(
                "dir-check-title-text".to_owned(),
                tr(ids::DIRECTORIES_CHECK_POPUP_TITLE),
                fonts::TITLE_BOLD,
                color::ON_SURFACE,
            )
            .layout(LayoutStyle {
                grow: 1.0,
                ..LayoutStyle::default()
            }),
        )
        .child(look::sized_button(
            keys::DIR_CHECK_CLOSE,
            CLOSE_LABEL,
            color::SURFACE_VARIANT,
            color::ON_SURFACE_MUTED,
            CLOSE_HEIGHT,
            false,
            Msg::CloseDirCheck,
        ));
    let mut body = vec![
        title,
        divider("dir-check-line-top"),
        stat_row(
            "included",
            &tr(ids::DIRECTORIES_CHECK_LABEL_INCLUDED),
            color::SUCCESS,
            stats.map(|stats| stats.included),
        ),
        stat_row(
            "excluded",
            &tr(ids::DIRECTORIES_CHECK_LABEL_EXCLUDED),
            color::DANGER,
            stats.map(|stats| stats.excluded),
        ),
        stat_row(
            "referenced",
            &tr(ids::DIRECTORIES_CHECK_LABEL_REFERENCED),
            tokens::ACCENT_LIGHT,
            stats.map(|stats| stats.referenced),
        ),
        divider("dir-check-line-middle"),
        stat_row(
            "would-scan",
            &tr(ids::DIRECTORIES_CHECK_LABEL_WOULD_SCAN),
            color::ON_SURFACE,
            stats.map(|stats| stats.would_scan),
        ),
        stat_row(
            "processable",
            &tr(ids::DIRECTORIES_CHECK_LABEL_PROCESSABLE),
            color::ON_SURFACE,
            stats.map(|stats| stats.processable),
        ),
    ];
    if stats.is_some_and(|stats| stats.processable.count == 0) {
        body.push(
            line(
                keys::DIR_CHECK_WARNING.to_owned(),
                tr(ids::DIRECTORIES_CHECK_WARNING_NO_PROCESSABLE),
                fonts::BODY,
                color::DANGER,
            )
            .style(Style {
                fill: Some(Token::new(tokens::DANGER_SOFT)),
                ..Style::default()
            }),
        );
    }
    let running = matches!(check, DirCheck::Running(_));
    if let DirCheck::Running(count) = check {
        let status = if count == 0 {
            tr(ids::DIRECTORIES_CHECK_SCANNING)
        } else {
            format!("{} {count}", tr(ids::DIRECTORIES_CHECK_SCANNING))
        };
        body.push(line(
            keys::DIR_CHECK_STATUS.to_owned(),
            status,
            fonts::BODY,
            color::ON_SURFACE_MUTED,
        ));
    }
    body.push(if running {
        look::sized_button(
            keys::DIR_CHECK_RUN,
            &tr(ids::STOPPING),
            tokens::DANGER_SOFT,
            color::DANGER,
            BUTTON_HEIGHT,
            true,
            Msg::StopDirCheck,
        )
    } else {
        look::sized_button(
            keys::DIR_CHECK_RUN,
            &tr(ids::DIRECTORIES_CHECK_BUTTON),
            tokens::ACCENT_MUTED,
            tokens::ACCENT_LIGHT,
            BUTTON_HEIGHT,
            true,
            Msg::RunDirCheck,
        )
    });
    body.push(Element::container("dir-check-bottom").layout(LayoutStyle {
        size: Size {
            width: Dimension::Auto,
            height: Dimension::Px(BOTTOM_GAP),
        },
        shrink: 0.0,
        ..LayoutStyle::default()
    }));
    look::dialog_card(
        keys::DIR_CHECK_DIALOG,
        &tr(ids::DIRECTORIES_CHECK_POPUP_TITLE),
        DialogLook::PANEL,
        body,
    )
}

/// Cedinia's close button is a plain X.
const CLOSE_LABEL: &str = "X";

#[cfg(test)]
mod tests {
    use super::size_text;

    #[test]
    fn sizes_use_binary_units() {
        assert_eq!(size_text(512), "512 B");
        assert_eq!(size_text(1536), "1.5 KB");
        assert_eq!(size_text(3 * 1024 * 1024), "3.0 MB");
        assert_eq!(size_text(5 * 1024 * 1024 * 1024), "5.00 GB");
    }
}
