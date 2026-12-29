//! The Search section of the settings: the scan scope sets and their values, then the settings every tool shares, as
//! The search settings list.

use zelazo::{
    app::{Element, ViewCx},
    ir::{
        Align, Dimension, Edges, FlexDirection, LayoutStyle, Size,
        tokens::{color, typography},
    },
};

use crate::{
    Krokiet, Msg,
    data::Tool,
    left_panel::tool_icon,
    options::{Combo, Search, Switch},
    scope::{ScopeField, ScopeValues},
    scope_popup::{folders_input, line_field, set_combo},
    scope_ui::{NameAction, ScopeMsg},
    settings::{DOT_GUTTER, dotted, hint, label_cell, row, toggle_row},
    settings_sections::{header, thread_slider},
    widgets::{
        controls::{button, colored_icon, std_button, std_button_of_height, text, text_line},
        i18n::{fl, tr},
        tokens,
    },
};

const SEARCH_LABEL_WIDTH: f32 = 121.0;
const GROUP_HEIGHT: f32 = 24.0;
const GROUP_GAP: f32 = 10.0;
const OWN_ROW_HEIGHT: f32 = 26.0;
const OWN_ICON: f32 = 20.0;
const OWN_ICON_CELL: f32 = 24.0;
const FOLDERS_HEIGHT: f32 = 89.0;
const RESET_HEIGHT: f32 = 24.0;
const SETS_GAP: f32 = 2.0;
const FOLDERS_HEAD_HEIGHT: f32 = 28.0;
const FOLDERS_GAP: f32 = 2.0;
const BUTTON_GAP: f32 = 5.0;
const SIZE_GAP: f32 = 12.0;

fn pushed_down(key: &str, element: Element<Msg>) -> Element<Msg> {
    Element::container(key.to_owned())
        .layout(LayoutStyle {
            direction: FlexDirection::Column,
            padding: Edges {
                top: SETS_GAP,
                ..Edges::all(0.0)
            },
            ..LayoutStyle::default()
        })
        .child(element)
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

fn group_header(key: &str, title: &str) -> Element<Msg> {
    Element::container(format!("{key}-box"))
        .layout(LayoutStyle {
            padding: Edges {
                left: DOT_GUTTER,
                ..Edges::all(0.0)
            },
            align_items: Align::Center,
            size: Size {
                width: Dimension::Auto,
                height: Dimension::Px(GROUP_HEIGHT),
            },
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .child(text(key, title, tokens::BOLD, color::ON_SURFACE))
}

fn tools_with_own(app: &Krokiet) -> Element<Msg> {
    let own: Vec<Tool> = Tool::ALL.into_iter().filter(|tool| app.has_own_scope(*tool)).collect();
    let caption = if own.is_empty() {
        fl(
            "scope_tools_with_own_none",
            &[],
            "no tool overrides the scan scope".to_owned(),
        )
    } else {
        fl(
            "scope_tools_with_own",
            &[],
            "Tools with their own scan scope:".to_owned(),
        )
    };
    let mut line = vec![text("own-tools-text", caption, typography::BODY, color::ON_SURFACE)];
    line.extend(own.into_iter().map(|tool| {
        Element::container(format!("own-tool-{}", tool.key()))
            .layout(LayoutStyle {
                size: Size {
                    width: Dimension::Px(OWN_ICON_CELL),
                    height: Dimension::Auto,
                },
                align_items: Align::Center,
                shrink: 0.0,
                ..LayoutStyle::default()
            })
            .child(colored_icon(
                format!("own-tool-{}-icon", tool.key()),
                tool_icon(tool),
                tokens::SCOPE_OWN,
                OWN_ICON,
            ))
    }));
    dotted(
        "own-tools",
        app.settings.scopes_changed(),
        row("own-tools-row", line).layout(LayoutStyle {
            gap: 6.0,
            align_items: Align::Center,
            size: Size {
                width: Dimension::Auto,
                height: Dimension::Px(OWN_ROW_HEIGHT),
            },
            ..LayoutStyle::default()
        }),
    )
}

fn labelled(key: &str, label: &str, content: Element<Msg>) -> Element<Msg> {
    dotted(
        key,
        false,
        row(
            &format!("{key}-row"),
            vec![label_cell(&format!("{key}-label"), label, SEARCH_LABEL_WIDTH), content],
        ),
    )
}

fn sets(app: &Krokiet) -> Vec<Element<Msg>> {
    let scope = &app.settings.scope;
    let viewed_is_default = scope.viewed_set == scope.default_set;
    let viewed = scope.set_index(&scope.viewed_set).unwrap_or_default();
    let action = |key: &str, english: &str, label_key: &str, msg: Msg, enabled: bool| {
        let label = fl(label_key, &[], english.to_owned());
        if enabled {
            std_button(key, &label, msg)
        } else {
            button(key, None, &label, false, Msg::Idle)
        }
    };
    let buttons = vec![
        action(
            "set-new",
            "New",
            "scope_folder_set_new",
            Msg::Scope(ScopeMsg::NameOpen(NameAction::New)),
            true,
        ),
        action(
            "set-duplicate",
            "Duplicate",
            "scope_folder_set_duplicate",
            Msg::Scope(ScopeMsg::NameOpen(NameAction::Duplicate)),
            true,
        ),
        action(
            "set-rename",
            "Rename",
            "scope_folder_set_rename",
            Msg::Scope(ScopeMsg::NameOpen(NameAction::Rename)),
            true,
        ),
        action(
            "set-delete",
            "Delete",
            "scope_folder_set_delete",
            Msg::Scope(ScopeMsg::DeleteAsk),
            !viewed_is_default,
        ),
        action(
            "set-default",
            "Set as default",
            "scope_folder_set_set_default",
            Msg::Scope(ScopeMsg::SetDefault),
            !viewed_is_default,
        ),
    ];
    vec![
        group_header(
            "sets-header",
            &fl(
                "scope_group_folder_sets",
                &[],
                "Scan scope sets - shared by all presets".to_owned(),
            ),
        ),
        labelled(
            "default-set",
            &fl("scope_default_set_label", &[], "Default set:".to_owned()),
            text_line(
                "default-set-name",
                scope.default_set.clone(),
                typography::BODY,
                color::ON_SURFACE,
            ),
        ),
        labelled(
            "viewed-set",
            &fl("scope_set_in_preset", &[], "Set shown below:".to_owned()),
            set_combo(app, Combo::ViewedSet, viewed, true),
        ),
        pushed_down(
            "set-buttons-pad",
            dotted(
            "set-buttons",
            false,
            row("set-buttons-row", buttons).layout(LayoutStyle {
                gap: BUTTON_GAP,
                align_items: Align::Stretch,
                size: Size {
                    width: Dimension::Auto,
                    height: Dimension::Auto,
                },
                ..LayoutStyle::default()
            }),
        ),
        ),
        pushed_down(
            "sets-hint-pad",
            dotted(
            "sets-hint",
            false,
            hint(
                "sets-hint-text",
                &fl(
                    "scope_folder_sets_hint",
                    &[],
                    "Choosing a set here only changes which set is shown and edited below, nothing in the running app changes. Editing the values changes the set itself, so every tool that uses it. Tools follow the default set unless they pick their own set in the scan scope window. The default set cannot be deleted, make another set the default first.".to_owned(),
                ),
            ),
        ),
        ),
    ]
}

fn reset_button(key: &str, field: ScopeField) -> Element<Msg> {
    std_button_of_height(
        key,
        &fl("scope_reset_field", &[], "Reset".to_owned()),
        Msg::Scope(ScopeMsg::ResetField(field)),
        RESET_HEIGHT,
    )
}

fn text_row(
    cx: &ViewCx,
    key: &str,
    label: &str,
    field: ScopeField,
    value: &str,
    differs: bool,
    on_input: fn(String) -> Msg,
) -> Element<Msg> {
    let mut cells = vec![
        label_cell(&format!("{key}-label"), label, SEARCH_LABEL_WIDTH),
        line_field(cx, key, value, true, on_input),
    ];
    if differs {
        cells.push(reset_button(&format!("{key}-reset"), field));
    }
    dotted(key, false, row(&format!("{key}-row"), cells))
}

fn values(app: &Krokiet, cx: &ViewCx) -> Vec<Element<Msg>> {
    let set = app.settings.scope.viewed_values();
    let factory = ScopeValues::default();
    let ui = &app.scope_ui;
    let folders_differ = set.folders != factory.folders;
    let hint_of = |key: &str, english: &str| fl(key, &[], english.to_owned());
    let included_hint = hint_of("scope_folders_included_short", "Included folders (one per line)");
    let excluded_hint = hint_of("scope_folders_excluded_short", "Excluded folders (one per line)");
    let mut included_head = vec![
        Element::container("set-included-hint-box")
            .layout(LayoutStyle {
                grow: 1.0,
                basis: Dimension::Px(0.0),
                ..LayoutStyle::default()
            })
            .child(text(
                "set-included-hint",
                included_hint,
                tokens::SMALL,
                color::ON_SURFACE,
            )),
    ];
    if folders_differ {
        included_head.push(reset_button("set-folders-reset", ScopeField::Folders));
    }
    let included_head = row("set-included-head", included_head).layout(LayoutStyle {
        gap: 8.0,
        align_items: Align::Center,
        size: Size {
            width: Dimension::Auto,
            height: Dimension::Px(FOLDERS_HEAD_HEIGHT),
        },
        ..LayoutStyle::default()
    });
    let included_input = folders_input(
        cx,
        "set-included",
        &ui.set_included,
        true,
        |text| Msg::Scope(ScopeMsg::SetFolders(true, text)),
        Some(FOLDERS_HEIGHT),
    );
    let excluded_input = folders_input(
        cx,
        "set-excluded",
        &ui.set_excluded,
        true,
        |text| Msg::Scope(ScopeMsg::SetFolders(false, text)),
        Some(FOLDERS_HEIGHT - 1.0),
    );
    let size_cells = vec![
        label_cell("file-size-label", &tr("File Size(Kilobytes)"), 0.0),
        spacer("file-size-gap", SIZE_GAP),
        text("file-size-min-label", tr("Min:"), typography::BODY, color::ON_SURFACE),
        line_field(cx, "set-minimum", &ui.set_minimum, true, |text| {
            Msg::Scope(ScopeMsg::SetText(ScopeField::MinimumSize, text))
        }),
        text("file-size-max-label", tr("Max:"), typography::BODY, color::ON_SURFACE),
        line_field(cx, "set-maximum", &ui.set_maximum, true, |text| {
            Msg::Scope(ScopeMsg::SetText(ScopeField::MaximumSize, text))
        }),
    ];
    let mut rows = vec![
        group_header(
            "values-header",
            &fl(
                "scope_group_overridable",
                &[],
                "Scan scope values of the set".to_owned(),
            ),
        ),
        dotted(
            "set-folders",
            false,
            Element::container("set-folders-box")
                .layout(LayoutStyle {
                    direction: FlexDirection::Column,
                    gap: FOLDERS_GAP,
                    size: Size {
                        width: Dimension::Auto,
                        height: Dimension::Auto,
                    },
                    ..LayoutStyle::default()
                })
                .child(included_head)
                .child(included_input)
                .child(
                    Element::container("set-excluded-hint-box")
                        .layout(LayoutStyle {
                            padding: Edges {
                                top: 1.0,
                                ..Edges::all(0.0)
                            },
                            ..LayoutStyle::default()
                        })
                        .child(text(
                            "set-excluded-hint",
                            excluded_hint,
                            tokens::SMALL,
                            color::ON_SURFACE,
                        )),
                )
                .child(excluded_input),
        ),
        text_row(
            cx,
            "set-excluded-items",
            &tr("Excluded item:"),
            ScopeField::ExcludedItems,
            &set.excluded_items,
            set.excluded_items != factory.excluded_items,
            |text| Msg::Scope(ScopeMsg::SetText(ScopeField::ExcludedItems, text)),
        ),
        text_row(
            cx,
            "set-allowed-extensions",
            &tr("Allowed extensions:"),
            ScopeField::AllowedExtensions,
            &set.allowed_extensions,
            set.allowed_extensions != factory.allowed_extensions,
            |text| Msg::Scope(ScopeMsg::SetText(ScopeField::AllowedExtensions, text)),
        ),
        text_row(
            cx,
            "set-excluded-extensions",
            &tr("Excluded extensions:"),
            ScopeField::ExcludedExtensions,
            &set.excluded_extensions,
            set.excluded_extensions != factory.excluded_extensions,
            |text| Msg::Scope(ScopeMsg::SetText(ScopeField::ExcludedExtensions, text)),
        ),
    ];
    let mut size_row = size_cells;
    if set.minimum_file_size != factory.minimum_file_size || set.maximum_file_size != factory.maximum_file_size {
        size_row.push(reset_button("set-size-reset", ScopeField::MinimumSize));
    }
    rows.push(dotted("file-size", false, row("file-size-row", size_row)));
    rows
}

pub fn search(app: &Krokiet, cx: &ViewCx) -> Vec<Element<Msg>> {
    let state = &app.settings;
    let mut rows = vec![
        header("search-header", &tr("Search settings")),
        tools_with_own(app),
        spacer("own-gap", GROUP_GAP),
    ];
    rows.extend(sets(app));
    rows.push(spacer("sets-gap", GROUP_GAP - 2.0));
    rows.extend(values(app, cx));
    rows.push(spacer("values-gap", GROUP_GAP));
    rows.push(group_header(
        "preset-only-header",
        &fl(
            "scope_group_preset_only",
            &[],
            "Preset settings - the same for every tool".to_owned(),
        ),
    ));
    for option in [Search::Recursive, Search::OtherFilesystems, Search::HideHardLinks] {
        rows.push(toggle_row(state, Switch::Search(option), true));
    }
    rows.push(hint("hard-links-hint", &tr("Hide hard links to same files in results")));
    rows.push(thread_slider(cx, state));
    rows
}
