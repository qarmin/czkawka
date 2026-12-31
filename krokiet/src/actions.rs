//! The row of buttons under the list: scan, then what can be done with the results (enabled once there are results,
//! the destructive ones once something is checked), and on the right the two toggles of the bottom panel.

use zelazo::{
    app::{Element, ViewCx},
    ir::{
        Align, Cursor, Dimension, Justify, LayoutStyle, Overflow, Role, Size, State,
        tokens::{color, radius},
    },
};

use crate::{
    Bottom, Krokiet, Msg, Popup, Screen,
    data::Tool,
    options::{General, Switch},
    popups,
    selection::SelectMode,
    widgets::{
        controls::{BUTTON_HEIGHT, button, fixed, style, tinted},
        icons::{Icon, Tint},
        tokens,
    },
};

const TOGGLE_WIDTH: f32 = 40.0;

zelazo::ir::named_enum! {
    /// What the buttons after Scan do with the results; the name is the button's label.
    pub enum Action: "action" {
        Select => "Select",
        Move => "Move",
        Delete => "Delete",
        Trash => "Trash",
        Save => "Save",
        Sort => "Sort",
        Rename => "Rename",
        Optimize => "Optimize",
        Clean => "Clean",
        Repair => "Repair",
        FindReferences => "Find references",
        Compare => "Compare",
        Hardlink => "Hardlink",
        Softlink => "Softlink",
    }
}

impl Action {
    /// The buttons `tool` shows, in Krokiet's order: the common ones, then the tool's own.
    pub fn offered(tool: Tool, results: bool) -> Vec<Self> {
        if tool == Tool::FileSearch {
            return vec![Self::Select, Self::Delete, Self::Trash];
        }
        let mut actions = vec![
            Self::Select,
            Self::Move,
            Self::Delete,
            Self::Trash,
            Self::Save,
            Self::Sort,
        ];
        match tool {
            Tool::BadExtensions | Tool::BadNames => actions.push(Self::Rename),
            Tool::VideoOptimizer => actions.push(Self::Optimize),
            Tool::ExifRemover => actions.push(Self::Clean),
            Tool::BrokenFiles => actions.extend([Self::Repair, Self::FindReferences]),
            Tool::SimilarImages if results => actions.push(Self::Compare),
            _ => {}
        }
        if tool.has_groups() {
            actions.extend([Self::Hardlink, Self::Softlink]);
        }
        actions
    }

    pub fn key(self) -> &'static str {
        match self {
            Self::Select => "select",
            Self::Move => "move",
            Self::Delete => "delete",
            Self::Trash => "trash",
            Self::Save => "save",
            Self::Sort => "sort",
            Self::Rename => "rename",
            Self::Optimize => "optimize",
            Self::Clean => "clean",
            Self::Repair => "repair",
            Self::FindReferences => "find-references",
            Self::Compare => "compare",
            Self::Hardlink => "hardlink",
            Self::Softlink => "softlink",
        }
    }

    pub fn icon(self) -> Icon {
        match self {
            Self::Select => Icon::Select,
            Self::Move => Icon::Move,
            Self::Delete => Icon::Delete,
            Self::Trash => Icon::Trash,
            Self::Save => Icon::Save,
            Self::Sort => Icon::Sort,
            Self::Rename => Icon::Rename,
            Self::Optimize => Icon::Optimize,
            Self::Clean => Icon::Clean,
            Self::Repair => Icon::Repair,
            Self::FindReferences => Icon::VideoSearch,
            Self::Compare => Icon::Compare,
            Self::Hardlink => Icon::Hardlink,
            Self::Softlink => Icon::Symlink,
        }
    }

    /// Whether the button waits for a checked result, as the ones that change files do.
    /// Whether the button works without results: it only reads folders of its own.
    const fn is_standalone(self) -> bool {
        matches!(self, Self::FindReferences)
    }

    fn needs_checked(self) -> bool {
        !matches!(self, Self::Select | Self::Save | Self::Sort | Self::Compare)
    }

    fn msg(self) -> Msg {
        match self {
            Self::Select => Msg::Open(Popup::Select),
            Self::Sort => Msg::Open(Popup::Sort),
            Self::Delete => Msg::Open(Popup::Delete),
            Self::Trash => Msg::Open(Popup::Trash),
            Self::Move => Msg::Open(Popup::Move),
            Self::Save => Msg::Open(Popup::Save),
            Self::Hardlink => Msg::Open(Popup::Hardlink),
            Self::Softlink => Msg::Open(Popup::Softlink),
            Self::Rename => Msg::Open(Popup::Rename),
            Self::Clean => Msg::Open(Popup::Clean),
            Self::Repair => Msg::Open(Popup::Repair),
            Self::FindReferences => Msg::Open(Popup::References),
            Self::Optimize => Msg::Open(Popup::Optimize),
            Self::Compare => Msg::Compare(crate::compare::CompareMsg::Open),
        }
    }
}

fn toggle(key: &str, icon: Icon, name: &str, on: bool, bottom: Bottom) -> Element<Msg> {
    let (fill, tint) = if on {
        (color::ACCENT, Tint::OnAccent)
    } else {
        (tokens::BUTTON, Tint::Plain)
    };
    Element::new(key, Role::Button)
        .named(name)
        .state(State {
            selected: on,
            ..State::default()
        })
        .layout(LayoutStyle {
            size: fixed(TOGGLE_WIDTH, BUTTON_HEIGHT),
            align_items: Align::Center,
            justify: Justify::Center,
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .style(style(Some(fill), Some(tokens::BUTTON_BORDER), Some(radius::SM)))
        .cursor(Cursor::Pointer)
        .on_press(Msg::Bottom(bottom))
        .child(tinted(format!("{key}-icon"), icon, tint, 20.0))
}

/// The two toggles of the bottom panel, alone on the about screen.
pub fn visibility(app: &Krokiet) -> Element<Msg> {
    Element::container("panel-toggles")
        .layout(LayoutStyle {
            size: Size {
                width: Dimension::Auto,
                height: Dimension::Px(BUTTON_HEIGHT),
            },
            justify: Justify::End,
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .child(toggle(
            "show-directories",
            Icon::Dir,
            "Directories",
            app.bottom == Bottom::Directories,
            Bottom::Directories,
        ))
        .child(toggle(
            "show-messages",
            Icon::Info,
            "Messages",
            app.bottom == Bottom::Messages,
            Bottom::Messages,
        ))
}

pub fn view(app: &Krokiet, cx: &ViewCx) -> Element<Msg> {
    let on_tool = matches!(app.screen, Screen::Tool(_));
    let busy = app.scanning().is_some() || app.action.is_some();
    let results = !app.rows().is_empty() && !busy;
    let checked = app.checked() > 0;
    let tool = app.tool;
    let only_icons = app.settings.is_on(Switch::General(General::ShowOnlyIcons));
    let label = |text: &'static str| if only_icons { "" } else { text };
    let hinted = |key: &str, text: &str, element: Element<Msg>| {
        if only_icons {
            zelazo::widgets::with_tooltip(cx, key, element, crate::widgets::i18n::tr(text))
        } else {
            element
        }
    };
    let mut buttons = Vec::new();
    if on_tool {
        let primary = match (app.scanning(), app.action.as_ref()) {
            (Some(progress), _) => button(
                "stop",
                Some(Icon::Stop),
                label("Stop"),
                !progress.stop_requested,
                Msg::Stop,
            ),
            (None, Some(run)) => button("stop", Some(Icon::Stop), label("Stop"), !run.stopped(), Msg::Stop),
            (None, None) => button("scan", Some(Icon::Search), label("Scan"), true, Msg::Scan),
        };
        let (primary_key, primary_text) = if app.scanning().is_none() && app.action.is_none() {
            ("scan", "Scan")
        } else {
            ("stop", "Stop")
        };
        buttons.push(hinted(primary_key, primary_text, primary));
        buttons.push(Element::container("scan-gap").layout(LayoutStyle {
            size: fixed(5.0, BUTTON_HEIGHT),
            shrink: 0.0,
            ..LayoutStyle::default()
        }));
        for action in Action::offered(app.tool, results) {
            let enabled =
                action.is_standalone() && app.action.is_none() || results && (!action.needs_checked() || checked);
            let mut element = button(
                action.key(),
                Some(action.icon()),
                label(action.as_str()),
                enabled,
                action.msg(),
            );
            // A menu hangs from its button, so it opens above it wherever the button is.
            match (action, app.popup) {
                (Action::Select, Some(Popup::Select)) => {
                    element = element.child(popups::select_menu(
                        cx,
                        &SelectMode::offered(tool, |selector, pick| {
                            app.settings.is_on(crate::options::Switch::Select(selector, pick))
                        }),
                    ));
                }
                (Action::Sort, Some(Popup::Sort)) => element = element.child(popups::sort_menu(cx)),
                _ => {}
            }
            buttons.push(hinted(action.key(), action.as_str(), element));
        }
    }
    Element::container("actions")
        .layout(LayoutStyle {
            gap: 4.0,
            size: Size {
                width: Dimension::Auto,
                height: Dimension::Px(BUTTON_HEIGHT),
            },
            overflow_x: Overflow::Scroll,
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .with_children(buttons)
        .child(Element::container("actions-spacer").layout(LayoutStyle {
            grow: 1.0,
            ..LayoutStyle::default()
        }))
        .child(visibility(app))
}
