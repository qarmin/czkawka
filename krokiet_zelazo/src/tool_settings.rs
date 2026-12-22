//! The popup of a tool's own settings ("Subsettings - Duplicate Files"): rows of combo boxes, checkboxes and sliders
//! in a dialog with an OK button; what each tool has is in `tool_options`.

use krokiet_zelazo_widgets::{
    controls::{BUTTON_HEIGHT, accent_button, checkbox, dialog_button, style, text},
    tokens,
};
use zelazo::{
    app::{Element, Key, ViewCx},
    ir::{
        Align, Dimension, Edges, FlexDirection, Justify, LayoutStyle, Position, Role, Size,
        tokens::{color, radius, typography},
    },
};

use crate::{
    DataSource, Msg,
    data::Tool,
    options::{Combo, SubCheck, Switch},
    settings::{SettingsState, hint, row, sized_combo_box, slug},
    tool_options::{Item, View, items},
};

const WIDTH: f32 = 518.0;
/// The field and Reset button of Temporary Files sit in a row 4 px taller than the other rows.
/// Krokiet's note under a checkbox sits this much lower than the port's flow puts it.
const HINT_AFTER_CHECK_SHIFT: f32 = 2.0;
const EMPTY_TITLE: &str = "Subsettings -";
const RESET_ROW: f32 = 34.0;
const CHECK_ROW: f32 = 18.0;
const TALL_CHECK_ROW: f32 = 37.0;
const LOOSE_CHECK_ROW: f32 = 24.0;
const SUB_LABEL_HEIGHT: f32 = 20.0;
const COMBO_HEIGHT: f32 = 32.0;
const SLIDER_ROW: f32 = 20.0;
const GROUP_SPACE: f32 = 6.0;
const BODY_BOTTOM: f32 = 15.0;
const TITLE_HEIGHT: f32 = 30.0;
const LABEL_HEIGHT: f32 = 23.0;
/// Krokiet wraps the hints at the width of the popup minus 36 px, 16 px narrower than the body.
const HINT_INSET: f32 = 16.0;

/// A row of a label, a slider and its value, as high as Krokiet's `SliderWrapper`.
pub(crate) fn slider_row(row: Element<Msg>) -> Element<Msg> {
    row.layout(LayoutStyle {
        gap: 5.0,
        align_items: Align::Center,
        size: Size {
            width: Dimension::Auto,
            height: Dimension::Px(SLIDER_ROW),
        },
        shrink: 0.0,
        ..LayoutStyle::default()
    })
}

/// The value after a slider, right-aligned in the room of the widest one it can show, as Krokiet's `SliderWrapper`
/// does with `max_end_text`, so the track ends in the same place whatever the value.
pub(crate) fn value_box(cx: &ViewCx, key: &str, shown: String, widest: &str) -> Element<Msg> {
    let width = cx
        .caret_offsets(widest, typography::BODY)
        .and_then(|offsets| offsets.last().copied())
        .unwrap_or(0.0);
    Element::container(format!("{key}-value-box"))
        .layout(LayoutStyle {
            justify: Justify::End,
            size: Size {
                width: Dimension::Px(width.ceil()),
                height: Dimension::Auto,
            },
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .child(text(format!("{key}-value"), shown, typography::BODY, color::ON_SURFACE))
}

fn narrow<Msg: Clone + 'static>(key: &str, hint: Element<Msg>) -> Element<Msg> {
    narrow_shifted(key, hint, 0.0)
}

/// [`narrow`] drawn `shift` px lower without moving what follows it.
fn narrow_shifted<Msg: Clone + 'static>(key: &str, hint: Element<Msg>, shift: f32) -> Element<Msg> {
    Element::container(format!("{key}-inset"))
        .layout(LayoutStyle {
            direction: FlexDirection::Column,
            inset: Edges {
                top: Some(shift),
                ..Edges::default()
            },
            padding: Edges {
                right: HINT_INSET,
                ..Edges::all(0.0)
            },
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .child(hint)
}

pub fn view(cx: &ViewCx, state: &SettingsState, (tool, source): (Tool, DataSource)) -> Element<Msg> {
    let mut rows = Vec::new();
    let audio = state.is_on(Switch::Sub(Tool::SimilarVideos, SubCheck::VideoAudio));
    let preset = if audio { Combo::AudioPreset } else { Combo::VideoPreset };
    let view = View {
        crop: state.pick(Combo::OptimizerMode, [true, false]) == Some(true),
        audio,
        custom_preset: state.chosen_index(preset) == 0,
        fingerprint: state.chosen_index(Combo::MusicCheckType) == 1,
        limited_charset: state.is_on(Switch::Sub(Tool::BadNames, SubCheck::LimitedCharset)),
        mock: matches!(source, DataSource::Mock),
    };
    let mut after_check = false;
    for item in items(tool, view) {
        let this_is_check = matches!(item, Item::Check(_) | Item::TallCheck(_) | Item::LooseCheck(_));
        match item {
            Item::Group(title, note) => {
                if !rows.is_empty() {
                    rows.push(
                        Element::container(format!("group-{}-space", slug(title))).layout(LayoutStyle {
                            size: Size {
                                width: Dimension::Auto,
                                height: Dimension::Px(GROUP_SPACE),
                            },
                            shrink: 0.0,
                            ..LayoutStyle::default()
                        }),
                    );
                }
                rows.push(
                    Element::container(format!("group-{}-line", slug(title)))
                        .layout(LayoutStyle {
                            align_items: Align::Center,
                            size: Size {
                                width: Dimension::Auto,
                                height: Dimension::Px(LABEL_HEIGHT),
                            },
                            shrink: 0.0,
                            ..LayoutStyle::default()
                        })
                        .child(text(
                            format!("group-{}", slug(title)),
                            title,
                            tokens::TAB,
                            color::ON_SURFACE,
                        )),
                );
                let key = format!("group-{}-hint", slug(title));
                rows.push(narrow(&key, hint(&key, note)));
            }
            Item::Combo(combo) => {
                let label = combo.label();
                let key = format!("subsetting-{}", slug(label));
                rows.push(
                    row(
                        &key,
                        vec![
                            text(format!("{key}-label"), label, typography::BODY, color::ON_SURFACE),
                            sized_combo_box(state, &format!("{key}-combo"), combo, COMBO_HEIGHT),
                        ],
                    )
                    .layout(LayoutStyle {
                        gap: 5.0,
                        align_items: Align::Center,
                        size: Size {
                            width: Dimension::Auto,
                            height: Dimension::Px(COMBO_HEIGHT),
                        },
                        shrink: 0.0,
                        ..LayoutStyle::default()
                    }),
                );
            }
            Item::Check(option) | Item::TallCheck(option) | Item::LooseCheck(option) => {
                let height = match item {
                    Item::TallCheck(_) => TALL_CHECK_ROW,
                    Item::LooseCheck(_) => LOOSE_CHECK_ROW,
                    _ => CHECK_ROW,
                };
                let switch = Switch::Sub(tool, option);
                let label = switch.label();
                let key = format!("subsetting-{}", slug(label));
                rows.push(
                    row(
                        &key,
                        vec![
                            checkbox(&format!("{key}-box"), label, state.is_on(switch), Msg::Switch(switch)),
                            text(format!("{key}-label"), label, typography::BODY, color::ON_SURFACE),
                        ],
                    )
                    .layout(LayoutStyle {
                        gap: 12.0,
                        align_items: Align::Center,
                        size: Size {
                            width: Dimension::Auto,
                            height: Dimension::Px(height),
                        },
                        shrink: 0.0,
                        ..LayoutStyle::default()
                    }),
                );
            }
            Item::Label(label) => {
                let key = format!("subsetting-{}", slug(label));
                rows.push(
                    Element::container(format!("{key}-line"))
                        .layout(LayoutStyle {
                            align_items: Align::Center,
                            size: Size {
                                width: Dimension::Auto,
                                height: Dimension::Px(LABEL_HEIGHT),
                            },
                            shrink: 0.0,
                            ..LayoutStyle::default()
                        })
                        .child(text(key, label, typography::BODY, color::ON_SURFACE)),
                );
            }
            Item::SubLabel(label) => {
                let key = format!("subsetting-{}", slug(label));
                rows.push(
                    Element::container(format!("{key}-line"))
                        .layout(LayoutStyle {
                            align_items: Align::Center,
                            size: Size {
                                width: Dimension::Auto,
                                height: Dimension::Px(SUB_LABEL_HEIGHT),
                            },
                            shrink: 0.0,
                            ..LayoutStyle::default()
                        })
                        .child(text(key, label, typography::BODY, color::ON_SURFACE)),
                );
            }
            Item::Gap(height) => {
                rows.push(Element::container(format!("gap-{}", rows.len())).layout(LayoutStyle {
                    size: Size {
                        width: Dimension::Auto,
                        height: Dimension::Px(height),
                    },
                    shrink: 0.0,
                    ..LayoutStyle::default()
                }));
            }
            Item::Hint(note) => {
                let key = format!("subsetting-hint-{}", rows.len());
                let shift = if after_check { HINT_AFTER_CHECK_SHIFT } else { 0.0 };
                rows.push(narrow_shifted(&key, hint(&key, note), shift));
            }
            Item::Number(label, field) => {
                let key = format!("subsetting-{}", slug(label));
                rows.push(row(
                    &key,
                    vec![
                        text(format!("{key}-label"), label, typography::BODY, color::ON_SURFACE),
                        crate::settings_sections::field(cx, state, field, true),
                    ],
                ));
            }
            Item::Resettable(label, field) => {
                let key = format!("subsetting-{}", slug(label));
                rows.push(row(
                    &key,
                    vec![
                        text(format!("{key}-label"), label, typography::BODY, color::ON_SURFACE),
                        crate::settings_sections::field(cx, state, field, true),
                        dialog_button(
                            &format!("{key}-reset"),
                            None,
                            "Reset",
                            true,
                            Msg::SettingText(field, field.default_text()),
                        ),
                    ],
                ));
            }
            Item::ResettableField(field) => {
                let key = format!("subsetting-{}", field.as_str());
                rows.push(
                    row(
                        &key,
                        vec![
                            crate::settings_sections::field(cx, state, field, true),
                            dialog_button(
                                &format!("{key}-reset"),
                                None,
                                "Reset",
                                true,
                                Msg::SettingText(field, field.default_text()),
                            ),
                        ],
                    )
                    .layout(LayoutStyle {
                        gap: 5.0,
                        align_items: Align::Center,
                        size: Size {
                            width: Dimension::Auto,
                            height: Dimension::Px(RESET_ROW),
                        },
                        shrink: 0.0,
                        ..LayoutStyle::default()
                    }),
                );
            }
            Item::Detail(slider) => {
                let key = format!("subsetting-{}", slider.key());
                let (low, high) = slider.range();
                let value = slider.value(&state.disk_view.detail);
                rows.push(
                    row(
                        &key,
                        vec![
                            text(
                                format!("{key}-label"),
                                slider.label(),
                                typography::BODY,
                                color::ON_SURFACE,
                            ),
                            krokiet_zelazo_widgets::slider::slider(
                                &format!("{key}-slider"),
                                slider.label(),
                                value as f32,
                                (low as f32, high as f32),
                                move |chosen| Msg::DiskDetail(slider, chosen.round() as u32),
                            ),
                            value_box(cx, &key, slider.shown(&state.disk_view.detail), slider.widest()),
                        ],
                    )
                    .layout(LayoutStyle {
                        gap: 12.0,
                        align_items: Align::Center,
                        size: Size {
                            width: Dimension::Auto,
                            height: Dimension::Px(SLIDER_ROW),
                        },
                        shrink: 0.0,
                        ..LayoutStyle::default()
                    }),
                );
            }
            Item::Slider(spec) => {
                let key = format!("subsetting-{}", slug(spec.label));
                let position = spec.position(state.number::<f64>(spec.field).unwrap_or(0.0));
                rows.push(slider_row(row(
                    &key,
                    vec![
                        text(format!("{key}-label"), spec.label, typography::BODY, color::ON_SURFACE),
                        krokiet_zelazo_widgets::slider::slider(
                            &format!("{key}-slider"),
                            spec.label,
                            position as f32,
                            (spec.range.0 as f32, spec.range.1 as f32),
                            move |chosen| Msg::SettingText(spec.field, spec.stored(chosen)),
                        ),
                        value_box(cx, &key, spec.shown(position), &spec.shown(spec.range.1)),
                    ],
                )));
            }
        }
        after_check = this_is_check;
    }
    let has_rows = !rows.is_empty();
    // Krokiet shows a tool without settings as an empty dialog with a dangling dash.
    let title = if has_rows {
        format!("Subsettings - {}", tool.name())
    } else {
        EMPTY_TITLE.to_owned()
    };
    let title_bar = Element::container("subsettings-title")
        .layout(LayoutStyle {
            size: Size {
                width: Dimension::Auto,
                height: Dimension::Px(TITLE_HEIGHT),
            },
            align_items: Align::Center,
            justify: Justify::Center,
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .style(style(Some(tokens::DIALOG_TITLE), None, None))
        .child(text(
            "subsettings-title-text",
            title.clone(),
            typography::BODY,
            color::ON_SURFACE,
        ));
    let body = Element::container("subsettings-body")
        .layout(LayoutStyle {
            direction: FlexDirection::Column,
            gap: 5.0,
            padding: Edges {
                top: 10.0,
                right: 10.0,
                bottom: BODY_BOTTOM,
                left: 10.0,
            },
            ..LayoutStyle::default()
        })
        .style(style(Some(tokens::DIALOG_BODY), None, None))
        .with_children(rows);
    let footer = Element::container("subsettings-footer")
        .layout(LayoutStyle {
            align_items: Align::Center,
            padding: Edges::symmetric(0.0, 10.0),
            size: Size {
                width: Dimension::Auto,
                height: Dimension::Px(BUTTON_HEIGHT + 22.0),
            },
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .style(style(Some(tokens::DIALOG_FOOTER), None, None))
        .child(accent_button("subsettings-ok", "OK", Msg::ClosePopup));
    let dialog = Element::new("subsettings", Role::Dialog)
        .named(title)
        .layout(LayoutStyle {
            direction: FlexDirection::Column,
            padding: Edges::all(crate::confirm::DIALOG_BORDER_WIDTH),
            size: Size {
                width: Dimension::Px(WIDTH),
                height: Dimension::Auto,
            },
            overflow_x: zelazo::ir::Overflow::Clip,
            overflow_y: zelazo::ir::Overflow::Clip,
            ..LayoutStyle::default()
        })
        .style(
            style(Some(tokens::DIALOG_BODY), Some(tokens::DIALOG_BORDER), Some(radius::LG))
                .border_width(crate::confirm::DIALOG_BORDER_WIDTH),
        )
        .on_key(|key, _| matches!(key, Key::Escape | Key::Enter).then_some(Msg::ClosePopup))
        .child(title_bar)
        .with_children(has_rows.then_some(body))
        .child(footer);
    Element::container("subsettings-scrim")
        .layer(zelazo::ir::Layer::Modal)
        .layout(LayoutStyle {
            position: Position::Absolute,
            inset: Edges {
                top: Some(0.0),
                right: Some(0.0),
                bottom: Some(0.0),
                left: Some(0.0),
            },
            align_items: Align::Center,
            justify: Justify::Center,
            ..LayoutStyle::default()
        })
        .style(style(Some(tokens::BACKDROP), None, None))
        .child(dialog)
}
