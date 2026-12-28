//! Small pieces in Slint's fluent-dark look: buttons with an icon, the checkbox, icons and layout shortcuts.

use zelazo::{
    app::Element,
    ir::{
        Align, Cursor, Dimension, Edges, FocusRing, Justify, LayoutStyle, Position, Role, Size, State, Style,
        TextOverflow, Token,
        tokens::{color, radius, typography},
    },
    widgets::FieldLook,
};

use crate::{
    icons::{Icon, Tint, source},
    tokens,
};

pub const BUTTON_HEIGHT: f32 = 30.0;
const STD_BUTTON_HEIGHT: f32 = 32.0;
pub const ICON: f32 = 20.0;
/// Between a button's icon and its label: Slint's icon is drawn in a smaller box than the port's.
const BUTTON_ICON_GAP: f32 = 4.0;
const FRAMED_ICON: f32 = 16.0;

pub fn fixed(width: f32, height: f32) -> Size<Dimension> {
    Size {
        width: Dimension::Px(width),
        height: Dimension::Px(height),
    }
}

/// Placed at `left`, `top` inside its parent, `width` by `height`.
pub fn absolute(left: f32, top: f32, width: f32, height: f32) -> LayoutStyle {
    LayoutStyle {
        position: Position::Absolute,
        inset: Edges {
            top: Some(top),
            left: Some(left),
            right: None,
            bottom: None,
        },
        size: fixed(width, height),
        ..LayoutStyle::default()
    }
}

/// The stock text field look; a disabled field shows its placeholder in the disabled text colour, as Slint does.
pub fn field_look(enabled: bool) -> FieldLook {
    FieldLook {
        placeholder: Token::new(if enabled {
            tokens::PLACEHOLDER
        } else {
            tokens::TEXT_DISABLED
        }),
        disabled_text: Token::new(tokens::TEXT_DISABLED),
        ..FieldLook::default()
    }
}

pub fn style(fill: Option<&'static str>, border: Option<&'static str>, radius: Option<&'static str>) -> Style {
    Style {
        fill: fill.map(Token::new),
        border: border.map(Token::new),
        radius: radius.map(Token::new),
        ..Style::default()
    }
}

pub fn text<Msg>(
    key: impl Into<String>,
    content: impl Into<String>,
    typography: &'static str,
    color: &'static str,
) -> Element<Msg> {
    Element::text(key.into(), crate::i18n::tr(&content.into()).into_owned()).style(Style {
        typography: Some(Token::new(typography)),
        foreground: Some(Token::new(color)),
        ..Style::default()
    })
}

/// A text that takes the dimmer `-pressed` colour while the control it belongs to is held down, as Slint's
/// `text-secondary`.
pub fn dimmed_when_pressed<Msg>(
    key: impl Into<String>,
    content: impl Into<String>,
    typography: &'static str,
    color: &'static str,
) -> Element<Msg> {
    text_line(key, content, typography, color).style(
        Style {
            typography: Some(Token::new(typography)),
            foreground: Some(Token::new(color)),
            ..Style::default().part()
        }
        .text_overflow(TextOverflow::Ellipsis),
    )
}

/// A text that is shown as it is, never translated: a file name, a path, a value of a result.
pub fn verbatim<Msg>(
    key: impl Into<String>,
    content: impl Into<String>,
    typography: &'static str,
    color: &'static str,
) -> Element<Msg> {
    Element::text(key.into(), content.into()).style(Style {
        typography: Some(Token::new(typography)),
        foreground: Some(Token::new(color)),
        ..Style::default()
    })
}

/// [`verbatim`] on one line, with an ellipsis where its box is too narrow.
pub fn verbatim_line<Msg>(
    key: impl Into<String>,
    content: impl Into<String>,
    typography: &'static str,
    color: &'static str,
) -> Element<Msg> {
    Element::text(key.into(), content.into()).style(
        Style {
            typography: Some(Token::new(typography)),
            foreground: Some(Token::new(color)),
            ..Style::default()
        }
        .text_overflow(TextOverflow::Ellipsis),
    )
}

/// A one line text that ends in an ellipsis where its box is too narrow: a path of any length.
pub fn text_line<Msg>(
    key: impl Into<String>,
    content: impl Into<String>,
    typography: &'static str,
    color: &'static str,
) -> Element<Msg> {
    Element::text(key.into(), crate::i18n::tr(&content.into()).into_owned()).style(
        Style {
            typography: Some(Token::new(typography)),
            foreground: Some(Token::new(color)),
            ..Style::default()
        }
        .text_overflow(TextOverflow::Ellipsis),
    )
}

/// One of Krokiet's icons, `size` square; `faded` greys it, as Slint draws a disabled icon.
pub fn icon_image<Msg>(key: impl Into<String>, icon: Icon, size: f32, faded: bool) -> Element<Msg> {
    tinted(key, icon, if faded { Tint::Dim } else { Tint::Plain }, size)
}

/// One of Krokiet's icons, `size` square; a monochrome one in the color of `tint`, the others in their own.
pub fn tinted<Msg>(key: impl Into<String>, icon: Icon, tint: Tint, size: f32) -> Element<Msg> {
    let image = Element::image(key.into(), source(icon, size)).layout(LayoutStyle {
        size: fixed(size, size),
        shrink: 0.0,
        ..LayoutStyle::default()
    });
    if icon.is_monochrome() {
        image.style(Style {
            foreground: Some(Token::new(tint.token())),
            ..Style::default()
        })
    } else {
        image
    }
}

/// Like [`tinted`], but a colored icon is drawn in the tint too: Krokiet's `colorize` on the icons of the tool list.
pub fn tinted_mask<Msg>(key: impl Into<String>, icon: Icon, tint: Tint, size: f32) -> Element<Msg> {
    colored_icon(key, icon, tint.token(), size)
}

/// An icon drawn in one color, `color` being a token or a `#rrggbb` value: Krokiet's `colorize` on any icon.
pub fn colored_icon<Msg>(key: impl Into<String>, icon: Icon, color: impl Into<String>, size: f32) -> Element<Msg> {
    Element::image(key.into(), crate::icons::masked(icon, size))
        .layout(LayoutStyle {
            size: fixed(size, size),
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .style(Style {
            foreground: Some(Token::new(color.into())),
            ..Style::default()
        })
}

/// The cross at the right of a popup title.
pub fn close_button<Msg: Clone + 'static>(key: &str, on_press: Msg) -> Element<Msg> {
    Element::new(key, Role::Button)
        .named("Close")
        .layout(LayoutStyle {
            size: fixed(CLOSE_BUTTON, CLOSE_BUTTON),
            align_items: Align::Center,
            justify: Justify::Center,
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .style(style(Some(tokens::CLOSE), None, Some(radius::SM)))
        .cursor(Cursor::Pointer)
        .on_press(on_press)
        .child(
            Element::image(format!("{key}-icon"), crate::icons::source(Icon::Close, CLOSE_ICON))
                .layout(LayoutStyle {
                    size: fixed(CLOSE_ICON, CLOSE_ICON),
                    shrink: 0.0,
                    ..LayoutStyle::default()
                })
                .style(Style {
                    foreground: Some(Token::new(color::ON_SURFACE)),
                    ..Style::default().part()
                }),
        )
}

/// The OK of a popup that deletes: red, white text.
pub fn destructive_button<Msg: Clone + 'static>(key: &str, label: &str, on_press: Msg) -> Element<Msg> {
    Element::new(key, Role::Button)
        .named(label.to_owned())
        .layout(LayoutStyle {
            size: Size {
                width: Dimension::Auto,
                height: Dimension::Px(DESTRUCTIVE_HEIGHT),
            },
            min_size: Size {
                width: Dimension::Px(DESTRUCTIVE_MIN_WIDTH),
                height: Dimension::Auto,
            },
            padding: Edges::symmetric(0.0, 12.0),
            align_items: Align::Center,
            justify: Justify::Center,
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .style(style(Some(tokens::DESTRUCTIVE), None, Some(radius::SM)))
        .cursor(Cursor::Pointer)
        .on_press(on_press)
        .child(text(
            format!("{key}-label"),
            label,
            typography::BODY,
            tokens::ON_DESTRUCTIVE,
        ))
}

/// Krokiet's `IconButton`: a frame without fill and a 16 px icon, as the gear and the subsettings button of the left panel.
pub fn framed_icon_button<Msg: Clone + 'static>(key: &str, icon: Icon, size: f32, on_press: Msg) -> Element<Msg> {
    Element::new(key, Role::Button)
        .named(icon.as_str().to_owned())
        .layout(LayoutStyle {
            size: fixed(size, size),
            align_items: Align::Center,
            justify: Justify::Center,
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .style(style(
            Some(tokens::FRAMED_ICON),
            Some(tokens::HELP_BORDER),
            Some(tokens::HELP_RADIUS),
        ))
        .cursor(Cursor::Pointer)
        .on_press(on_press)
        .child(
            tinted(format!("{key}-icon"), icon, Tint::Muted, FRAMED_ICON).style(Style {
                foreground: Some(Token::new(tokens::FRAMED_ICON_GLYPH)),
                ..Style::default().part()
            }),
        )
}

/// A fluent button: an icon, then a label when there is one; disabled ones are dimmer and take no presses.
pub fn button<Msg: Clone + 'static>(
    key: &str,
    icon: Option<Icon>,
    label: &str,
    enabled: bool,
    on_press: Msg,
) -> Element<Msg> {
    button_in(key, icon, label, (enabled, false), on_press)
}

/// A button inside a dialog: Slint's fluent fill is translucent, so it comes out lighter over a dialog than over the
/// window.
pub fn dialog_button<Msg: Clone + 'static>(
    key: &str,
    icon: Option<Icon>,
    label: &str,
    enabled: bool,
    on_press: Msg,
) -> Element<Msg> {
    let fill = if enabled {
        tokens::DIALOG_BUTTON
    } else {
        tokens::DIALOG_BUTTON_DISABLED
    };
    button(key, icon, label, enabled, on_press).style(style(
        Some(fill),
        Some(if enabled {
            tokens::BUTTON_BORDER
        } else {
            tokens::BUTTON_BORDER_DISABLED
        }),
        Some(radius::SM),
    ))
}

/// Slint's std-widgets `Button` (the Other Apps popup): at least 32 px tall, stretching to the height of its row, with
/// a lighter border than Krokiet's own buttons.
pub fn std_button<Msg: Clone + 'static>(key: &str, label: &str, on_press: Msg) -> Element<Msg> {
    std_button_of_height(key, label, on_press, STD_BUTTON_HEIGHT)
}

/// The same button, `height` high: Krokiet's small "Reset" beside a field is shorter than its other buttons.
pub fn std_button_of_height<Msg: Clone + 'static>(key: &str, label: &str, on_press: Msg, height: f32) -> Element<Msg> {
    let button = button(key, None, label, true, on_press);
    let layout = LayoutStyle {
        gap: 8.0,
        padding: Edges::symmetric(0.0, 12.0),
        min_size: Size {
            width: Dimension::Px(STD_BUTTON_HEIGHT + 2.0),
            height: Dimension::Px(height),
        },
        size: Size {
            width: Dimension::Auto,
            height: Dimension::Auto,
        },
        align_items: Align::Center,
        align_self: Some(Align::Stretch),
        justify: Justify::Center,
        shrink: 0.0,
        ..LayoutStyle::default()
    };
    button.layout(layout).style(style(
        Some(tokens::STD_BUTTON),
        Some(tokens::STD_BUTTON_BORDER),
        Some(radius::SM),
    ))
}

/// A fluent button that stays pressed while `checked`: then on the accent, as Slint's `checked: true`.
pub fn checked_button<Msg: Clone + 'static>(
    key: &str,
    icon: Option<Icon>,
    label: &str,
    checked: bool,
    on_press: Msg,
) -> Element<Msg> {
    button_in(key, icon, label, (true, checked), on_press)
}

/// The button with both flags: `(enabled, checked)`.
pub fn button_in<Msg: Clone + 'static>(
    key: &str,
    icon: Option<Icon>,
    label: &str,
    (enabled, checked): (bool, bool),
    on_press: Msg,
) -> Element<Msg> {
    let mut children = Vec::new();
    if let Some(icon) = icon {
        let tint = match (enabled, checked) {
            (false, false) => Tint::Disabled,
            (false, true) => Tint::OnAccentDisabled,
            (true, true) => Tint::OnAccent,
            (true, false) => Tint::Plain,
        };
        let image = tinted(format!("{key}-icon"), icon, tint, ICON);
        children.push(if enabled && icon.is_monochrome() {
            image.style(Style {
                foreground: Some(Token::new(tint.token())),
                ..Style::default().part()
            })
        } else {
            image
        });
    }
    if !label.is_empty() {
        let color = match (enabled, checked) {
            (false, false) => tokens::TEXT_DISABLED,
            (false, true) => tokens::PRIMARY_DISABLED_TEXT,
            (true, true) => color::ON_ACCENT,
            (true, false) => color::ON_SURFACE,
        };
        let key = format!("{key}-label");
        children.push(if enabled {
            dimmed_when_pressed(key, label, typography::BODY, color)
        } else {
            text(key, label, typography::BODY, color)
        });
    }
    let fill = match (enabled, checked) {
        (false, true) => tokens::CHECKED_DISABLED,
        (false, false) => tokens::BUTTON_DISABLED,
        (true, true) => tokens::CHECKED_BUTTON,
        (true, false) => tokens::BUTTON,
    };
    let element = Element::new(key, Role::Button)
        .named(if label.is_empty() {
            icon.map_or_else(|| key.to_owned(), |icon| icon.as_str().to_owned())
        } else {
            label.to_owned()
        })
        .state(State {
            disabled: !enabled,
            selected: checked,
            ..State::default()
        })
        .layout(LayoutStyle {
            gap: BUTTON_ICON_GAP,
            padding: Edges::symmetric(0.0, 12.0),
            min_size: Size {
                width: Dimension::Px(BUTTON_HEIGHT + 2.0),
                height: Dimension::Px(BUTTON_HEIGHT),
            },
            size: Size {
                width: Dimension::Auto,
                height: Dimension::Px(BUTTON_HEIGHT),
            },
            align_items: Align::Center,
            justify: Justify::Center,
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .style(style(
            Some(fill),
            Some(match (enabled, checked) {
                (true, true) => tokens::CHECKED_BORDER,
                (true, false) => tokens::BUTTON_BORDER,
                (false, true) => tokens::CHECKED_DISABLED,
                (false, false) => tokens::BUTTON_BORDER_DISABLED,
            }),
            Some(radius::SM),
        ))
        .with_children(children);
    if enabled {
        element.cursor(Cursor::Pointer).on_press(on_press)
    } else {
        element
    }
}

/// The primary button of fluent: the accent with dark text.
pub fn accent_button<Msg: Clone + 'static>(key: &str, label: &str, on_press: Msg) -> Element<Msg> {
    Element::new(key, Role::Button)
        .named(label.to_owned())
        .layout(LayoutStyle {
            padding: Edges::symmetric(0.0, 12.0),
            size: Size {
                width: Dimension::Auto,
                height: Dimension::Px(BUTTON_HEIGHT + 2.0),
            },
            align_items: Align::Center,
            justify: Justify::Center,
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .style(style(
            Some(tokens::PRIMARY_BUTTON),
            Some(tokens::PRIMARY_BORDER),
            Some(radius::SM),
        ))
        .cursor(Cursor::Pointer)
        .on_press(on_press)
        .child(dimmed_when_pressed(
            format!("{key}-label"),
            label,
            typography::BODY,
            color::ON_ACCENT,
        ))
}

/// The accent button of a dialog while it cannot be pressed: Slint greys the fill out instead of dimming it.
pub fn accent_button_disabled<Msg>(key: &str, label: &str) -> Element<Msg> {
    Element::new(key, Role::Button)
        .named(label.to_owned())
        .state(State {
            disabled: true,
            ..State::default()
        })
        .layout(LayoutStyle {
            padding: Edges::symmetric(0.0, 12.0),
            size: Size {
                width: Dimension::Auto,
                height: Dimension::Px(BUTTON_HEIGHT + 2.0),
            },
            align_items: Align::Center,
            justify: Justify::Center,
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .style(style(Some(tokens::PRIMARY_DISABLED), None, Some(radius::SM)))
        .child(text(
            format!("{key}-label"),
            label,
            typography::BODY,
            tokens::PRIMARY_DISABLED_TEXT,
        ))
}

/// A square button with only an icon, `size` on each side.
pub fn icon_button<Msg: Clone + 'static>(key: &str, icon: Icon, size: f32, on_press: Msg) -> Element<Msg> {
    button(key, Some(icon), "", true, on_press).layout(LayoutStyle {
        size: fixed(size, size),
        align_items: Align::Center,
        justify: Justify::Center,
        shrink: 0.0,
        ..LayoutStyle::default()
    })
}

const CLOSE_BUTTON: f32 = 22.0;
const CLOSE_ICON: f32 = 10.0;
const DESTRUCTIVE_MIN_WIDTH: f32 = 70.0;
const DESTRUCTIVE_HEIGHT: f32 = 32.0;
const SCOPE_BUTTON: f32 = 26.0;
const SCOPE_ICON: f32 = 16.0;

/// Krokiet's `IconButton`: 26 px, a 1 px frame at 20% of the text colour, the icon at 70%; highlighted it is in the
/// orange of an overridden scan scope.
pub fn scope_icon_button<Msg: Clone + 'static>(
    key: &str,
    icon: Icon,
    highlighted: bool,
    on_press: Msg,
) -> Element<Msg> {
    let (fill, border, glyph) = if highlighted {
        (Some("color.scope_own/28"), tokens::SCOPE_OWN, tokens::SCOPE_OWN)
    } else {
        (None, "color.on_surface/20", tokens::ICON_MUTED)
    };
    Element::new(key, Role::Button)
        .named(icon.as_str().to_owned())
        .layout(LayoutStyle {
            size: fixed(SCOPE_BUTTON, SCOPE_BUTTON),
            align_items: Align::Center,
            justify: Justify::Center,
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .style(style(fill, Some(border), Some(radius::SM)))
        .cursor(Cursor::Pointer)
        .on_press(on_press)
        .child(
            Element::image(format!("{key}-icon"), crate::icons::source(icon, SCOPE_ICON))
                .layout(LayoutStyle {
                    size: fixed(SCOPE_ICON, SCOPE_ICON),
                    shrink: 0.0,
                    ..LayoutStyle::default()
                })
                .style(Style {
                    foreground: Some(Token::new(glyph)),
                    ..Style::default().part()
                }),
        )
}

/// Krokiet's help icon: no button, a faint rounded frame that brightens under the pointer, the icon at 60%.
pub fn help_icon<Msg: Clone + 'static>(key: &str, size: f32, on_press: Msg) -> Element<Msg> {
    let icon = (size * 0.6).round();
    Element::new(key, Role::Button)
        .named("Help")
        .layout(LayoutStyle {
            size: fixed(size, size),
            align_items: Align::Center,
            justify: Justify::Center,
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .style(style(
            Some(tokens::TAB_ITEM),
            Some(tokens::HELP_BORDER),
            Some(tokens::HELP_RADIUS),
        ))
        .cursor(Cursor::Pointer)
        .on_press(on_press)
        .child(
            Element::image(format!("{key}-icon"), source(Icon::Help, icon))
                .layout(LayoutStyle {
                    size: fixed(icon, icon),
                    shrink: 0.0,
                    ..LayoutStyle::default()
                })
                .style(Style {
                    foreground: Some(Token::new(tokens::HELP_ICON)),
                    ..Style::default().part()
                }),
        )
}

/// Fluent's checkbox: a rounded square, filled with the accent and a dark tick when checked.
pub fn checkbox<Msg: Clone + 'static>(key: &str, name: &str, checked: bool, on_toggle: Msg) -> Element<Msg> {
    checkbox_in(key, name, (true, checked), on_toggle)
}

/// The checkbox with both flags: `(enabled, checked)`; disabled it is grey and does nothing.
pub fn checkbox_in<Msg: Clone + 'static>(
    key: &str,
    name: &str,
    (enabled, checked): (bool, bool),
    on_toggle: Msg,
) -> Element<Msg> {
    const SIDE: f32 = 18.0;
    const TICK_WIDTH: f32 = 12.0;
    const TICK_HEIGHT: f32 = 9.0;
    const TICK_LEFT: f32 = 3.0;
    const TICK_TOP: f32 = 5.0;
    let mut boxed = Element::new(key, Role::Checkbox)
        .named(name.to_owned())
        .state(State {
            checked: Some(if checked {
                zelazo::ir::CheckState::On
            } else {
                zelazo::ir::CheckState::Off
            }),
            disabled: !enabled,
            ..State::default()
        })
        .layout(LayoutStyle {
            size: fixed(SIDE, SIDE),
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .style(match (enabled, checked) {
            (true, true) => style(Some(tokens::CHECKED_BUTTON), None, Some(tokens::CHECKBOX_RADIUS)),
            (false, true) => style(Some(tokens::CHECKED_DISABLED), None, Some(tokens::CHECKBOX_RADIUS)),
            (true, false) => style(
                Some(tokens::CHECKBOX_FILL),
                Some(tokens::CHECKBOX_EDGE),
                Some(tokens::CHECKBOX_RADIUS),
            ),
            (false, false) => style(
                None,
                Some(tokens::CHECKBOX_EDGE_DISABLED),
                Some(tokens::CHECKBOX_RADIUS),
            ),
        });
    if enabled {
        boxed = boxed.cursor(Cursor::Pointer).on_press(on_toggle);
    }
    if checked {
        boxed = boxed.child(
            Element::image(
                format!("{key}-tick"),
                crate::icons::source_in(Icon::Checkmark, TICK_WIDTH, TICK_HEIGHT),
            )
            .layout(absolute(TICK_LEFT, TICK_TOP, TICK_WIDTH, TICK_HEIGHT))
            .style(Style {
                foreground: Some(Token::new(if enabled {
                    color::ON_ACCENT
                } else {
                    tokens::TICK_DISABLED
                })),
                ..Style::default().part()
            }),
        );
    }
    boxed
}

const FOCUS_LINE_HEIGHT: f32 = 2.0;
const FOCUS_LINE_INSET: f32 = 4.0;
fn clear_key(key: &str) -> String {
    format!("{key}-clear")
}

const CLEAR_ICON_BOX: f32 = 16.0;
const CLEAR_ICON_RIGHT: f32 = 12.0;

/// Slint's focused text field: no ring, a line in the accent colour along the bottom edge. `forced` paints it
/// without the focus (a gallery cell).
pub fn focus_line<Msg: 'static>(
    cx: &zelazo::app::ViewCx,
    key: &str,
    forced: bool,
    field: Element<Msg>,
) -> Element<Msg> {
    let focused = forced
        || cx
            .focused()
            .is_some_and(|focused| focused.key == key || focused.key == clear_key(key));
    let field = field.map_node(|mut node| {
        node.style = node.style.clone().focus_ring(FocusRing::Hidden);
        if focused {
            node.style.fill = Some(Token::new(tokens::FIELD_FOCUSED));
        }
        node
    });
    if !focused {
        return field;
    }
    field.child(
        Element::container(format!("{key}-focus-line"))
            .layout(LayoutStyle {
                position: Position::Absolute,
                inset: Edges {
                    top: None,
                    left: Some(FOCUS_LINE_INSET),
                    right: Some(FOCUS_LINE_INSET),
                    bottom: Some(0.0),
                },
                size: Size {
                    width: Dimension::Auto,
                    height: Dimension::Px(FOCUS_LINE_HEIGHT),
                },
                ..LayoutStyle::default()
            })
            .style(style(
                Some(tokens::CHECKED_BUTTON),
                None,
                Some(tokens::FOCUS_LINE_RADIUS),
            )),
    )
}

/// Slint's clear button of a focused, filled line edit: a dismiss icon at the right edge that empties the field.
/// `forced` shows it without the focus (a gallery cell).
pub fn with_clear_button<Msg: Clone + 'static>(
    cx: &zelazo::app::ViewCx,
    key: &str,
    (forced, filled): (bool, bool),
    on_clear: Msg,
    field: Element<Msg>,
) -> Element<Msg> {
    let focused = forced
        || cx
            .focused()
            .is_some_and(|focused| focused.key == key || focused.key == clear_key(key));
    if !(focused && filled) {
        return field;
    }
    field.child(
        Element::new(clear_key(key), Role::Button)
            .named("Clear".to_owned())
            .layout(LayoutStyle {
                position: Position::Absolute,
                inset: Edges {
                    top: Some(0.0),
                    left: None,
                    right: Some(CLEAR_ICON_RIGHT),
                    bottom: Some(0.0),
                },
                size: Size {
                    width: Dimension::Px(CLEAR_ICON_BOX),
                    height: Dimension::Auto,
                },
                align_items: Align::Center,
                justify: Justify::Center,
                ..LayoutStyle::default()
            })
            .cursor(Cursor::Pointer)
            .on_press(on_clear)
            .child(tinted(
                format!("{key}-clear-icon"),
                Icon::Dismiss,
                Tint::Plain,
                CLEAR_ICON_BOX,
            )),
    )
}
