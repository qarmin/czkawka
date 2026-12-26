//! The dialogs of the Video Optimizer's two modes: Re-encode videos (Transcode) with the encoder, quality, noise
//! reduction, size and fps limits, and Crop videos with the optional re-encode.

use zelazo::{
    app::{Element, ViewCx},
    ir::{
        Align, Dimension, Edges, FlexDirection, Justify, LayoutStyle, Overflow, Size,
        tokens::{color, typography},
    },
};

use crate::{
    Krokiet, Msg,
    confirm::{frame_sized, option_row, tight_option_row},
    options::{Combo, DialogOption, Switch, TextField},
    settings::{disabled_combo_box, hint, row, sized_combo_box},
    settings_sections::field,
    tool_settings::value_box,
    widgets::{
        controls::{accent_button, fixed, text},
        slider::slider_enabled,
    },
};

const WIDTH: f32 = 460.0;
const CROP_WIDTH: f32 = 440.0;
const REENCODE_HEIGHT: f32 = 600.0;
const CROP_HEIGHT: f32 = 320.0;
const MAX_QUALITY: u32 = 51;
const MAX_NOISE_STRENGTH: u32 = 10;
const SCROLL_BAR_ROOM: f32 = 0.0;
const LINE_GAP: f32 = 0.0;
const BLOCK_PAD: f32 = 9.0;
/// Krokiet puts its fields 6 px closer to the label below than its combo boxes.
const FIELD_BOTTOM_PAD: f32 = 3.0;
const LIST_TOP_PAD: f32 = 15.0;
/// The trailing spacer Krokiet's lists end with.
const LIST_BOTTOM_PAD: f32 = 16.0;
const QUESTION_PAD: f32 = 9.0;
const CENTERED_GAP: f32 = 2.0;
const SLIDER_END_INSET: f32 = 10.0;
const HINT_INSET: f32 = 0.0;
/// Krokiet puts the options 5 px higher after the noise hint and the width field 5 px lower after them.
const OPTIONS_SHIFT: f32 = 5.0;
const ROW_SPACING: f32 = 8.0;
const COMBO_HEIGHT: f32 = 32.0;
const CRF_HINT: &str = "Lower value = better quality. 0 is nearly lossless, 51 is worst. Recommended: 18-28.";
const NOISE_HINT: &str = "Noise reduction may significantly increase encoding time.";
const NOISE_STRENGTH_HINT: &str = "1 = minimal, 10 = maximum noise reduction.";

pub fn view(app: &Krokiet, cx: &ViewCx) -> Element<Msg> {
    let crop = app.settings.pick(Combo::OptimizerMode, [true, false]) == Some(true);
    let lines = if crop {
        crop_lines(app, cx)
    } else {
        reencode_lines(app, cx)
    };
    let (title, width, height) = if crop {
        ("Crop videos", CROP_WIDTH, CROP_HEIGHT)
    } else {
        ("Re-encode videos", WIDTH, REENCODE_HEIGHT)
    };
    let list = Element::container("optimize-lines")
        .layout(LayoutStyle {
            direction: FlexDirection::Column,
            gap: LINE_GAP,
            padding: Edges {
                top: LIST_TOP_PAD,
                right: SCROLL_BAR_ROOM,
                bottom: LIST_BOTTOM_PAD,
                ..Edges::default()
            },
            grow: 1.0,
            basis: Dimension::Px(0.0),
            size: Size {
                width: Dimension::Percent(100.0),
                height: Dimension::Auto,
            },
            overflow_y: Overflow::Scroll,
            ..LayoutStyle::default()
        })
        .with_children(lines);
    frame_sized(
        title,
        (width, Some(height)),
        vec![list],
        Some(accent_button("dialog-ok", "OK", Msg::Confirm)),
    )
}

/// The text stretches vertically and is centred, so it takes the room a short dialog leaves.
fn centered(key: &str, content: &str) -> Element<Msg> {
    Element::container(key.to_owned())
        .layout(LayoutStyle {
            align_items: Align::Center,
            justify: Justify::Center,
            grow: 1.0,
            shrink: 0.0,
            padding: Edges {
                bottom: QUESTION_PAD,
                ..Edges::default()
            },
            ..LayoutStyle::default()
        })
        .child(text(
            format!("{key}-text"),
            content,
            typography::BODY,
            color::ON_SURFACE,
        ))
}

fn combo_line(app: &Krokiet, key: &str, combo: Combo, enabled: bool) -> Element<Msg> {
    Element::container(key.to_owned())
        .layout(LayoutStyle {
            direction: FlexDirection::Column,
            gap: CENTERED_GAP,
            shrink: 0.0,
            padding: Edges {
                bottom: BLOCK_PAD,
                ..Edges::default()
            },
            ..LayoutStyle::default()
        })
        .child(text(
            format!("{key}-label"),
            combo.label(),
            typography::BODY,
            color::ON_SURFACE,
        ))
        .child(if enabled {
            sized_combo_box(&app.settings, &format!("{key}-combo"), combo, COMBO_HEIGHT)
        } else {
            disabled_combo_box(&app.settings, &format!("{key}-combo"), combo, COMBO_HEIGHT)
        })
}

fn slider_line(
    app: &Krokiet,
    cx: &ViewCx,
    key: &str,
    label: &str,
    field: TextField,
    range: (u32, u32),
    enabled: bool,
) -> Element<Msg> {
    let value: u32 = app.settings.number(field).unwrap_or(range.0).clamp(range.0, range.1);
    Element::container(key.to_owned())
        .layout(LayoutStyle {
            direction: FlexDirection::Column,
            gap: CENTERED_GAP,
            shrink: 0.0,
            padding: Edges {
                bottom: BLOCK_PAD,
                ..Edges::default()
            },
            ..LayoutStyle::default()
        })
        .child(text(format!("{key}-label"), label, typography::BODY, color::ON_SURFACE))
        .child(
            Element::container(format!("{key}-pad"))
                .layout(LayoutStyle {
                    direction: FlexDirection::Column,
                    padding: Edges {
                        right: SLIDER_END_INSET,
                        ..Edges::default()
                    },
                    ..LayoutStyle::default()
                })
                .child(crate::tool_settings::slider_row(slider_content(
                    cx, key, label, value, range, enabled, field,
                ))),
        )
}

fn slider_content(
    cx: &ViewCx,
    key: &str,
    label: &str,
    value: u32,
    range: (u32, u32),
    enabled: bool,
    field: TextField,
) -> Element<Msg> {
    row(
        &format!("{key}-row"),
        vec![
            slider_enabled(
                &format!("{key}-slider"),
                label,
                value as f32,
                (range.0 as f32, range.1 as f32),
                enabled,
                move |chosen| Msg::SettingText(field, format!("{}", chosen.round())),
            ),
            value_box(
                cx,
                &format!("{key}-value"),
                format!("{value} / {}", range.1),
                &format!("{0} / {0}", range.1),
            ),
        ],
    )
}

fn hint_line(key: &str, content: &str) -> Element<Msg> {
    hint_line_below(key, content, BLOCK_PAD)
}

fn hint_line_below(key: &str, content: &str, bottom: f32) -> Element<Msg> {
    Element::container(key.to_owned())
        .layout(LayoutStyle {
            direction: FlexDirection::Column,
            shrink: 0.0,
            padding: Edges {
                left: HINT_INSET,
                bottom,
                ..Edges::default()
            },
            ..LayoutStyle::default()
        })
        .child(hint(&format!("{key}-text"), content))
}

fn field_line(app: &Krokiet, cx: &ViewCx, key: &str, label: &str, which: TextField, enabled: bool) -> Element<Msg> {
    Element::container(key.to_owned())
        .layout(LayoutStyle {
            direction: FlexDirection::Column,
            gap: CENTERED_GAP,
            shrink: 0.0,
            padding: Edges {
                bottom: FIELD_BOTTOM_PAD,
                ..Edges::default()
            },
            ..LayoutStyle::default()
        })
        .child(text(format!("{key}-label"), label, typography::BODY, color::ON_SURFACE))
        .child(row(
            &format!("{key}-input"),
            vec![field(cx, &app.settings, which, enabled)],
        ))
}

fn spacer(key: &str, height: f32) -> Element<Msg> {
    Element::container(key.to_owned()).layout(LayoutStyle {
        size: Size {
            width: Dimension::Auto,
            height: Dimension::Px(height),
        },
        shrink: 0.0,
        ..LayoutStyle::default()
    })
}

fn crop_lines(app: &Krokiet, cx: &ViewCx) -> Vec<Element<Msg>> {
    let reencode = app.settings.is_on(Switch::Dialog(DialogOption::CropReencode));
    let mut lines = vec![
        centered(
            "optimize-question",
            "Are you sure you want to crop the selected videos?",
        ),
        tight_option_row(app, DialogOption::CropReencode),
        spacer("optimize-crop-gap", ROW_SPACING),
        combo_line(app, "optimize-codec", Combo::VideoCodec, reencode),
        slider_line(
            app,
            cx,
            "optimize-quality",
            "Video quality (CRF)",
            TextField::VideoQuality,
            (0, MAX_QUALITY),
            reencode,
        ),
    ];
    lines.push(tight_option_row(app, DialogOption::OptimizeOverwrite));
    lines
}

fn reencode_lines(app: &Krokiet, cx: &ViewCx) -> Vec<Element<Msg>> {
    let settings = &app.settings;
    let on = |option| settings.is_on(Switch::Dialog(option));
    let mut lines = vec![
        centered(
            "optimize-question",
            "Are you sure you want to re-encode the selected videos?",
        ),
        combo_line(app, "optimize-codec", Combo::VideoCodec, true),
        combo_line(app, "optimize-hardware", Combo::HardwareEncoder, true),
        slider_line(
            app,
            cx,
            "optimize-quality",
            "Video quality (CRF)",
            TextField::VideoQuality,
            (0, MAX_QUALITY),
            true,
        ),
        hint_line("optimize-crf-hint", CRF_HINT),
        combo_line(app, "optimize-noise", Combo::NoiseReduction, true),
    ];
    if settings.chosen_index(Combo::NoiseReduction) != 0 {
        lines.push(slider_line(
            app,
            cx,
            "optimize-noise-strength",
            "NR Strength",
            TextField::NoiseStrength,
            (1, MAX_NOISE_STRENGTH),
            true,
        ));
        lines.push(hint_line("optimize-noise-strength-hint", NOISE_STRENGTH_HINT));
    }
    lines.push(hint_line_below(
        "optimize-noise-hint",
        NOISE_HINT,
        BLOCK_PAD - OPTIONS_SHIFT,
    ));
    lines.push(option_row(app, DialogOption::FailIfBigger));
    lines.push(option_row(app, DialogOption::OptimizeOverwrite));
    lines.push(option_row(app, DialogOption::LimitSize));
    lines.push(Element::container("optimize-options-gap").layout(LayoutStyle {
        size: fixed(1.0, OPTIONS_SHIFT),
        shrink: 0.0,
        ..LayoutStyle::default()
    }));
    lines.push(field_line(
        app,
        cx,
        "optimize-width",
        "Max width:",
        TextField::OptimizeMaxWidth,
        on(DialogOption::LimitSize),
    ));
    lines.push(field_line(
        app,
        cx,
        "optimize-height",
        "Max height:",
        TextField::OptimizeMaxHeight,
        on(DialogOption::LimitSize),
    ));
    lines.push(option_row(app, DialogOption::LimitFps));
    lines.push(field_line(
        app,
        cx,
        "optimize-fps",
        "Max fps:",
        TextField::OptimizeMaxFps,
        on(DialogOption::LimitFps),
    ));
    lines
}
