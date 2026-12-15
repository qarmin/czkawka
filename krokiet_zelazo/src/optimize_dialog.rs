//! The dialogs of the Video Optimizer's two modes: Re-encode videos (Transcode) with the encoder, quality, noise
//! reduction, size and fps limits and the custom ffmpeg command, and Crop videos with the optional re-encode.

use czkawka_core::tools::video_optimizer::{NoiseReductionMethod, VideoCodec};
use krokiet_zelazo_widgets::{
    controls::{accent_button, dialog_button, fixed, text},
    slider::slider_enabled,
};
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
const CUSTOM_COMMAND_HINT: &str = "Command with {PATH} for input file. Output path is appended automatically.";
const CRF_HINT: &str = "Lower value = better quality. 0 is nearly lossless, 51 is worst. Recommended: 18-28.";
const NOISE_HINT: &str = "Noise reduction may significantly increase encoding time.";
const NOISE_STRENGTH_HINT: &str = "1 = minimal, 10 = maximum noise reduction.";
/// The libraries ffmpeg encodes each codec of [`Combo::VideoCodec`] with.
const DEFAULT_QUALITY: u32 = 23;
const DEFAULT_NOISE_STRENGTH: u32 = 5;
const DEFAULT_MAX_SIZE: u32 = 1920;
const DEFAULT_MAX_FPS: u32 = 60;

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

/// Slint's `PopupCenteredText` stretches vertically and centres its text, so it takes the room a short dialog leaves.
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
            "Noise reduction strength",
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
    lines.push(option_row(app, DialogOption::CustomCommand));
    if on(DialogOption::CustomCommand) {
        lines.push(hint_line("optimize-custom-hint", CUSTOM_COMMAND_HINT));
        lines.push(field(cx, settings, TextField::CustomFfmpeg, true));
        lines.push(dialog_button(
            "optimize-template",
            None,
            "Generate template",
            true,
            Msg::SettingText(TextField::CustomFfmpeg, template(app)),
        ));
    }
    lines
}

/// An ffmpeg command that does what the encoder settings above it say, to edit.
fn template(app: &Krokiet) -> String {
    let settings = &app.settings;
    let on = |option| settings.is_on(Switch::Dialog(option));
    let codec = settings
        .pick(
            Combo::VideoCodec,
            [VideoCodec::H265, VideoCodec::H264, VideoCodec::Vp9, VideoCodec::Av1],
        )
        .unwrap_or(VideoCodec::H265);
    let noise = match settings.pick(Combo::NoiseReduction, [false, true]) {
        Some(true) => NoiseReductionMethod::Hqdn3d,
        _ => NoiseReductionMethod::None,
    };
    let limits = TemplateLimits {
        size: on(DialogOption::LimitSize).then(|| {
            (
                settings.number(TextField::OptimizeMaxWidth).unwrap_or(DEFAULT_MAX_SIZE),
                settings
                    .number(TextField::OptimizeMaxHeight)
                    .unwrap_or(DEFAULT_MAX_SIZE),
            )
        }),
        fps: on(DialogOption::LimitFps).then(|| settings.number(TextField::OptimizeMaxFps).unwrap_or(DEFAULT_MAX_FPS)),
    };
    ffmpeg_template(
        codec,
        settings.number(TextField::VideoQuality).unwrap_or(DEFAULT_QUALITY),
        &noise,
        settings
            .number(TextField::NoiseStrength)
            .unwrap_or(DEFAULT_NOISE_STRENGTH),
        &limits,
    )
}

struct TemplateLimits {
    size: Option<(u32, u32)>,
    fps: Option<u32>,
}

fn ffmpeg_template(
    codec: VideoCodec,
    quality: u32,
    noise: &NoiseReductionMethod,
    strength: u32,
    limits: &TemplateLimits,
) -> String {
    let mut parts = vec![
        "ffmpeg".to_owned(),
        "-i".into(),
        "{PATH}".into(),
        "-nostdin".into(),
        "-c:v".into(),
        codec.as_str().into(),
        "-crf".into(),
        quality.to_string(),
    ];
    let mut filters = Vec::new();
    if let Some((width, height)) = limits.size {
        filters.push(format!(
            "scale='min({width},iw):min({height},ih):force_original_aspect_ratio=decrease'"
        ));
    }
    filters.extend(noise.to_ffmpeg_filter(strength));
    if let Some(fps) = limits.fps {
        filters.push(format!("fps={fps}"));
    }
    if !filters.is_empty() {
        parts.extend(["-vf".into(), filters.join(",")]);
    }
    parts.extend(["-c:a".into(), "copy".into()]);
    parts.join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_template_carries_noise_size_and_fps_filters_in_krokiets_order() {
        let plain = ffmpeg_template(
            VideoCodec::H265,
            23,
            &NoiseReductionMethod::None,
            5,
            &TemplateLimits { size: None, fps: None },
        );
        assert_eq!(plain, "ffmpeg -i {PATH} -nostdin -c:v libx265 -crf 23 -c:a copy");
        let full = ffmpeg_template(
            VideoCodec::Av1,
            30,
            &NoiseReductionMethod::Hqdn3d,
            5,
            &TemplateLimits {
                size: Some((1280, 720)),
                fps: Some(30),
            },
        );
        assert_eq!(
            full,
            "ffmpeg -i {PATH} -nostdin -c:v libsvtav1 -crf 30 -vf scale='min(1280,iw):min(720,ih):force_original_aspect_ratio=decrease',hqdn3d=4.0:3.0:6.0:4.5,fps=30 -c:a copy"
        );
    }
}
