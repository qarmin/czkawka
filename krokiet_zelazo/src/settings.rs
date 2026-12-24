//! The settings screen: a title, four section buttons (the open one in the accent), the section's rows of 30 px
//! (combo boxes, checkboxes with grey hints, a slider) in a scrolled column, and Save, Load and Reset under it.

use std::collections::{HashMap, HashSet};

use krokiet_zelazo_widgets::{
    controls::{BUTTON_HEIGHT, accent_button, checkbox, dialog_button, style, text},
    slider::slider,
    tokens,
};
use zelazo::{
    app::{Element, Key, Task, ViewCx},
    ir::{
        Align, Cursor, Dimension, Edges, Effects, FlexDirection, Justify, Layer, LayoutStyle, Overflow, Position, Role,
        Size, State, Style,
        tokens::{color, radius, typography},
    },
};

use crate::{
    Msg,
    disk_usage::DiskToggle,
    options::{Combo, General, Switch, TextField},
    presets::PresetAction,
    settings_sections,
};

pub const ITEM: f32 = 30.0;
const CATEGORY_WIDTH: f32 = 150.0;
const POPUP_MAX: (f32, f32) = (960.0, 880.0);
const POPUP_MARGIN: f32 = 10.0;
const POPUP_PADDING: f32 = 12.0;
/// Slint's popup border does not take room from the 12 px padding, the port's does.
const POPUP_SIDE_EXTRA: f32 = 2.0;
const POPUP_TITLE_HEIGHT: f32 = 32.0;
zelazo::ir::named_enum! {
    /// The sections of the settings, named as their buttons.
    pub enum Section: "settings section" {
        General => "General",
        Layout => "Window and layout",
        Notifications => "Notifications",
        Search => "Search",
        Selection => "Selection",
        Tools => "Tools",
        Thumbnails => "Thumbnails",
        Cache => "Cache",
    }
}

/// The open section, the checked checkboxes, the value each combo box shows, the combo box whose list is open, and
/// the application scale.
#[derive(Clone, Debug, PartialEq)]
pub struct SettingsState {
    pub section: Section,
    pub switches: HashSet<Switch>,
    pub choices: HashMap<Combo, usize>,
    pub texts: HashMap<TextField, String>,
    /// The column widths of each tool by its key, filled when a preset is saved and read when one is loaded.
    pub tab_widths: std::collections::BTreeMap<String, Vec<f32>>,
    /// The locked columns of each tool by its key, saved and read together with `tab_widths`.
    pub tab_locks: std::collections::BTreeMap<String, Vec<usize>>,
    pub open: Option<Combo>,
    pub scale: f32,
    pub disk_view: crate::disk_detail::DiskView,
    pub presets: crate::presets::Presets,
    /// The scan scope sets shared by all presets and the overrides of single tools.
    pub scope: crate::scope::ScopeStore,
    /// The preset as it was last loaded or saved; what differs from it is unsaved.
    pub clean: Option<crate::changes::Clean>,
    /// Sizes of the real cache folders; `None` in the mock, which shows fixed sample lines.
    pub cache_info: Option<crate::cache_info::CacheInfo>,
}

impl Default for SettingsState {
    fn default() -> Self {
        Self {
            section: Section::General,
            switches: Switch::defaults().into_iter().collect(),
            choices: HashMap::new(),
            texts: HashMap::new(),
            tab_widths: std::collections::BTreeMap::new(),
            tab_locks: std::collections::BTreeMap::new(),
            open: None,
            scale: 1.0,
            disk_view: crate::disk_detail::DiskView::default(),
            presets: crate::presets::Presets::default(),
            scope: crate::scope::ScopeStore::default(),
            clean: None,
            cache_info: None,
        }
    }
}

impl crate::Krokiet {
    /// A preset was read: the scan scope comes from the sets, so the folders and fields show what the shown tool uses.
    /// `legacy_preset` is the preset whose own folders and fields become the default set when no set exists yet.
    pub(crate) fn scope_after_load(&mut self, legacy_preset: Option<usize>) {
        if let Some(preset) = legacy_preset {
            if let Some((included, excluded)) = crate::krokiet_config::read_paths(preset) {
                self.included = included;
                self.excluded = excluded;
            }
            let values = self.working_scope();
            let scope = &mut self.settings.scope;
            let default = scope.default_set.clone();
            if let Some(slot) = scope.values_mut(&default) {
                *slot = values;
            }
        }
        self.scope_apply();
    }

    /// How many duplicates a scan finds, and the Mock results combo box showing it when it is one of its values.
    pub fn set_mock_results(&mut self, count: usize) {
        self.mock_results = count;
        if let Some(index) = crate::options::MOCK_COUNTS.iter().position(|known| *known == count) {
            self.settings.choices.insert(Combo::MockResults, index);
        }
    }
}

impl crate::Krokiet {
    pub(crate) fn update_settings(&mut self, msg: &Msg) -> Task<Msg> {
        let persist = self.source == crate::DataSource::Real;
        let state = &mut self.settings;
        match *msg {
            Msg::Switch(switch) => {
                state.flip(switch);
                if switch == Switch::General(General::DarkTheme) {
                    return Task::set_theme(krokiet_zelazo_widgets::theme(state.is_on(switch)));
                }
            }
            Msg::SettingText(field, ref text) => drop(state.texts.insert(field, text.clone())),
            Msg::ToggleCombo(combo) => state.open = if state.open == Some(combo) { None } else { Some(combo) },
            Msg::Choose(combo, index) => {
                if combo == Combo::Preset && state.is_dirty() {
                    state.open = None;
                    self.report_unsaved_preset();
                    return Task::none();
                }
                state.choices.insert(combo, index);
                state.open = None;
                if combo == Combo::Preset && persist {
                    return self.update_settings(&Msg::Preset(PresetAction::Load));
                }
                state.apply_video_preset(combo, index);
                if combo == Combo::MockResults {
                    self.mock_results = crate::options::MOCK_COUNTS.get(index).copied().unwrap_or(0);
                }
            }
            Msg::Scale(scale) => state.scale = (scale * 20.0).round() / 20.0,
            Msg::DiskLevels(levels) => {
                state.disk_view.levels = levels.clamp(
                    crate::krokiet_config::DISK_MIN_LEVELS,
                    crate::krokiet_config::DISK_MAX_LEVELS,
                );
            }
            Msg::DiskDetail(slider, value) => slider.set(&mut state.disk_view.detail, value),
            Msg::DiskZoom(ref zoom) => self.disk.zoom_to(zoom.clone()),
            Msg::DiskType(category, additive) => self.disk.click_type(category, additive),
            Msg::DiskHighlight(ref extension) => self.disk.toggle_highlight(extension.clone()),
            Msg::DiskToggle(DiskToggle::Extensions) => self.disk.extensions_open = !self.disk.extensions_open,
            Msg::DiskToggle(DiskToggle::Headers) => state.disk_view.headers = !state.disk_view.headers,
            Msg::DiskToggle(DiskToggle::Borders) => state.disk_view.borders = !state.disk_view.borders,
            Msg::EditPresetName | Msg::PresetNameDraft(_) | Msg::SavePresetName => crate::presets::update(state, msg),
            Msg::Preset(action) => {
                if action == PresetAction::Save {
                    let edited = self.working_scope();
                    self.settings.scope.flush(self.tool, &edited);
                    self.settings.tab_widths = self.columns.export();
                    self.settings.tab_locks = self.columns.export_locks();
                }
                let chosen = self.settings.chosen_index(Combo::Preset);
                let note = crate::presets::act(&mut self.settings, action, persist);
                self.messages.push(note);
                if persist {
                    match action {
                        PresetAction::Save => {
                            let folders = self.settings.scope.default_values().folders;
                            if let Err(error) = crate::krokiet_config::write_paths(chosen, &folders) {
                                self.messages.push(error);
                            }
                        }
                        PresetAction::Load => self.scope_after_load(None),
                        PresetAction::Reset => {}
                    }
                }
                if action == PresetAction::Reset {
                    self.scope_apply();
                }
                if action == PresetAction::Load && self.settings.is_on(Switch::General(General::LoadTabSizes)) {
                    self.columns.import(&self.settings.tab_widths);
                    self.columns.import_locks(&self.settings.tab_locks);
                }
                let state = &self.settings;
                let dark = state.is_on(Switch::General(General::DarkTheme));
                return Task::set_theme(krokiet_zelazo_widgets::theme(dark));
            }
            _ => {}
        }
        Task::none()
    }
}

/// A combo box of the settings with its list open when it is the open one.
pub fn combo_box(state: &SettingsState, key: &str, combo: Combo) -> Element<Msg> {
    sized_combo_box(state, key, combo, krokiet_zelazo_widgets::combo::HEIGHT)
}

pub fn disabled_combo_box(state: &SettingsState, key: &str, combo: Combo, height: f32) -> Element<Msg> {
    combo_with(state, key, combo, height, true)
}

pub fn sized_combo_box(state: &SettingsState, key: &str, combo: Combo, height: f32) -> Element<Msg> {
    combo_with(state, key, combo, height, false)
}

fn combo_with(state: &SettingsState, key: &str, combo: Combo, height: f32, disabled: bool) -> Element<Msg> {
    krokiet_zelazo_widgets::combo::Combo {
        key,
        values: combo.values(),
        chosen: state.chosen_index(combo),
        open: state.open == Some(combo),
        height,
        disabled,
    }
    .view(Msg::ToggleCombo(combo), Msg::ToggleCombo(combo), move |index| {
        Msg::Choose(combo, index)
    })
}

impl SettingsState {
    pub fn is_on(&self, switch: Switch) -> bool {
        self.switches.contains(&switch)
    }

    pub fn flip(&mut self, switch: Switch) {
        if !self.switches.remove(&switch) {
            self.switches.insert(switch);
        }
    }

    /// The index of the value a combo box shows: its first one until another was chosen.
    /// The value of `values` that the combo box shows, `None` when its index is past the end.
    pub fn pick<T: Copy, const N: usize>(&self, combo: Combo, values: [T; N]) -> Option<T> {
        values.get(self.chosen_index(combo)).copied()
    }

    /// What the field shows: what was typed, else the default.
    pub fn text(&self, field: TextField) -> String {
        self.texts.get(&field).cloned().unwrap_or_else(|| field.default_text())
    }

    /// The number typed in a field, `None` when it is not one.
    pub fn number<T: std::str::FromStr>(&self, field: TextField) -> Option<T> {
        self.text(field).trim().parse().ok()
    }

    pub fn chosen_index(&self, combo: Combo) -> usize {
        self.choices.get(&combo).copied().unwrap_or(combo.default_index())
    }

    pub fn chosen(&self, combo: Combo) -> &'static str {
        combo.values().get(self.chosen_index(combo)).copied().unwrap_or("")
    }
}

/// A node key from a switch id: lower case, words joined by dashes.
pub fn slug(id: &str) -> String {
    id.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect()
}

pub fn row(key: &str, children: Vec<Element<Msg>>) -> Element<Msg> {
    Element::container(key.to_owned())
        .layout(LayoutStyle {
            gap: 5.0,
            align_items: Align::Center,
            size: Size {
                width: Dimension::Auto,
                height: Dimension::Px(ITEM),
            },
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .with_children(children)
}

const DOT_CELL: f32 = 10.0;
const DOT_SIZE: f32 = 8.0;
const DOT_X: f32 = 1.0;
const DOT_GAP: f32 = 5.0;
/// The room the dot of a row takes, used or not.
pub const DOT_GUTTER: f32 = DOT_CELL + DOT_GAP;
const CATEGORY_DOT_FROM_RIGHT: f32 = 15.0;
pub const LABEL_WIDTH: f32 = 108.0;

/// The orange dot that says a setting differs from the saved preset.
pub fn dot(key: &str) -> Element<Msg> {
    Element::container(format!("{key}-dot"))
        .layout(LayoutStyle {
            size: Size {
                width: Dimension::Px(DOT_SIZE),
                height: Dimension::Px(DOT_SIZE),
            },
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .style(style(Some(tokens::UNSAVED), None, Some(radius::FULL)))
}

/// The row with the cell of its change dot before it, empty when nothing changed, as Krokiet's `ChangeDot`.
pub fn dotted(key: &str, changed: bool, content: Element<Msg>) -> Element<Msg> {
    let cell = Element::container(format!("{key}-dot-cell"))
        .layout(LayoutStyle {
            size: Size {
                width: Dimension::Px(DOT_CELL),
                height: Dimension::Auto,
            },
            padding: Edges {
                left: DOT_X,
                ..Edges::all(0.0)
            },
            align_items: Align::Center,
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .with_children(changed.then(|| dot(key)));
    Element::container(format!("{key}-dotted"))
        .layout(LayoutStyle {
            gap: DOT_GAP,
            size: Size {
                width: Dimension::Auto,
                height: Dimension::Auto,
            },
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .child(cell)
        .child(
            Element::container(format!("{key}-dotted-content"))
                .layout(LayoutStyle {
                    grow: 1.0,
                    basis: Dimension::Px(0.0),
                    direction: FlexDirection::Column,
                    ..LayoutStyle::default()
                })
                .child(content),
        )
}

/// A label that is at least as wide as Krokiet's label column.
pub fn label_cell(key: &str, content: &str, width: f32) -> Element<Msg> {
    Element::container(format!("{key}-cell"))
        .layout(LayoutStyle {
            min_size: Size {
                width: Dimension::Px(width),
                height: Dimension::Auto,
            },
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .child(text(key.to_owned(), content, typography::BODY, color::ON_SURFACE))
}

pub fn toggle_row(state: &SettingsState, switch: Switch, enabled: bool) -> Element<Msg> {
    let changed = state.switch_changed(switch);
    let key = format!("setting-{}", slug(&switch.path()));
    dotted(&key, changed, plain_toggle_row(state, switch, enabled))
}

fn plain_toggle_row(state: &SettingsState, switch: Switch, enabled: bool) -> Element<Msg> {
    let key = format!("setting-{}", slug(&switch.path()));
    let label_text = switch.label();
    let mut check = checkbox(
        &format!("{key}-box"),
        label_text,
        state.is_on(switch),
        Msg::Switch(switch),
    );
    if !enabled {
        check = check.style(Style {
            effects: Effects {
                opacity: Some(40),
                ..Effects::default()
            }
            .into(),
            ..style(Some(color::ACCENT), None, Some(radius::SM))
        });
    }
    let label = text(
        format!("{key}-label"),
        label_text,
        typography::BODY,
        if enabled {
            color::ON_SURFACE
        } else {
            color::ON_SURFACE_MUTED
        },
    );
    row(&key, vec![check, label]).layout(LayoutStyle {
        gap: 12.0,
        align_items: Align::Center,
        size: Size {
            width: Dimension::Auto,
            height: Dimension::Px(ITEM),
        },
        shrink: 0.0,
        ..LayoutStyle::default()
    })
}

pub fn hint(key: &str, content: &str) -> Element<Msg> {
    text(key, content, tokens::SMALL, tokens::HINT)
}

fn general(state: &SettingsState, cx: &ViewCx) -> Vec<Element<Msg>> {
    let mut rows = vec![settings_sections::header("settings-header", "Global Settings")];
    rows.extend(crate::presets::rows(state, cx));
    rows.push(dotted(
        "language",
        false,
        row(
            "language-row",
            vec![
                label_cell("language-label", "Language", LABEL_WIDTH),
                combo_box(state, "language", Combo::Language),
            ],
        ),
    ));
    rows.push(toggle_row(state, Switch::General(General::DarkTheme), true));
    rows
}

fn layout(state: &SettingsState) -> Vec<Element<Msg>> {
    vec![
        settings_sections::header("layout-header", "Window Layout"),
        toggle_row(state, Switch::General(General::ShowOnlyIcons), true),
        toggle_row(state, Switch::General(General::LoadWindowSize), true),
        toggle_row(state, Switch::General(General::LoadTabSizes), true),
        toggle_row(state, Switch::General(General::FillColumnWidths), true),
        toggle_row(state, Switch::General(General::ManualScale), true),
        hint(
            "scale-hint",
            "When manual scale is enabled, this allows you to choose a custom scale factor, but completely disables \
             automatic scaling based on the monitor's DPI.",
        ),
        row(
            "scale-row",
            vec![
                text("scale-label", "Application scale", typography::BODY, color::ON_SURFACE),
                slider("scale", "Application scale", state.scale, (0.5, 3.0), Msg::Scale),
                text(
                    "scale-value",
                    format!("{}", state.scale),
                    typography::BODY,
                    color::ON_SURFACE,
                ),
            ],
        ),
    ]
}

const SOUND_HINT: &str = "Needs canberra-gtk-play, paplay or pw-play; the checkbox is disabled when none is installed";
const SOUND_PLAYERS: [&str; 3] = ["canberra-gtk-play", "paplay", "pw-play"];

fn sound_player_available() -> bool {
    static AVAILABLE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *AVAILABLE.get_or_init(|| {
        cfg!(feature = "mock")
            || std::env::var_os("PATH").is_some_and(|path| {
                std::env::split_paths(&path).any(|dir| SOUND_PLAYERS.iter().any(|player| dir.join(player).is_file()))
            })
    })
}

fn notifications(state: &SettingsState) -> Vec<Element<Msg>> {
    vec![
        settings_sections::header("notifications-header", "Notifications"),
        toggle_row(state, Switch::General(General::PlaySound), sound_player_available()),
        hint("sound-hint", SOUND_HINT),
        toggle_row(state, Switch::General(General::ShowNotification), true),
        hint(
            "notification-hint",
            "Uses notify-send; nothing is shown when the program is missing. Only scans of the real source notify.",
        ),
    ]
}

const MARKER_LEFT: f32 = 12.0;

fn unsaved_marker() -> Element<Msg> {
    Element::container("settings-unsaved-slot")
        .layout(LayoutStyle {
            position: Position::Absolute,
            inset: Edges {
                top: Some(0.0),
                bottom: Some(0.0),
                left: Some(MARKER_LEFT),
                right: None,
            },
            align_items: Align::Center,
            ..LayoutStyle::default()
        })
        .child(dot("settings-unsaved"))
}

/// The settings in a dialog as large as the window allows: a title, the sections and an OK button.
pub fn popup(app: &crate::Krokiet, cx: &ViewCx) -> Element<Msg> {
    let title_bar = Element::container("settings-title")
        .layout(LayoutStyle {
            size: Size {
                width: Dimension::Auto,
                height: Dimension::Px(POPUP_TITLE_HEIGHT),
            },
            align_items: Align::Center,
            justify: Justify::Center,
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .style(style(Some(tokens::DIALOG_TITLE), None, None))
        .with_children(app.settings.is_dirty().then(unsaved_marker))
        .child(text("settings-title-text", "Settings", tokens::BOLD, color::ON_SURFACE))
        .child(crate::confirm::close_in_title("settings-close"));
    let body = Element::container("settings-popup-body")
        .layout(LayoutStyle {
            direction: FlexDirection::Column,
            grow: 1.0,
            padding: Edges {
                top: POPUP_PADDING,
                right: POPUP_PADDING + POPUP_SIDE_EXTRA,
                bottom: POPUP_PADDING + POPUP_SIDE_EXTRA,
                left: POPUP_PADDING + POPUP_SIDE_EXTRA,
            },
            size: Size {
                width: Dimension::Auto,
                height: Dimension::Px(0.0),
            },
            ..LayoutStyle::default()
        })
        .style(style(Some(tokens::DIALOG_BODY), None, None))
        .child(view(app, cx));
    let footer = Element::container("settings-popup-footer")
        .layout(LayoutStyle {
            align_items: Align::Center,
            padding: Edges::symmetric(0.0, POPUP_PADDING),
            size: Size {
                width: Dimension::Auto,
                height: Dimension::Px(BUTTON_HEIGHT + 22.0),
            },
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .style(style(Some(tokens::DIALOG_FOOTER), None, None))
        .child(accent_button("settings-ok", "OK", Msg::ClosePopup));
    let dialog = Element::new("settings-popup", Role::Dialog)
        .named("Settings")
        .layout(LayoutStyle {
            direction: FlexDirection::Column,
            size: Size {
                width: Dimension::Percent(100.0),
                height: Dimension::Percent(100.0),
            },
            max_size: Size {
                width: Dimension::Px(POPUP_MAX.0),
                height: Dimension::Px(POPUP_MAX.1),
            },
            overflow_x: Overflow::Clip,
            overflow_y: Overflow::Clip,
            ..LayoutStyle::default()
        })
        .style(
            style(Some(tokens::DIALOG_BODY), Some(tokens::DIALOG_BORDER), Some(radius::LG))
                .border_width(crate::confirm::DIALOG_BORDER_WIDTH),
        )
        .on_key(|key, _| (key == Key::Escape).then_some(Msg::ClosePopup))
        .child(title_bar)
        .child(body)
        .child(footer)
        .child(crate::confirm::border_overlay("settings-popup"));
    Element::container("settings-scrim")
        .layer(Layer::Modal)
        .layout(LayoutStyle {
            position: Position::Absolute,
            inset: Edges {
                top: Some(0.0),
                right: Some(0.0),
                bottom: Some(0.0),
                left: Some(0.0),
            },
            padding: Edges::all(POPUP_MARGIN),
            align_items: Align::Center,
            justify: Justify::Center,
            ..LayoutStyle::default()
        })
        .style(style(Some(tokens::BACKDROP), None, None))
        .child(dialog)
}

fn view(app: &crate::Krokiet, cx: &ViewCx) -> Element<Msg> {
    let state = &app.settings;
    let tabs = Section::ALL
        .iter()
        .map(|&section| category(section, section == state.section, state.section_changed(section)));
    let rows = match state.section {
        Section::General => general(state, cx),
        Section::Layout => layout(state),
        Section::Notifications => notifications(state),
        Section::Search => crate::settings_search::search(app, cx),
        Section::Selection => settings_sections::selection(state),
        Section::Tools => settings_sections::tools(cx, state),
        Section::Thumbnails => settings_sections::thumbnails(cx, state),
        Section::Cache => settings_sections::cache(state),
    };
    let content = Element::container("settings-content")
        .layout(LayoutStyle {
            direction: FlexDirection::Column,
            gap: 5.0,
            grow: 1.0,
            size: Size {
                width: Dimension::Px(0.0),
                height: Dimension::Auto,
            },
            padding: Edges {
                top: 0.0,
                right: 15.0,
                bottom: 10.0,
                left: 0.0,
            },
            overflow_y: Overflow::Scroll,
            ..LayoutStyle::default()
        })
        .with_children(rows);
    let footer = PresetAction::ALL.map(|action| {
        let name = action.label();
        dialog_button(
            &format!("preset-{}", name.to_lowercase()),
            None,
            name,
            true,
            Msg::Preset(action),
        )
        .layout(LayoutStyle {
            grow: 1.0,
            basis: Dimension::Px(0.0),
            size: Size {
                width: Dimension::Auto,
                height: Dimension::Px(32.0),
            },
            align_items: Align::Center,
            justify: Justify::Center,
            ..LayoutStyle::default()
        })
    });
    let list = Element::new("settings-sections", Role::TabList)
        .named("Sections")
        .layout(LayoutStyle {
            direction: FlexDirection::Column,
            gap: 2.0,
            size: Size {
                width: Dimension::Px(CATEGORY_WIDTH),
                height: Dimension::Auto,
            },
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .with_children(tabs);
    let divider = Element::container("settings-divider")
        .layout(LayoutStyle {
            size: Size {
                width: Dimension::Px(1.0),
                height: Dimension::Auto,
            },
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .style(style(Some(tokens::TABLE_DIVIDER), None, None));
    let body = Element::container("settings-body")
        .layout(LayoutStyle {
            gap: 12.0,
            grow: 1.0,
            size: Size {
                width: Dimension::Auto,
                height: Dimension::Px(0.0),
            },
            ..LayoutStyle::default()
        })
        .child(list)
        .child(divider)
        .child(content);
    Element::container("settings-view")
        .layout(LayoutStyle {
            direction: FlexDirection::Column,
            grow: 1.0,
            gap: 8.0,
            ..LayoutStyle::default()
        })
        .child(body)
        .child(
            Element::container("settings-footer")
                .layout(LayoutStyle {
                    gap: 5.0,
                    shrink: 0.0,
                    ..LayoutStyle::default()
                })
                .with_children(footer),
        )
}

fn category(section: Section, selected: bool, changed: bool) -> Element<Msg> {
    let name = section.as_str();
    let key = format!("section-{}", slug(name));
    Element::new(key.clone(), Role::Tab)
        .named(name)
        .state(State {
            selected,
            ..State::default()
        })
        .layout(LayoutStyle {
            align_items: Align::Center,
            padding: Edges::symmetric(0.0, 10.0),
            size: Size {
                width: Dimension::Auto,
                height: Dimension::Px(ITEM),
            },
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .style(style(
            Some(if selected { tokens::TAB_MARKER } else { tokens::TAB_ITEM }),
            None,
            Some(radius::SM),
        ))
        .cursor(Cursor::Pointer)
        .on_press(Msg::Section(section))
        .child(text(
            format!("{key}-label"),
            name,
            if selected { tokens::BOLD } else { typography::BODY },
            color::ON_SURFACE,
        ))
        .with_children(changed.then(|| {
            Element::container(format!("{key}-dot-slot"))
                .layout(LayoutStyle {
                    position: Position::Absolute,
                    inset: Edges {
                        top: Some(0.0),
                        bottom: Some(0.0),
                        right: Some(CATEGORY_DOT_FROM_RIGHT - DOT_SIZE),
                        left: None,
                    },
                    align_items: Align::Center,
                    ..LayoutStyle::default()
                })
                .child(dot(&key))
        }))
}
