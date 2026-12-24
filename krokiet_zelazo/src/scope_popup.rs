//! The Scan scope window of a tool and the small questions around the scan scope sets (their name, their deletion), as
//! Krokiet's `popup_scan_scope.slint`, `popup_folder_set_name.slint` and `PopupActionConfirm`.

use krokiet_zelazo_widgets::{
    controls::{
        accent_button, accent_button_disabled, destructive_button, dialog_button, field_look, fixed, focus_line, style,
        text,
    },
    i18n::fl,
    icons::{Icon, source},
    tokens,
};
use zelazo::{
    app::{Element, ViewCx},
    ir::{
        Align, CheckState, Cursor, Dimension, Edges, Effects, FlexDirection, Justify, LayoutStyle, Overflow, Role,
        Size, State, Style, Token,
        tokens::{color, radius, typography},
    },
    widgets::{ElementExt, FieldLook, text_area, text_input},
};

use crate::{
    Krokiet, Msg, Popup,
    data::Tool,
    options::{Combo, TextField},
    scope::{FieldState, ScopeField, field_applies, field_state, tool_defaults},
    scope_ui::{NameAction, ScopeMsg},
};

const MAX_WIDTH: f32 = 720.0;
const WINDOW_MARGIN: f32 = 20.0;
const ROW_HEIGHT: f32 = 38.0;
const FOLDERS_ROW_HEIGHT: f32 = 150.0;
const MIN_LABEL_WIDTH: f32 = 120.0;
const BODY_PADDING: f32 = 10.0;
const ROW_GAP: f32 = 4.0;
const BAR_WIDTH: f32 = 3.0;
const FIELD_HEIGHT: f32 = 28.0;
const FOLDERS_PADDING: Edges<f32> = Edges {
    top: 10.0,
    right: 11.0,
    bottom: 10.0,
    left: 11.0,
};
const CHIP_HEIGHT: f32 = 16.0;
const CHIP_PADDING: f32 = 12.0;
const CHECK_SIDE: f32 = 16.0;
const CHECK_ICON: f32 = 12.0;
const NAME_WIDTH: f32 = 420.0;
const NAME_PADDING: f32 = 14.0;
const NOT_APPLICABLE_OPACITY: u8 = 40;
const SET_BUTTON_GAP: f32 = 6.0;

const FIELD_LABELS: [(ScopeField, &str, &str); 6] = [
    (ScopeField::Folders, "scope_field_folders", "Folders"),
    (
        ScopeField::ExcludedItems,
        "scope_field_excluded_items",
        "Excluded items",
    ),
    (
        ScopeField::AllowedExtensions,
        "scope_field_allowed_extensions",
        "Allowed extensions",
    ),
    (
        ScopeField::ExcludedExtensions,
        "scope_field_excluded_extensions",
        "Excluded extensions",
    ),
    (ScopeField::MinimumSize, "scope_field_minimum_size", "Minimum size"),
    (ScopeField::MaximumSize, "scope_field_maximum_size", "Maximum size"),
];

pub fn field_label(field: ScopeField) -> String {
    FIELD_LABELS
        .iter()
        .find(|(known, ..)| *known == field)
        .map_or_else(String::new, |(_, key, english)| fl(key, &[], (*english).to_owned()))
}

struct Accent {
    solid: &'static str,
    tint: &'static str,
    chip_tint: &'static str,
}

const fn accent(state: FieldState) -> Accent {
    match state {
        FieldState::Linked => Accent {
            solid: tokens::SCOPE_PRESET,
            tint: "color.scope_preset/8",
            chip_tint: "color.scope_preset/16",
        },
        FieldState::ToolDefault => Accent {
            solid: tokens::SCOPE_TOOL,
            tint: "color.scope_tool/8",
            chip_tint: "color.scope_tool/16",
        },
        FieldState::Changed => Accent {
            solid: tokens::SCOPE_OWN,
            tint: "color.scope_own/8",
            chip_tint: "color.scope_own",
        },
    }
}

fn chip_text(state: FieldState) -> String {
    match state {
        FieldState::Linked => fl("scope_chip_preset", &[], "PRESET".to_owned()),
        FieldState::ToolDefault => fl("scope_chip_tool", &[], "TOOL".to_owned()),
        FieldState::Changed => fl("scope_chip_own", &[], "OWN".to_owned()),
    }
}

fn text_width(cx: &ViewCx, content: &str, typography: &'static str) -> f32 {
    cx.caret_offsets(content, typography)
        .and_then(|offsets| offsets.last().copied())
        .unwrap_or(0.0)
}

/// The chip is as wide as the longest of the three texts, so switching between them moves nothing.
pub fn chip(cx: &ViewCx, key: &str, state: FieldState) -> Element<Msg> {
    let width = [FieldState::Linked, FieldState::ToolDefault, FieldState::Changed]
        .into_iter()
        .map(|state| text_width(cx, &chip_text(state), tokens::CHIP))
        .fold(0.0_f32, f32::max)
        + CHIP_PADDING;
    let accent = accent(state);
    let label = if state == FieldState::Changed {
        tokens::ON_DESTRUCTIVE
    } else {
        accent.solid
    };
    Element::container(key.to_owned())
        .layout(LayoutStyle {
            size: fixed(width.ceil(), CHIP_HEIGHT),
            align_items: Align::Center,
            justify: Justify::Center,
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .style(style(Some(accent.chip_tint), Some(accent.solid), Some(radius::FULL)))
        .child(text(format!("{key}-text"), chip_text(state), tokens::CHIP, label))
}

fn override_toggle(cx: &ViewCx, key: &str, own: bool, enabled: bool, msg: Msg) -> Element<Msg> {
    let label = fl("scope_override", &[], "Override".to_owned());
    let width = text_width(cx, &label, typography::BODY).ceil() + CHECK_SIDE + 10.0;
    let mut boxed = Element::container(format!("{key}-box"))
        .layout(LayoutStyle {
            size: fixed(CHECK_SIDE, CHECK_SIDE),
            align_items: Align::Center,
            justify: Justify::Center,
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .style(
            style(
                own.then_some(tokens::SCOPE_OWN),
                Some(tokens::SCOPE_BORDER),
                Some(radius::SM),
            )
            .border_width(1.0),
        );
    if own {
        boxed = boxed.child(
            Element::image(format!("{key}-tick"), source(Icon::Checkmark, CHECK_ICON))
                .layout(LayoutStyle {
                    size: fixed(CHECK_ICON, CHECK_ICON),
                    shrink: 0.0,
                    ..LayoutStyle::default()
                })
                .style(Style {
                    foreground: Some(Token::new(tokens::ON_DESTRUCTIVE)),
                    ..Style::default().part()
                }),
        );
    }
    let toggle = Element::new(key.to_owned(), Role::Checkbox)
        .named(label.clone())
        .state(State {
            checked: Some(if own { CheckState::On } else { CheckState::Off }),
            disabled: !enabled,
            ..State::default()
        })
        .layout(LayoutStyle {
            gap: 6.0,
            align_items: Align::Center,
            size: fixed(width, CHECK_SIDE + 8.0),
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .child(boxed)
        .child(text(format!("{key}-label"), label, typography::BODY, color::ON_SURFACE));
    if enabled {
        toggle.cursor(Cursor::Pointer).on_press(msg)
    } else {
        toggle
    }
}

struct Row<'a> {
    key: &'a str,
    label: String,
    label_width: f32,
    state: FieldState,
    applicable: bool,
    height: f32,
    toggle: Msg,
}

fn scope_row(cx: &ViewCx, spec: &Row, content: Element<Msg>) -> Element<Msg> {
    let accent = accent(spec.state);
    let own = spec.state != FieldState::Linked;
    let key = spec.key;
    let bar = Element::container(format!("{key}-bar"))
        .layout(LayoutStyle {
            position: zelazo::ir::Position::Absolute,
            inset: Edges {
                top: Some(0.0),
                bottom: Some(0.0),
                left: Some(0.0),
                right: None,
            },
            size: Size {
                width: Dimension::Px(BAR_WIDTH),
                height: Dimension::Auto,
            },
            ..LayoutStyle::default()
        })
        .style(style(Some(accent.solid), None, None));
    let label = Element::container(format!("{key}-label-box"))
        .layout(LayoutStyle {
            size: Size {
                width: Dimension::Px(spec.label_width),
                height: Dimension::Auto,
            },
            shrink: 0.0,
            overflow_x: Overflow::Clip,
            ..LayoutStyle::default()
        })
        .child(text(
            format!("{key}-label"),
            spec.label.clone(),
            typography::BODY,
            color::ON_SURFACE,
        ));
    let body = Element::container(format!("{key}-content"))
        .layout(LayoutStyle {
            direction: FlexDirection::Column,
            grow: 1.0,
            basis: Dimension::Px(0.0),
            justify: Justify::Center,
            ..LayoutStyle::default()
        })
        .child(content);
    let mut row = Element::container(format!("{key}-row"))
        .layout(LayoutStyle {
            gap: 8.0,
            align_items: Align::Center,
            padding: Edges {
                left: 12.0 + BAR_WIDTH * 0.0,
                right: 8.0,
                top: 0.0,
                bottom: 0.0,
            },
            size: Size {
                width: Dimension::Auto,
                height: Dimension::Px(spec.height),
            },
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .style(style(Some(accent.tint), None, None))
        .child(bar)
        .child(label)
        .child(body)
        .child(chip(cx, &format!("{key}-chip"), spec.state))
        .child(override_toggle(
            cx,
            &format!("{key}-override"),
            own,
            spec.applicable,
            spec.toggle.clone(),
        ));
    if !spec.applicable {
        row = row.style(Style {
            effects: Effects {
                opacity: Some(NOT_APPLICABLE_OPACITY),
                ..Effects::default()
            }
            .into(),
            ..style(Some(accent.tint), None, None)
        });
    }
    row
}

/// A one line field of a scope row, as high as Krokiet's `ScopeEdit`.
pub fn line_field(cx: &ViewCx, key: &str, value: &str, editable: bool, on_input: fn(String) -> Msg) -> Element<Msg> {
    let input = text_input(cx, key, key, value.to_owned())
        .look(FieldLook {
            height: FIELD_HEIGHT,
            ..field_look(editable)
        })
        .disabled(!editable)
        .build()
        .on_input(on_input)
        .layout(LayoutStyle {
            grow: 1.0,
            align_items: Align::Center,
            padding: Edges::symmetric(0.0, 11.0),
            size: Size {
                width: Dimension::Auto,
                height: Dimension::Px(FIELD_HEIGHT),
            },
            overflow_x: Overflow::Clip,
            ..LayoutStyle::default()
        })
        .style(style(
            Some(if editable {
                tokens::TEXT_EDIT
            } else {
                tokens::FIELD_DISABLED
            }),
            Some(tokens::DIALOG_FIELD_BORDER),
            Some(radius::SM),
        ));
    focus_line(cx, key, false, input)
}

/// The multi-line field of the folders, `height` being fixed or the room that is left.
pub fn folders_input(
    cx: &ViewCx,
    key: &str,
    value: &str,
    editable: bool,
    on_input: fn(String) -> Msg,
    height: Option<f32>,
) -> Element<Msg> {
    let fill = if editable {
        tokens::TEXT_EDIT
    } else {
        tokens::TEXT_EDIT_DISABLED
    };
    let area = text_area(cx, key, key, value.to_owned())
        .look(FieldLook {
            style: style(Some(fill), Some(tokens::TEXT_EDIT_BORDER), Some(radius::SM)),
            padding: FOLDERS_PADDING,
            ..field_look(editable)
        })
        .disabled(!editable)
        .build()
        .on_input(on_input)
        .layout(LayoutStyle {
            grow: if height.is_some() { 0.0 } else { 1.0 },
            basis: if height.is_some() {
                Dimension::Auto
            } else {
                Dimension::Px(0.0)
            },
            shrink: if height.is_some() { 0.0 } else { 1.0 },
            size: Size {
                width: Dimension::Auto,
                height: height.map_or(Dimension::Auto, Dimension::Px),
            },
            overflow_y: Overflow::ScrollHidden,
            padding: FOLDERS_PADDING,
            direction: FlexDirection::Column,
            ..LayoutStyle::default()
        })
        .style(style(Some(fill), Some(tokens::TEXT_EDIT_BORDER), Some(radius::SM)));
    focus_line(cx, key, false, area)
}

/// A field of several lines under a small hint, the folders of the scope.
pub fn folders_area(
    cx: &ViewCx,
    key: &str,
    hint: &str,
    value: &str,
    editable: bool,
    on_input: fn(String) -> Msg,
) -> Element<Msg> {
    Element::container(format!("{key}-column"))
        .layout(LayoutStyle {
            direction: FlexDirection::Column,
            gap: 2.0,
            grow: 1.0,
            basis: Dimension::Px(0.0),
            ..LayoutStyle::default()
        })
        .child(text(format!("{key}-hint"), hint, tokens::SMALL, tokens::HINT))
        .child(folders_input(cx, key, value, editable, on_input, None))
}

pub fn set_names(app: &Krokiet) -> Vec<String> {
    let scope = &app.settings.scope;
    scope
        .sets
        .iter()
        .map(|set| {
            if set.name == scope.default_set {
                fl(
                    "scope_folder_set_default_suffix",
                    &[("name", set.name.clone())],
                    format!("{} (default)", set.name),
                )
            } else {
                set.name.clone()
            }
        })
        .collect()
}

pub fn set_combo(app: &Krokiet, combo: Combo, chosen: usize, enabled: bool) -> Element<Msg> {
    let names = set_names(app);
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let key = if combo == Combo::ToolSet {
        "tool-set"
    } else {
        "viewed-set"
    };
    let element = krokiet_zelazo_widgets::combo::Combo {
        key,
        values: &names,
        chosen,
        open: app.settings.open == Some(combo),
        height: krokiet_zelazo_widgets::combo::HEIGHT,
        disabled: !enabled,
    }
    .view(Msg::ToggleCombo(combo), Msg::ToggleCombo(combo), move |index| {
        if combo == Combo::ToolSet {
            Msg::Scope(ScopeMsg::ToolSet(index))
        } else {
            Msg::Scope(ScopeMsg::ViewSet(index))
        }
    });
    if enabled {
        element
    } else {
        element.style(style(
            Some(tokens::TEXT_EDIT_DISABLED),
            Some(tokens::TEXT_EDIT_BORDER),
            Some(radius::SM),
        ))
    }
}

pub fn scope_view(app: &Krokiet, cx: &ViewCx, suffix: &str) -> Element<Msg> {
    let tool = app.tool;
    let store = &app.settings.scope;
    let over = store.tool_override(tool);
    let defaults = tool_defaults(tool);
    let label_width = FIELD_LABELS
        .iter()
        .map(|(field, ..)| text_width(cx, &field_label(*field), typography::BODY))
        .fold(MIN_LABEL_WIDTH, f32::max)
        .ceil();
    let width = app
        .window
        .map_or(MAX_WIDTH, |(w, _)| (w as f32 - WINDOW_MARGIN).min(MAX_WIDTH));
    let state_of = |field| {
        if field_applies(tool, field) {
            field_state(&over, &defaults, field)
        } else {
            FieldState::Linked
        }
    };
    let own_set = over.set.is_some();
    let set_state = if own_set {
        FieldState::Changed
    } else {
        FieldState::Linked
    };
    let spec = |key, field: ScopeField, height| Row {
        key,
        label: field_label(field),
        label_width,
        state: state_of(field),
        applicable: field_applies(tool, field),
        height,
        toggle: Msg::Scope(ScopeMsg::Override(field, state_of(field) == FieldState::Linked)),
    };
    let editable = |field: ScopeField| field_applies(tool, field) && state_of(field) != FieldState::Linked;
    let chosen_set = store.set_index(&store.base_name(&over)).unwrap_or_default();

    let set_row = scope_row(
        cx,
        &Row {
            key: "scope-set",
            label: fl("scope_preset_row", &[], "Scan scope set".to_owned()),
            label_width,
            state: set_state,
            applicable: true,
            height: ROW_HEIGHT,
            toggle: Msg::Scope(ScopeMsg::OwnSet(!own_set)),
        },
        Element::container("scope-set-controls")
            .layout(LayoutStyle {
                gap: SET_BUTTON_GAP,
                align_items: Align::Center,
                ..LayoutStyle::default()
            })
            .child(set_combo(app, Combo::ToolSet, chosen_set, own_set))
            .child(dialog_button(
                "scope-save-set",
                None,
                &fl("scope_folder_set_save", &[], "Save as new set".to_owned()),
                true,
                Msg::Scope(ScopeMsg::NameOpen(NameAction::SaveForTool)),
            )),
    );

    let folders_editable = editable(ScopeField::Folders);
    let folders = scope_row(
        cx,
        &spec("scope-folders", ScopeField::Folders, FOLDERS_ROW_HEIGHT),
        Element::container("scope-folders-columns")
            .layout(LayoutStyle {
                gap: SET_BUTTON_GAP,
                size: Size {
                    width: Dimension::Auto,
                    height: Dimension::Px(FOLDERS_ROW_HEIGHT - 16.0),
                },
                ..LayoutStyle::default()
            })
            .child(folders_area(
                cx,
                "scope-included",
                &fl(
                    "scope_folders_included_short",
                    &[],
                    "Included folders (one per line)".to_owned(),
                ),
                &app.scope_ui.tool_included,
                folders_editable,
                |text| Msg::Scope(ScopeMsg::ToolFolders(true, text)),
            ))
            .child(folders_area(
                cx,
                "scope-excluded",
                &fl(
                    "scope_folders_excluded_short",
                    &[],
                    "Excluded folders (one per line)".to_owned(),
                ),
                &app.scope_ui.tool_excluded,
                folders_editable,
                |text| Msg::Scope(ScopeMsg::ToolFolders(false, text)),
            )),
    );

    let mut rows = vec![set_row, folders];
    let fields: [(&str, ScopeField, TextField, fn(String) -> Msg); 5] = [
        (
            "scope-excluded-items",
            ScopeField::ExcludedItems,
            TextField::ExcludedItems,
            |t| Msg::SettingText(TextField::ExcludedItems, t),
        ),
        (
            "scope-allowed",
            ScopeField::AllowedExtensions,
            TextField::AllowedExtensions,
            |t| Msg::SettingText(TextField::AllowedExtensions, t),
        ),
        (
            "scope-excluded-ext",
            ScopeField::ExcludedExtensions,
            TextField::ExcludedExtensions,
            |t| Msg::SettingText(TextField::ExcludedExtensions, t),
        ),
        ("scope-min", ScopeField::MinimumSize, TextField::MinimumSize, |t| {
            Msg::SettingText(TextField::MinimumSize, t)
        }),
        ("scope-max", ScopeField::MaximumSize, TextField::MaximumSize, |t| {
            Msg::SettingText(TextField::MaximumSize, t)
        }),
    ];
    for (key, field, text_field, on_input) in fields {
        let input = line_field(
            cx,
            &format!("{key}-field"),
            &app.settings.text(text_field),
            editable(field),
            on_input,
        );
        rows.push(scope_row(cx, &spec(key, field, ROW_HEIGHT), input));
    }

    let differs = over.set != defaults.set
        || ScopeField::ALL
            .iter()
            .any(|field| field_applies(tool, *field) && !over.field_matches(&defaults, *field));
    let reset = if differs {
        dialog_button(
            "scope-reset-all",
            None,
            &fl("scope_reset_all", &[], "Reset to the defaults of the tool".to_owned()),
            true,
            Msg::Scope(ScopeMsg::ResetAll),
        )
    } else {
        dialog_button(
            "scope-reset-all",
            None,
            &fl("scope_reset_all", &[], "Reset to the defaults of the tool".to_owned()),
            false,
            Msg::Idle,
        )
    };
    rows.push(
        Element::container("scope-footer-row")
            .layout(LayoutStyle {
                gap: 8.0,
                align_items: Align::Center,
                ..LayoutStyle::default()
            })
            .child(
                Element::container("scope-hint-box")
                    .layout(LayoutStyle {
                        grow: 1.0,
                        basis: Dimension::Px(0.0),
                        ..LayoutStyle::default()
                    })
                    .child(text(
                        "scope-hint",
                        fl("scope_hint", &[], "PRESET rows are shared: changing them changes every tool linked to the preset. TOOL rows use the defaults of this tool, OWN rows were changed for this tool only.".to_owned()),
                        tokens::SMALL,
                        tokens::HINT,
                    )),
            )
            .child(reset),
    );
    let body = Element::container("scope-body").layout(LayoutStyle {
        direction: FlexDirection::Column,
        gap: ROW_GAP,
        size: Size {
            width: Dimension::Percent(100.0),
            height: Dimension::Auto,
        },
        ..LayoutStyle::default()
    });
    let title = format!(
        "{} - {}",
        fl("scope_popup_title", &[], "Scan scope".to_owned()),
        tool_title(tool)
    );
    crate::confirm::frame_ok_only(
        &title,
        (width, None),
        vec![body.with_children(rows)],
        accent_button(&format!("dialog-ok{suffix}"), "OK", Msg::ClosePopup),
        Edges::all(BODY_PADDING),
        suffix,
    )
}

const UNDER_SUFFIX: &str = "-under";

pub fn tool_title(tool: Tool) -> String {
    tool.name().to_owned()
}

pub fn name_view(app: &Krokiet, cx: &ViewCx, action: NameAction) -> Element<Msg> {
    let rename = action == NameAction::Rename;
    let title = if rename {
        fl(
            "popup_folder_set_rename_title",
            &[],
            "Rename the scan scope set".to_owned(),
        )
    } else {
        fl(
            "popup_folder_set_name_title",
            &[],
            "Name of the new scan scope set".to_owned(),
        )
    };
    let hint = fl(
        "popup_folder_set_name_hint",
        &[],
        "Name of the scan scope set".to_owned(),
    );
    let input = text_input(cx, "folder-set-name", "Name", app.scope_ui.name.clone())
        .look(FieldLook {
            height: FIELD_HEIGHT + 4.0,
            ..field_look(true)
        })
        .build()
        .on_input(|text| Msg::Scope(ScopeMsg::NameDraft(text)))
        .on_submit(|_| Msg::Confirm)
        .layout(LayoutStyle {
            align_items: Align::Center,
            padding: Edges::symmetric(0.0, 11.0),
            size: Size {
                width: Dimension::Auto,
                height: Dimension::Px(FIELD_HEIGHT + 4.0),
            },
            overflow_x: Overflow::Clip,
            ..LayoutStyle::default()
        })
        .style(style(
            Some(tokens::TEXT_EDIT),
            Some(tokens::DIALOG_FIELD_BORDER),
            Some(radius::SM),
        ));
    let input = focus_line(cx, "folder-set-name", false, input);
    let ok = if app.scope_ui.name.trim().is_empty() {
        accent_button_disabled("dialog-ok", "OK")
    } else {
        accent_button("dialog-ok", "OK", Msg::Confirm)
    };
    crate::confirm::frame_sized_padded(
        &title,
        (NAME_WIDTH, None),
        vec![
            Element::container("folder-set-name-body")
                .layout(LayoutStyle {
                    direction: FlexDirection::Column,
                    gap: 8.0,
                    padding: Edges::all(NAME_PADDING),
                    size: Size {
                        width: Dimension::Percent(100.0),
                        height: Dimension::Auto,
                    },
                    ..LayoutStyle::default()
                })
                .child(text("folder-set-name-hint", hint, typography::BODY, color::ON_SURFACE))
                .child(input),
        ],
        ok,
        Edges::all(0.0),
    )
}

pub fn delete_view(app: &Krokiet) -> Element<Msg> {
    let scope = &app.settings.scope;
    let mut users: Vec<String> = scope.users_of(&scope.viewed_set).into_iter().map(tool_title).collect();
    if users.is_empty() {
        users.push(fl("scope_set_user_none", &[], "no tool".to_owned()));
    }
    let question = fl(
        "popup_delete_folder_set_text",
        &[
            ("name", scope.viewed_set.clone()),
            ("users", users.join(", ")),
            ("default", scope.default_set.clone()),
        ],
        format!(
            "The set \"{}\" is used by: {}. They will follow the default set \"{}\" instead.",
            scope.viewed_set,
            users.join(", "),
            scope.default_set
        ),
    );
    let lines = question
        .lines()
        .enumerate()
        .map(|(index, line)| {
            text(
                format!("delete-set-line-{index}"),
                line,
                typography::BODY,
                color::ON_SURFACE,
            )
        })
        .collect();
    crate::confirm::frame_sized(
        &fl("popup_delete_folder_set_title", &[], "Delete scan scope set".to_owned()),
        (crate::confirm::WIDTH, Some(crate::confirm::MIN_HEIGHT)),
        lines,
        Some(destructive_button("dialog-ok", "OK", Msg::Confirm)),
    )
}

/// The popups of the scope: the window of the tool, and over it or over the settings the name and deletion questions.
pub fn view(app: &Krokiet, cx: &ViewCx) -> Vec<Element<Msg>> {
    let mut page = Vec::new();
    let under = match app.popup {
        Some(Popup::FolderSetName(_) | Popup::DeleteFolderSet) => app.scope_ui.return_to,
        other => other,
    };
    if under == Some(Popup::Scope) {
        let stacked = app.popup != Some(Popup::Scope);
        page.push(scope_view(app, cx, if stacked { UNDER_SUFFIX } else { "" }));
    }
    match app.popup {
        Some(Popup::FolderSetName(action)) => page.push(name_view(app, cx, action)),
        Some(Popup::DeleteFolderSet) => page.push(delete_view(app)),
        _ => {}
    }
    page
}
