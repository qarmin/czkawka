//! The rows of the settings screen as Cedinia draws them: category labels, switches, segmented choices, text fields and
//! the group headers of the tools tab.

use zelazo::{
    app::{Element, ViewCx},
    ir::{
        Align, CheckState, Cursor, Dimension, Edges, FlexDirection, Justify, LayoutStyle, Role, Size, State, Style,
        Token,
        tokens::{color, radius},
    },
    widgets::{ElementExt, FieldLook, text_input},
};

use super::{
    fonts,
    icons::{Icon, icon},
    tokens,
    widgets::{filled, fixed, line},
};

const CATEGORY_HEIGHT: f32 = 28.0;
const TOGGLE_HEIGHT: f32 = 56.0;
const TOGGLE_HEIGHT_WITH_TEXT: f32 = 72.0;
const SWITCH_WIDTH: f32 = 50.0;
const SWITCH_HEIGHT: f32 = 28.0;
const KNOB: f32 = 24.0;
const KNOB_MARGIN: f32 = 2.0;
/// Percent: a disabled row is drawn this solid.
const DISABLED_OPACITY: u8 = 40;
const SEGMENT_HEIGHT: f32 = 30.0;
const GROUP_HEIGHT: f32 = 40.0;
const GROUP_ICON: f32 = 18.0;
const TAB_BAR_HEIGHT: f32 = 44.0;
const TAB_LINE: f32 = 3.0;
const FIELD_HEIGHT: f32 = 36.0;

/// One thin line across the width.
pub fn divider<Msg>(key: &str) -> Element<Msg> {
    Element::container(key.to_owned())
        .layout(LayoutStyle {
            size: Size {
                width: Dimension::Auto,
                height: Dimension::Px(1.0),
            },
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .style(filled(tokens::DIVIDER))
}

/// The small caption over a group of settings.
/// The text is lifted by about 2px against its line box.
const TEXT_LIFT: f32 = 4.0;

pub fn category_label<Msg>(key: &str, text: &str) -> Element<Msg> {
    Element::container(key.to_owned())
        .layout(LayoutStyle {
            direction: FlexDirection::Row,
            align_items: Align::Center,
            padding: Edges {
                bottom: TEXT_LIFT,
                ..Edges::symmetric(0.0, 16.0)
            },
            size: Size {
                width: Dimension::Auto,
                height: Dimension::Px(CATEGORY_HEIGHT),
            },
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .child(line(
            format!("{key}-text"),
            text,
            fonts::MICRO_BOLD,
            tokens::TEXT_DISABLED,
        ))
}

/// A row with a title, a muted line under it and a switch; a press anywhere on it flips the switch.
pub fn switch_row<Msg: Clone + Send + Sync + 'static>(
    key: &str,
    title: &str,
    detail: &str,
    on: bool,
    enabled: bool,
    msg: Msg,
) -> Element<Msg> {
    let knob = Element::container(format!("{key}-knob"))
        .layout(LayoutStyle {
            size: fixed(KNOB, KNOB),
            ..LayoutStyle::default()
        })
        .style(Style {
            fill: Some(Token::new(tokens::KNOB)),
            radius: Some(Token::new(radius::FULL)),
            ..Style::default()
        });
    let track = Element::container(format!("{key}-track"))
        .layout(LayoutStyle {
            size: fixed(SWITCH_WIDTH, SWITCH_HEIGHT),
            shrink: 0.0,
            direction: FlexDirection::Row,
            align_items: Align::Center,
            justify: if on { Justify::End } else { Justify::Start },
            padding: Edges::symmetric(0.0, KNOB_MARGIN),
            ..LayoutStyle::default()
        })
        .style(Style {
            fill: Some(Token::new(if on { color::ACCENT } else { color::SURFACE_VARIANT })),
            radius: Some(Token::new(radius::FULL)),
            effects: zelazo::ir::Effects {
                motion: Some(Token::new(tokens::MOTION_150)),
                ..zelazo::ir::Effects::default()
            }
            .into(),
            ..Style::default()
        })
        .child(knob);
    let mut texts = Element::container(format!("{key}-text"))
        .layout(LayoutStyle {
            direction: FlexDirection::Column,
            justify: Justify::Center,
            gap: 2.0,
            grow: 1.0,
            padding: Edges {
                bottom: TEXT_LIFT,
                ..Edges::all(0.0)
            },
            min_size: Size {
                width: Dimension::Px(0.0),
                height: Dimension::Auto,
            },
            ..LayoutStyle::default()
        })
        .child(line(format!("{key}-title"), title, fonts::LABEL_LG, color::ON_SURFACE));
    if !detail.is_empty() {
        texts = texts.child(Element::text(format!("{key}-detail"), detail.to_owned()).style(Style {
            typography: Some(Token::new(fonts::BODY)),
            foreground: Some(Token::new(color::ON_SURFACE_MUTED)),
            ..Style::default()
        }));
    }
    let height = if detail.is_empty() {
        TOGGLE_HEIGHT
    } else {
        TOGGLE_HEIGHT_WITH_TEXT
    };
    let row = Element::new(key, Role::Switch)
        .named(title.to_owned())
        .state(State {
            checked: Some(if on { CheckState::On } else { CheckState::Off }),
            disabled: !enabled,
            ..State::default()
        })
        .layout(LayoutStyle {
            direction: FlexDirection::Row,
            align_items: Align::Center,
            gap: 12.0,
            padding: Edges::symmetric(0.0, 16.0),
            size: Size {
                width: Dimension::Auto,
                height: Dimension::Px(height),
            },
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .child(texts)
        .child(track);
    if enabled {
        row.cursor(Cursor::Pointer).on_press(msg)
    } else {
        let mut faded = Style::default();
        faded.effects.opacity = Some(DISABLED_OPACITY);
        row.style(faded)
    }
}

/// A title over a row of choices that share the width; the chosen one is gold.
pub fn choice_row<Msg: Clone + Send + Sync + 'static>(
    key: &str,
    title: &str,
    detail: &str,
    options: &[impl AsRef<str>],
    chosen: usize,
    pick: impl Fn(usize) -> Msg,
) -> Element<Msg> {
    let buttons = options.iter().enumerate().map(|(index, text)| {
        let selected = index == chosen;
        let (fill, border, tint, size) = if selected {
            (
                tokens::ACCENT_MUTED,
                tokens::ACCENT_LIGHT,
                tokens::ACCENT_LIGHT,
                fonts::CAPTION_BOLD,
            )
        } else {
            (
                color::SURFACE_VARIANT,
                tokens::DIVIDER,
                color::ON_SURFACE_MUTED,
                fonts::CAPTION,
            )
        };
        let option_key = format!("{key}-{index}");
        Element::new(option_key.as_str(), Role::Button)
            .named(text.as_ref().to_owned())
            .layout(LayoutStyle {
                direction: FlexDirection::Row,
                align_items: Align::Center,
                justify: Justify::Center,
                grow: 1.0,
                size: Size {
                    width: Dimension::Auto,
                    height: Dimension::Px(SEGMENT_HEIGHT),
                },
                min_size: Size {
                    width: Dimension::Px(0.0),
                    height: Dimension::Auto,
                },
                ..LayoutStyle::default()
            })
            .style(Style {
                fill: Some(Token::new(fill)),
                border: Some(Token::new(border)),
                radius: Some(Token::new(radius::SM)),
                effects: zelazo::ir::Effects {
                    motion: Some(Token::new(tokens::MOTION_100)),
                    ..zelazo::ir::Effects::default()
                }
                .into(),
                ..Style::default()
            })
            .cursor(Cursor::Pointer)
            .on_press(pick(index))
            .child(line(format!("{option_key}-text"), text.as_ref(), size, tint))
    });
    let mut head = Element::container(format!("{key}-head")).layout(LayoutStyle {
        direction: FlexDirection::Column,
        ..LayoutStyle::default()
    });
    head = head.child(line(format!("{key}-title"), title, fonts::SUBTITLE, color::ON_SURFACE));
    if !detail.is_empty() {
        head = head.child(Element::text(format!("{key}-detail"), detail.to_owned()).style(Style {
            typography: Some(Token::new(fonts::CAPTION)),
            foreground: Some(Token::new(color::ON_SURFACE_MUTED)),
            ..Style::default()
        }));
    }
    Element::container(format!("{key}-segments"))
        .layout(LayoutStyle {
            direction: FlexDirection::Column,
            gap: 6.0,
            padding: Edges {
                top: 6.0,
                right: 16.0,
                bottom: 10.0,
                left: 16.0,
            },
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .child(head)
        .child(
            Element::container(key.to_owned())
                .layout(LayoutStyle {
                    direction: FlexDirection::Row,
                    gap: 4.0,
                    ..LayoutStyle::default()
                })
                .with_children(buttons),
        )
}

/// The band over the settings of one tool: its icon and name on the muted gold.
pub fn group_header<Msg>(key: &str, glyph: Icon, text: &str) -> Element<Msg> {
    Element::container(key.to_owned())
        .layout(LayoutStyle {
            direction: FlexDirection::Row,
            align_items: Align::Center,
            gap: 8.0,
            padding: Edges::symmetric(0.0, 16.0),
            size: Size {
                width: Dimension::Auto,
                height: Dimension::Px(GROUP_HEIGHT),
            },
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .style(filled(tokens::ACCENT_MUTED))
        .child(icon(format!("{key}-icon"), glyph, GROUP_ICON, tokens::ACCENT_LIGHT))
        .child(line(
            format!("{key}-text"),
            text,
            fonts::BODY_BOLD,
            tokens::ACCENT_LIGHT,
        ))
}

/// A caption over a text field on the surface color.
pub fn text_row<Msg: Clone + Send + Sync + 'static>(
    cx: &ViewCx,
    key: &str,
    title: &str,
    placeholder: &str,
    value: &str,
    input: impl Fn(String) -> Msg + Send + Sync + 'static,
    submit: impl Fn(&str) -> Msg + Send + Sync + 'static,
    hold: impl FnOnce(Element<Msg>, &FieldLook) -> Element<Msg>,
) -> Element<Msg> {
    let look = FieldLook {
        style: Style {
            fill: Some(Token::new(color::SURFACE_VARIANT)),
            border: Some(Token::new(tokens::DIVIDER)),
            radius: Some(Token::new(radius::SM)),
            ..Style::default()
        },
        typography: Token::new(fonts::BODY_LG),
        text: Token::new(color::ON_SURFACE),
        placeholder: Token::new(tokens::TEXT_DISABLED),
        padding: Edges::symmetric(8.0, 10.0),
        height: FIELD_HEIGHT,
        ..FieldLook::of(cx)
    };
    let field = text_input(cx, key, title, value.to_owned())
        .placeholder(placeholder.to_owned())
        .look(look.clone())
        .build()
        .on_input(input)
        .on_submit(submit);
    let field = hold(field, &look);
    Element::container(format!("{key}-field"))
        .layout(LayoutStyle {
            direction: FlexDirection::Column,
            gap: 4.0,
            padding: Edges::symmetric(8.0, 16.0),
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .style(filled(color::SURFACE))
        .child(line(
            format!("{key}-title"),
            title,
            fonts::CAPTION_SEMIBOLD,
            color::ON_SURFACE_MUTED,
        ))
        .child(field)
}

/// The bar of tabs under the top bar: the open tab in gold with a line under it.
pub fn tab_bar<Msg: Clone + Send + Sync + 'static>(
    key: &str,
    labels: &[String],
    open: usize,
    pick: impl Fn(usize) -> Msg,
) -> Element<Msg> {
    let tabs = labels.iter().enumerate().map(|(index, label)| {
        let active = index == open;
        let tab_key = format!("{key}-tab-{index}");
        let (size, tint) = if active {
            (fonts::BODY_LG_BOLD, tokens::ACCENT_LIGHT)
        } else {
            (fonts::BODY_LG, color::ON_SURFACE_MUTED)
        };
        let underline = Element::container(format!("{tab_key}-line"))
            .layout(LayoutStyle {
                size: Size {
                    width: Dimension::Percent(100.0),
                    height: Dimension::Px(TAB_LINE),
                },
                shrink: 0.0,
                ..LayoutStyle::default()
            })
            .style(if active {
                filled(color::ACCENT)
            } else {
                Style::default()
            });
        Element::new(tab_key.as_str(), Role::Tab)
            .named(label.clone())
            .state(State {
                selected: active,
                ..State::default()
            })
            .layout(LayoutStyle {
                direction: FlexDirection::Column,
                grow: 1.0,
                basis: Dimension::Px(0.0),
                ..LayoutStyle::default()
            })
            .cursor(Cursor::Pointer)
            .on_press(pick(index))
            .child(
                Element::container(format!("{tab_key}-label"))
                    .layout(LayoutStyle {
                        grow: 1.0,
                        align_items: Align::Center,
                        justify: Justify::Center,
                        ..LayoutStyle::default()
                    })
                    .child(line(format!("{tab_key}-text"), label, size, tint)),
            )
            .child(underline)
    });
    Element::container(key.to_owned())
        .layout(LayoutStyle {
            direction: FlexDirection::Row,
            size: Size {
                width: Dimension::Auto,
                height: Dimension::Px(TAB_BAR_HEIGHT),
            },
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .style(Style {
            fill: Some(Token::new(color::SURFACE)),
            border: Some(Token::new(tokens::DIVIDER)),
            ..Style::default()
        })
        .with_children(tabs)
}
