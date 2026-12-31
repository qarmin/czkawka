//! The Repair confirmation of Broken Files: how far a repair may go, where the copy goes, an optional healthy file
//! from the same source, and whether the original is replaced.

use zelazo::{
    app::{Element, ViewCx},
    ir::{
        Dimension, Edges, FlexDirection, LayoutStyle, Size,
        tokens::{color, typography},
    },
};

use crate::{
    Krokiet, Msg,
    confirm::{frame_sized, option_row},
    optimize_dialog::{centered, spacer},
    options::{DialogOption, TextField},
    settings::row,
    settings_sections::field,
    widgets::controls::{accent_button, button, text},
};

const WIDTH: f32 = 500.0;
const HEIGHT: f32 = 420.0;
const BLOCK_PAD: f32 = 9.0;
const LABEL_GAP: f32 = 2.0;
const SPACER_HEIGHT: f32 = 4.0;

/// The two fields of the dialog that a chooser fills.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RepairPath {
    OutputDir,
    Reference,
}

impl RepairPath {
    pub const fn field(self) -> TextField {
        match self {
            Self::OutputDir => TextField::RepairOutputDir,
            Self::Reference => TextField::RepairReference,
        }
    }

    const fn is_folder(self) -> bool {
        matches!(self, Self::OutputDir)
    }

    pub const fn chooser_title(self) -> &'static str {
        if self.is_folder() {
            "Choose the output folder"
        } else {
            "Choose the reference file"
        }
    }

    const fn key(self) -> &'static str {
        match self {
            Self::OutputDir => "repair-output",
            Self::Reference => "repair-reference",
        }
    }

    const fn label(self) -> &'static str {
        match self {
            Self::OutputDir => "Output folder (empty - next to the originals)",
            Self::Reference => "Reference file (optional, a healthy file from the same source)",
        }
    }

    pub const fn directory(self) -> bool {
        self.is_folder()
    }
}

pub fn view(app: &Krokiet, cx: &ViewCx) -> Element<Msg> {
    let lines = vec![
        centered("repair-question", "Are you sure you want to repair the selected files?"),
        path_line(app, cx, RepairPath::OutputDir),
        path_line(app, cx, RepairPath::Reference),
        spacer("repair-gap", SPACER_HEIGHT),
        option_row(app, DialogOption::RepairReplaceOriginal),
    ];
    frame_sized(
        "Repair files",
        (WIDTH, Some(HEIGHT)),
        lines,
        Some(accent_button("dialog-ok", "OK", Msg::Confirm)),
    )
}

fn path_line(app: &Krokiet, cx: &ViewCx, which: RepairPath) -> Element<Msg> {
    let key = which.key();
    Element::container(key.to_owned())
        .layout(LayoutStyle {
            direction: FlexDirection::Column,
            gap: LABEL_GAP,
            shrink: 0.0,
            padding: Edges {
                bottom: BLOCK_PAD,
                ..Edges::default()
            },
            size: Size {
                width: Dimension::Auto,
                height: Dimension::Auto,
            },
            ..LayoutStyle::default()
        })
        .child(text(
            format!("{key}-label"),
            which.label(),
            typography::BODY,
            color::ON_SURFACE,
        ))
        .child(row(
            &format!("{key}-input"),
            vec![
                field(cx, &app.settings, which.field(), true),
                button(
                    &format!("{key}-choose"),
                    None,
                    "Choose",
                    true,
                    Msg::ChooseRepairPath(which),
                ),
            ],
        ))
}
