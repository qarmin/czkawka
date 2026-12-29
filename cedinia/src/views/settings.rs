use zelazo::{
    app::{Element, Space, ViewCx},
    ir::{
        Align, Cursor, Dimension, Edges, FlexDirection, Justify, LayoutStyle, Overflow, RevealFocus, Role, Size, Style,
        Token, tokens::color,
    },
    widgets::{button, row},
};

use super::{info::info, page};
use crate::{
    BrokenType, Cedinia, Choice, FilterField, Msg, Setting, SettingsTab,
    data::Tool,
    edit_menu,
    i18n::{self, ids, tr},
    keys,
    look::{
        Icon, category_label, choice_row, divider, fonts, group_header, icon, line, switch_row, tab_bar, text_row,
        tokens,
    },
    options::{MUSIC_AUDIO_CONTENT, VIDEO_METHOD_AUDIO},
    state::{max_size_labels, min_size_labels},
};

const NOTIFICATIONS_BANNER_HEIGHT: f32 = 52.0;
const NOTIFICATIONS_BANNER_GAP: f32 = 8.0;
const NOTIFICATIONS_BANNER_ICON: f32 = 24.0;

const BROKEN_TOGGLE_ORDER: [BrokenType; 6] = [
    BrokenType::Image,
    BrokenType::Audio,
    BrokenType::Pdf,
    BrokenType::Archive,
    BrokenType::Font,
    BrokenType::Markup,
];

fn column(key: &str, rows: Vec<Element<Msg>>) -> Element<Msg> {
    Element::container(key)
        .layout(LayoutStyle {
            direction: FlexDirection::Column,
            overflow_y: Overflow::ScrollHidden,
            grow: 1.0,
            basis: Dimension::Px(0.0),
            ..LayoutStyle::default()
        })
        .reveals_focus(RevealFocus::Nearest)
        .with_children(rows)
}

/// The switch rows of `settings`, each followed by a divider.
fn toggles(app: &Cedinia, settings: &[Setting]) -> Vec<Element<Msg>> {
    settings
        .iter()
        .flat_map(|&setting| {
            let key = keys::setting(setting);
            let enabled = setting != Setting::NotifyOnlyBackground || app.setting(Setting::Notify);
            [
                switch_row(
                    &key,
                    &setting.label(),
                    &setting.detail(),
                    app.setting(setting),
                    enabled,
                    Msg::Flip(setting),
                ),
                divider(&format!("{key}-divider")),
            ]
        })
        .collect()
}

fn general(app: &Cedinia, cx: &ViewCx) -> Element<Msg> {
    let mut rows = vec![category_label(keys::SETTINGS_SCAN, &tr(ids::SETTINGS_SCAN_LABEL))];
    rows.extend(toggles(
        app,
        &[
            Setting::UseCache,
            Setting::IgnoreHidden,
            Setting::Recursive,
            Setting::Notify,
            Setting::NotifyOnlyBackground,
        ],
    ));
    rows.push(category_label(keys::SETTINGS_FILTERS, &tr(ids::SETTINGS_FILTERS_LABEL)));
    let min = min_size_labels();
    let max = max_size_labels();
    rows.push(choice_row(
        keys::SETTINGS_MIN_SIZE,
        &tr(ids::SETTINGS_MIN_FILE_SIZE),
        "",
        &min,
        app.prefs.min_size,
        Msg::MinSize,
    ));
    rows.push(divider("settings-min-size-divider"));
    rows.push(choice_row(
        keys::SETTINGS_MAX_SIZE,
        &tr(ids::SETTINGS_MAX_FILE_SIZE),
        "",
        &max,
        app.prefs.max_size,
        Msg::MaxSize,
    ));
    rows.push(divider("settings-max-size-divider"));
    rows.push(category_label(keys::SETTINGS_LANGUAGE, LANGUAGE_CATEGORY));
    rows.push(language_row(app));
    if app.choosing_language {
        rows.extend(language_options(app));
    }
    rows.push(divider("settings-language-divider"));
    rows.push(category_label(
        keys::SETTINGS_APPEARANCE,
        &tr(ids::SETTINGS_APPEARANCE_LABEL),
    ));
    rows.extend(toggles(app, &[Setting::DarkTheme]));
    rows.push(category_label(keys::SETTINGS_COMMON, &tr(ids::SETTINGS_COMMON_LABEL)));
    for field in FilterField::COMMON {
        rows.push(filter_input(app, cx, field));
        rows.push(divider(&format!("{}-divider", keys::filter(field))));
    }
    column(keys::SETTINGS_LIST, rows)
}

/// The languages under the row of the one in use, the chosen one in gold.
fn language_options(app: &Cedinia) -> Vec<Element<Msg>> {
    let chosen = i18n::language_index(app.language_tag());
    i18n::language_names()
        .into_iter()
        .enumerate()
        .map(|(index, name)| {
            let key = keys::language(index);
            let selected = index == chosen;
            let (size, tint) = if selected {
                (fonts::LABEL_LG_BOLD, tokens::ACCENT_LIGHT)
            } else {
                (fonts::LABEL_LG, color::ON_SURFACE)
            };
            let mut option = Element::new(key.as_str(), Role::Button)
                .named(name.clone())
                .layout(LayoutStyle {
                    direction: FlexDirection::Row,
                    align_items: Align::Center,
                    padding: Edges {
                        top: 0.0,
                        right: 16.0,
                        bottom: 0.0,
                        left: 20.0,
                    },
                    size: Size {
                        width: Dimension::Auto,
                        height: Dimension::Px(LANGUAGE_OPTION_HEIGHT),
                    },
                    shrink: 0.0,
                    ..LayoutStyle::default()
                })
                .cursor(Cursor::Pointer)
                .on_press(Msg::Language(index))
                .child(line(format!("{key}-text"), name, size, tint));
            if selected {
                option = option.style(Style {
                    fill: Some(Token::new(tokens::ACCENT_MUTED_HALF)),
                    ..Style::default()
                });
            }
            option
        })
        .collect()
}

/// The row that shows the language in use and opens the sheet with the others.
fn language_row(app: &Cedinia) -> Element<Msg> {
    let current = i18n::language_names().swap_remove(i18n::language_index(app.language_tag()));
    Element::new(keys::LANGUAGE, Role::Button)
        .named(current.clone())
        .layout(LayoutStyle {
            direction: FlexDirection::Row,
            align_items: Align::Center,
            justify: Justify::Center,
            padding: Edges::symmetric(0.0, 16.0),
            size: Size {
                width: Dimension::Auto,
                height: Dimension::Px(LANGUAGE_ROW_HEIGHT),
            },
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .style(Style {
            fill: Some(Token::new(color::SURFACE)),
            ..Style::default()
        })
        .cursor(Cursor::Pointer)
        .on_press(Msg::OpenLanguages(!app.choosing_language))
        .child(line(
            format!("{}-text", keys::LANGUAGE),
            current,
            fonts::BODY_LG_BOLD,
            tokens::ACCENT_LIGHT,
        ))
}

/// The strip between the tabs and the list when the system blocks the notifications of the app.
fn notifications_banner(cx: &ViewCx) -> Element<Msg> {
    let text = line(
        format!("{}-text", keys::NOTIFICATIONS_BANNER),
        tr(ids::NOTIFICATIONS_DISABLED_BANNER),
        fonts::BODY_LG,
        color::WARNING,
    )
    .layout(LayoutStyle {
        grow: 1.0,
        basis: Dimension::Px(0.0),
        ..LayoutStyle::default()
    });
    Element::container(keys::NOTIFICATIONS_BANNER)
        .layout(LayoutStyle {
            direction: FlexDirection::Row,
            align_items: Align::Center,
            gap: NOTIFICATIONS_BANNER_GAP,
            padding: Edges {
                top: 0.0,
                right: 12.0,
                bottom: 0.0,
                left: 16.0,
            },
            size: Size {
                width: Dimension::Percent(100.0),
                height: Dimension::Px(NOTIFICATIONS_BANNER_HEIGHT),
            },
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .style(Style {
            fill: Some(Token::new(tokens::NOTIFICATIONS_BANNER_FILL)),
            ..Style::default()
        })
        .with_children([
            icon(
                format!("{}-icon", keys::NOTIFICATIONS_BANNER),
                Icon::Bell,
                NOTIFICATIONS_BANNER_ICON,
                color::WARNING,
            ),
            text,
            button(cx, keys::NOTIFICATIONS_ENABLE, tr(ids::NOTIFICATIONS_ENABLE_BUTTON))
                .primary()
                .on_press(Msg::EnableNotifications),
        ])
}

fn fingerprint_warning(cx: &ViewCx) -> Element<Msg> {
    row(
        cx,
        keys::FINGERPRINT_WARNING,
        Space::Sm,
        [line(
            format!("{}-text", keys::FINGERPRINT_WARNING),
            tr(ids::SAME_MUSIC_FINGERPRINT_WARNING),
            fonts::BODY_LG,
            color::WARNING,
        )],
    )
}

fn broken_files_note() -> Element<Msg> {
    Element::container(keys::BROKEN_FILES_NOTE)
        .layout(LayoutStyle {
            padding: Edges::symmetric(8.0, 16.0),
            ..LayoutStyle::default()
        })
        .child(
            Element::text(
                format!("{}-text", keys::BROKEN_FILES_NOTE),
                tr(ids::SETTINGS_BROKEN_FILES_NOTE),
            )
            .style(Style {
                typography: Some(Token::new(fonts::BODY_LG)),
                foreground: Some(Token::new(color::ON_SURFACE_MUTED)),
                ..Style::default()
            }),
        )
}

fn filter_input(app: &Cedinia, cx: &ViewCx, field: FilterField) -> Element<Msg> {
    text_row(
        cx,
        &keys::filter(field),
        &field.label(),
        &field.placeholder(),
        app.prefs.filter(field),
        move |text| Msg::Filter(field, text),
        move |text| Msg::FilterCommit(field, text.to_owned()),
        |input, look| edit_menu::attach(cx, app, input, &keys::filter(field), app.prefs.filter(field), look),
    )
}

fn choice(app: &Cedinia, choice: Choice) -> [Element<Msg>; 2] {
    let key = keys::choice(choice);
    [
        choice_row(
            &key,
            &choice.label(),
            &choice.detail(),
            &choice.options(),
            app.prefs.choices.get(choice),
            move |index| Msg::Pick(choice, index),
        ),
        divider(&format!("{key}-divider")),
    ]
}

fn tools(app: &Cedinia, cx: &ViewCx) -> Element<Msg> {
    let mut rows = Vec::new();
    for tool in [
        Tool::DuplicateFiles,
        Tool::SimilarImages,
        Tool::BigFiles,
        Tool::SameMusic,
        Tool::TemporaryFiles,
        Tool::BrokenFiles,
        Tool::SimilarVideos,
        Tool::DiskUsage,
        Tool::BadNames,
    ] {
        rows.push(group_header(
            &keys::settings_group(tool),
            super::home::style(tool).0,
            &tool.settings_header(),
        ));
        let video_audio = app.prefs.choices.get(Choice::VideoMethod) == VIDEO_METHOD_AUDIO;
        let tool_choices = || {
            Choice::ALL.into_iter().filter(move |choice| {
                choice.tool() == tool
                    && match choice {
                        Choice::AudioPreset => video_audio,
                        Choice::VideoSimilarity => !video_audio,
                        _ => true,
                    }
            })
        };
        if tool == Tool::SameMusic {
            rows.push(category_label(
                "settings-music-tags",
                &tr(ids::SETTINGS_MUSIC_COMPARE_TAGS_LABEL),
            ));
            rows.extend(toggles(
                app,
                &[
                    Setting::MusicTitle,
                    Setting::MusicArtist,
                    Setting::MusicYear,
                    Setting::MusicLength,
                    Setting::MusicGenre,
                    Setting::MusicBitrate,
                    Setting::MusicApproximate,
                ],
            ));
        }
        rows.extend(tool_choices().flat_map(|choice_of| choice(app, choice_of)));
        if tool == Tool::SameMusic && app.prefs.choices.get(Choice::MusicMethod) == MUSIC_AUDIO_CONTENT {
            rows.push(fingerprint_warning(cx));
        }
        match tool {
            Tool::SimilarImages => rows.extend(toggles(
                app,
                &[
                    Setting::IgnoreSameSize,
                    Setting::IgnoreSameResolution,
                    Setting::GalleryCover,
                ],
            )),
            Tool::TemporaryFiles => {
                rows.push(category_label(
                    "settings-temporary-extensions",
                    &tr(ids::SETTINGS_TEMPORARY_FILES_EXTENSIONS_LABEL),
                ));
                rows.push(filter_input(app, cx, FilterField::TemporaryExtensions));
                rows.push(
                    button(cx, keys::TEMPORARY_RESET, tr(ids::SETTINGS_TEMPORARY_FILES_RESET)).on_press(
                        Msg::FilterCommit(
                            FilterField::TemporaryExtensions,
                            czkawka_core::tools::temporary::DEFAULT_TEMP_EXTENSIONS_STR.to_owned(),
                        ),
                    ),
                );
            }
            Tool::BrokenFiles => {
                rows.push(broken_files_note());
                rows.push(category_label(
                    "settings-broken-types",
                    &tr(ids::SETTINGS_BROKEN_FILES_TYPES_LABEL),
                ));
                rows.extend(toggles(app, &BROKEN_TOGGLE_ORDER.map(Setting::Broken)));
            }
            Tool::DiskUsage => rows.extend(toggles(
                app,
                &[Setting::AccurateCategories, Setting::IgnoreExcludedItems],
            )),
            Tool::BadNames => {
                rows.push(category_label(
                    "settings-bad-names-checks",
                    &tr(ids::SETTINGS_BAD_NAMES_CHECKS_LABEL),
                ));
                rows.extend(toggles(
                    app,
                    &[
                        Setting::NameUppercaseExt,
                        Setting::NameEmoji,
                        Setting::NameSpaces,
                        Setting::NameNonAscii,
                        Setting::NameDuplicated,
                    ],
                ));
            }
            _ => {}
        }
    }
    column(keys::SETTINGS_TOOLS, rows)
}

const LANGUAGE_ROW_HEIGHT: f32 = 56.0;
const LANGUAGE_OPTION_HEIGHT: f32 = 48.0;
/// Not translated on purpose: whoever reads the wrong language must still find this.
const LANGUAGE_CATEGORY: &str = "LANGUAGE / JĘZYK";

pub fn settings(app: &Cedinia, cx: &ViewCx) -> Element<Msg> {
    let content = match app.settings_tab {
        SettingsTab::General => general(app, cx),
        SettingsTab::Tools => tools(app, cx),
        SettingsTab::Info => info(app),
    };
    let selected = SettingsTab::ALL
        .iter()
        .position(|tab| *tab == app.settings_tab)
        .unwrap_or(0);
    let labels = SettingsTab::ALL.map(SettingsTab::label);
    let bar = tab_bar(keys::SETTINGS_TABS, &labels, selected, |index| {
        Msg::SettingsTab(SettingsTab::ALL.get(index).copied().unwrap_or_default())
    });
    let mut children = vec![bar];
    if app.settings_tab == SettingsTab::General && app.notifications_enabled == Some(false) {
        children.push(notifications_banner(cx));
    }
    children.push(content);
    page(cx, keys::SETTINGS, children)
}
