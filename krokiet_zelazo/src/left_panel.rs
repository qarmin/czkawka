//! The column on the left: the logo (about), the list of tools with a bar at the chosen one, the settings buttons,
//! and the arrow that folds the column away.

use krokiet_zelazo_widgets::{
    controls::{absolute, fixed, framed_icon_button, help_icon, style, text_line, tinted_mask},
    icons::{Icon, Tint, source},
    tokens,
};
use zelazo::{
    app::Element,
    ir::{
        Align, Cursor, Dimension, Edges, Effects, FlexDirection, Justify, LayoutStyle, Overflow, Role, Size, State,
        Style, Token,
        tokens::{color, radius, typography},
    },
};

use crate::{Krokiet, Msg, Screen, data::Tool, scan::Stage};

/// The widest tool name and room around it, as Krokiet measures it.
pub const WIDTH: f32 = 148.0;
const ITEM: f32 = 26.0;
const ICON: f32 = 14.0;
const ITEM_PAD_LEFT: f32 = 10.0;
const ITEM_PAD_RIGHT: f32 = 8.0;
const PROGRESS_INSET: f32 = 8.0;
const SPACING: f32 = 4.0;
const SEGMENT_GAP: f32 = 2.0;
const INDETERMINATE_SHARE: f32 = 0.4;
const LOGO: f32 = 50.0;
const LOGO_AREA: f32 = 60.0;
const SETTINGS_BUTTON: f32 = 26.0;
const TOGGLE: f32 = 26.0;

fn centered(layout: LayoutStyle) -> LayoutStyle {
    LayoutStyle {
        align_items: Align::Center,
        justify: Justify::Center,
        ..layout
    }
}

fn toggle(collapsed: bool) -> Element<Msg> {
    let points = if collapsed {
        vec![[10.0, 8.0], [16.0, 13.0], [10.0, 18.0]]
    } else {
        vec![[16.0, 8.0], [10.0, 13.0], [16.0, 18.0]]
    };
    Element::new("left-toggle", Role::Button)
        .named(if collapsed { "Show tools" } else { "Hide tools" })
        .layout(absolute(0.0, 0.0, TOGGLE, TOGGLE))
        .style(style(Some(tokens::TAB_ITEM), None, Some(radius::SM)))
        .cursor(Cursor::Pointer)
        .on_press(Msg::ToggleLeftPanel)
        .child(
            Element::polyline("left-toggle-arrow", points, 1.5)
                .layout(absolute(0.0, 0.0, TOGGLE, TOGGLE))
                .style(Style {
                    foreground: Some(Token::new(color::ON_SURFACE)),
                    effects: Effects {
                        opacity: Some(40),
                        ..Effects::default()
                    }
                    .into(),
                    ..Style::default()
                }),
        )
}

fn tool_icon(tool: Tool) -> Icon {
    match tool {
        Tool::DuplicateFiles => Icon::ToolDuplicates,
        Tool::EmptyFolders => Icon::ToolEmptyFolders,
        Tool::BigFiles => Icon::ToolBigFiles,
        Tool::EmptyFiles => Icon::ToolEmptyFiles,
        Tool::TemporaryFiles => Icon::ToolTemporaryFiles,
        Tool::SimilarImages => Icon::TypeImage,
        Tool::SimilarVideos => Icon::TypeVideo,
        Tool::MusicDuplicates => Icon::TypeAudio,
        Tool::InvalidSymlinks => Icon::ToolInvalidSymlinks,
        Tool::BrokenFiles => Icon::ToolBrokenFiles,
        Tool::BadExtensions => Icon::Extensions,
        Tool::ExifRemover => Icon::ToolExifRemover,
        Tool::VideoOptimizer => Icon::ToolVideoOptimizer,
        Tool::DiskUsage => Icon::ToolDiskUsage,
        Tool::BadNames | Tool::FileSearch => Icon::ToolBadNames,
    }
}

/// One segment per stage: finished ones full, the running one filled by its own progress (or a bar sliding through it
/// while its size is unknown), later ones dim.
fn progress_line(key: &str, stage: &Stage, (width, height): (f32, f32)) -> Element<Msg> {
    let count = stage.count.max(1);
    let total = width - 2.0 * PROGRESS_INSET;
    let segment = (total - (count - 1) as f32 * SEGMENT_GAP) / count as f32;
    let mut line =
        Element::container(format!("{key}-progress")).layout(absolute(PROGRESS_INSET, height - 4.0, total, 2.0));
    for at in 0..count {
        let left = at as f32 * (segment + SEGMENT_GAP);
        let (start, end) = match at.cmp(&stage.index) {
            std::cmp::Ordering::Less => (0.0, segment),
            std::cmp::Ordering::Equal if stage.indeterminate => {
                let bar = segment * INDETERMINATE_SHARE;
                let x = (segment + bar) * stage.slide - bar;
                (x.max(0.0), (x + bar).min(segment))
            }
            std::cmp::Ordering::Equal => (
                0.0,
                segment * stage.current_percent.unwrap_or(0).min(100) as f32 / 100.0,
            ),
            std::cmp::Ordering::Greater => (0.0, 0.0),
        };
        line = line
            .child(
                Element::container(format!("{key}-segment-{at}"))
                    .layout(absolute(left, 0.0, segment, 2.0))
                    .style(style(
                        Some(tokens::PROGRESS_RAIL),
                        None,
                        Some(tokens::PROGRESS_LINE_RADIUS),
                    )),
            )
            .child(
                Element::container(format!("{key}-fill-{at}"))
                    .layout(absolute(left + start, 0.0, (end - start).max(0.0), 2.0))
                    .style(style(Some(color::ACCENT), None, Some(tokens::PROGRESS_LINE_RADIUS))),
            );
    }
    line
}

fn tool_item(app: &Krokiet, tool: Tool, chosen: bool) -> Element<Msg> {
    let done = !chosen && app.unseen.contains(&tool);
    let has_results = match tool {
        Tool::DiskUsage => app.disk.tree.is_some(),
        _ => app.results.get(&tool).is_some_and(|rows| !rows.is_empty()),
    };
    tool_tab(
        &format!("tool-{}", tool.key()),
        tool,
        (chosen, done, has_results),
        app.scans.get(&tool).map(|progress| &progress.stage),
    )
}

/// A tool of the list on the left: `look` is whether it is chosen, finished and unseen, and has results.
pub fn tool_tab(key: &str, tool: Tool, flags: (bool, bool, bool), stage: Option<&Stage>) -> Element<Msg> {
    tool_tab_sized(key, tool, flags, stage, (WIDTH, ITEM))
}

pub fn tool_tab_sized(
    key: &str,
    tool: Tool,
    (chosen, done, has_results): (bool, bool, bool),
    stage: Option<&Stage>,
    size: (f32, f32),
) -> Element<Msg> {
    let tint = if done || has_results {
        Tint::Done
    } else if chosen {
        Tint::Plain
    } else {
        Tint::Muted
    };
    let (fill, border) = if chosen {
        (Some(tokens::TAB_MARKER), None)
    } else if done {
        (Some(tokens::TAB_DONE_BACKGROUND), Some(tokens::TAB_DONE_BORDER))
    } else {
        (Some(tokens::TAB_ITEM), None)
    };
    let mut item = Element::new(key.to_owned(), Role::Tab)
        .named(tool.name())
        .state(State {
            selected: chosen,
            ..State::default()
        })
        .layout(LayoutStyle {
            direction: FlexDirection::Row,
            size: fixed(size.0, size.1),
            align_items: Align::Center,
            gap: 6.0,
            padding: Edges {
                left: ITEM_PAD_LEFT,
                right: ITEM_PAD_RIGHT,
                ..Edges::all(0.0)
            },
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .style(style(fill, border, Some(radius::SM)))
        .cursor(Cursor::Pointer)
        .on_press(Msg::Show(Screen::Tool(tool)))
        .child(tinted_mask(format!("{key}-icon"), tool_icon(tool), tint, ICON))
        .child(text_line(
            format!("{key}-label"),
            tool.name(),
            if chosen { tokens::BOLD } else { typography::BODY },
            color::ON_SURFACE,
        ));
    if let Some(stage) = stage {
        item = item.child(progress_line(key, stage, size));
    }
    item
}

pub fn view(app: &Krokiet) -> Element<Msg> {
    if app.left_collapsed {
        return Element::container("left")
            .layout(LayoutStyle {
                size: fixed(TOGGLE, TOGGLE),
                shrink: 0.0,
                ..LayoutStyle::default()
            })
            .child(toggle(true));
    }
    let chosen = match app.screen {
        Screen::Tool(tool) => Some(tool),
        Screen::About => None,
    };
    let mut header = Element::container("left-header")
        .layout(LayoutStyle {
            size: fixed(WIDTH, LOGO_AREA + SPACING),
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .child(toggle(false));
    if app.screen != Screen::About {
        header = header
            .child(
                help_icon("help", TOGGLE, Msg::Open(crate::Popup::Help)).layout(LayoutStyle {
                    align_items: Align::Center,
                    justify: Justify::Center,
                    ..absolute(0.0, TOGGLE + SPACING, TOGGLE, TOGGLE)
                }),
            )
            .child(
                Element::new("logo", Role::Button)
                    .named("About Krokiet")
                    .layout(absolute((WIDTH - LOGO) / 2.0, (LOGO_AREA - LOGO) / 2.0, LOGO, LOGO))
                    .cursor(Cursor::Pointer)
                    .on_press(Msg::Show(Screen::About))
                    .child(
                        Element::image("logo-image", source(Icon::LogoFlag, LOGO))
                            .layout(absolute(0.0, 0.0, LOGO, LOGO)),
                    ),
            )
            .child(
                framed_icon_button(
                    "settings",
                    Icon::Settings,
                    SETTINGS_BUTTON,
                    Msg::Open(crate::Popup::Settings),
                )
                .layout(centered(absolute(
                    WIDTH - SETTINGS_BUTTON,
                    0.0,
                    SETTINGS_BUTTON,
                    SETTINGS_BUTTON,
                ))),
            );
    }
    if let Screen::Tool(tool) = app.screen
        && crate::tool_options::has_settings(tool)
    {
        header = header.child(
            framed_icon_button(
                "tool-settings",
                Icon::Subsettings,
                SETTINGS_BUTTON,
                Msg::Open(crate::Popup::ToolSettings),
            )
            .layout(centered(absolute(
                WIDTH - SETTINGS_BUTTON,
                SETTINGS_BUTTON + SPACING,
                SETTINGS_BUTTON,
                SETTINGS_BUTTON,
            ))),
        );
    }
    let divider = Element::container("left-divider")
        .layout(LayoutStyle {
            size: fixed(WIDTH, 1.0),
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .style(style(Some(tokens::TABLE_DIVIDER), None, None));
    let tools = Element::new("tools", Role::TabList)
        .named("Tools")
        .layout(LayoutStyle {
            direction: FlexDirection::Column,
            grow: 1.0,
            gap: 0.0,
            padding: Edges {
                top: SPACING,
                right: 0.0,
                bottom: 0.0,
                left: 0.0,
            },
            size: Size {
                width: Dimension::Px(WIDTH),
                height: Dimension::Px(0.0),
            },
            overflow_y: Overflow::Scroll,
            ..LayoutStyle::default()
        })
        .with_children(Tool::ALL.iter().map(|&tool| tool_item(app, tool, chosen == Some(tool))));
    Element::container("left")
        .layout(LayoutStyle {
            direction: FlexDirection::Column,
            size: Size {
                width: Dimension::Px(WIDTH),
                height: Dimension::Auto,
            },
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .child(header)
        .child(divider)
        .child(tools)
}
