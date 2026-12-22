//! The Find references popup of Broken Files: what it does and how many camera profiles are remembered, then, while it
//! runs, the two steps (searching for videos, reading their camera settings), left only by Stop.

use czkawka_core::common::progress_data::ToolStage;
use zelazo::{
    app::{Element, ViewCx},
    ir::{
        Dimension, Edges, FlexDirection, LayoutStyle, Size,
        tokens::{color, typography},
    },
};

use crate::{
    Krokiet, Msg,
    confirm::{frame_ok_only, frame_sized},
    optimize_dialog::{hint_line, spacer},
    options::TextField,
    scan::bar,
    settings::row,
    settings_sections::field,
    widgets::controls::{accent_button, button, text},
};

const WIDTH: f32 = 540.0;
const BODY_PADDING: f32 = 12.0;
const GAP: f32 = 6.0;
const SPACER_HEIGHT: f32 = 6.0;
const PERCENT: usize = 100;

const INTRO: &str = "Reads how your healthy videos were recorded (the encoder settings of each camera). A broken video from the same camera can then be repaired without choosing a reference file.";
const FOLDERS_HINT: &str = "Choose folders with videos that play fine. Only .mp4, .m4v, .mov, .3gp and .3g2 files are read and nothing is changed.";
const LIMIT_HINT: &str = "A profile is about 1 KB and 0 means no limit. Keeping more only makes repairs a little slower, while a dropped profile can make a file unrecoverable, so raise the limit rather than lower it.";

pub fn view(app: &Krokiet, cx: &ViewCx) -> Element<Msg> {
    match app
        .action
        .as_ref()
        .and_then(crate::backend::action_run::ActionRun::data)
    {
        Some(data) => running(&data),
        None => idle(app, cx),
    }
}

fn column(key: &str, lines: Vec<Element<Msg>>) -> Element<Msg> {
    Element::container(key.to_owned())
        .layout(LayoutStyle {
            direction: FlexDirection::Column,
            gap: GAP,
            shrink: 0.0,
            size: Size {
                width: Dimension::Auto,
                height: Dimension::Auto,
            },
            ..LayoutStyle::default()
        })
        .with_children(lines)
}

fn body(key: &str, content: impl Into<String>) -> Element<Msg> {
    text(key, content, typography::BODY, color::ON_SURFACE)
}

fn idle(app: &Krokiet, cx: &ViewCx) -> Element<Msg> {
    let mut lines = vec![
        body("references-intro", INTRO),
        hint_line("references-folders-hint", FOLDERS_HINT),
        body(
            "references-count",
            format!("Remembered camera profiles: {}", app.reference_profiles),
        ),
        spacer("references-gap", SPACER_HEIGHT),
        body("references-limit-label", "Maximum number of remembered profiles"),
        row(
            "references-limit",
            vec![
                field(cx, &app.settings, TextField::ReferenceProfilesLimit, true),
                button(
                    "references-clear",
                    None,
                    "Clear remembered profiles",
                    app.reference_profiles > 0,
                    Msg::ClearReferences,
                ),
            ],
        ),
        hint_line("references-limit-hint", LIMIT_HINT),
    ];
    if !app.reference_note.is_empty() {
        lines.extend(
            app.reference_note
                .lines()
                .enumerate()
                .map(|(index, line)| body(&format!("references-note-{index}"), line)),
        );
    }
    frame_sized(
        "Find references",
        (WIDTH, None),
        vec![column("references-body", lines)],
        Some(accent_button(
            "dialog-ok",
            "Choose folders and search",
            Msg::ChooseReferenceFolders,
        )),
    )
}

fn running(data: &czkawka_core::common::progress_data::ProgressData) -> Element<Msg> {
    let reading = data.stage == ToolStage::CollectingVideoReferences;
    let searching = if reading {
        format!("1. Searching for videos: found {}", data.entries_to_check)
    } else {
        format!("1. {}", data.label())
    };
    let mut lines = vec![body("references-step-search", searching)];
    if reading {
        let percent = (data.entries_checked * PERCENT)
            .checked_div(data.entries_to_check)
            .unwrap_or(0);
        lines.push(body("references-step-read", format!("2. {}", data.label())));
        lines.push(bar("references-bar", u32::try_from(percent).unwrap_or(100)));
    } else {
        lines.push(body("references-step-read", "2. Reading camera settings: waiting"));
    }
    frame_ok_only(
        "Find references",
        (WIDTH, None),
        vec![column("references-body", lines)],
        accent_button("dialog-ok", "Stop", Msg::Stop),
        Edges::all(BODY_PADDING),
        "",
    )
}
