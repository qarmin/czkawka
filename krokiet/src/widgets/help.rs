//! Krokiet's help popup: sections on the left (the tools folded into one group), the tabs of
//! the chosen section as buttons, and its text in blocks: headings, paragraphs, bullets, questions with answers.

use zelazo::{
    app::{Element, Key},
    ir::{
        Align, Cursor, Dimension, Edges, FlexDirection, Justify, Layer, LayoutStyle, Overflow, Position, Role, Size,
        State, Style, Token,
        tokens::{color, radius, typography},
    },
};

use crate::widgets::{
    controls::{BUTTON_HEIGHT, accent_button, button, fixed, style, text},
    tokens,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Block {
    Heading(&'static str),
    Paragraph(&'static str),
    Bullet(&'static str),
    Question(&'static str),
    Answer(&'static str),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tab {
    pub title: &'static str,
    pub blocks: &'static [Block],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Section {
    pub title: &'static str,
    /// Tool sections sit together under the Tools group.
    pub is_tool: bool,
    pub tabs: &'static [Tab],
}

/// Which section and tab are shown, and whether the Tools group is unfolded.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HelpState {
    pub section: usize,
    pub tab: usize,
    pub tools_expanded: bool,
}

impl HelpState {
    /// Opened on `section`, with the Tools group unfolded when it is a tool's.
    pub fn at(sections: &[Section], section: usize) -> Self {
        Self {
            section,
            tab: 0,
            tools_expanded: sections.get(section).is_some_and(|found| found.is_tool),
        }
    }
}

/// What the popup's presses become in the application.
pub struct HelpMsgs<Msg> {
    pub section: fn(usize) -> Msg,
    pub tab: fn(usize) -> Msg,
    pub toggle_tools: Msg,
    pub close: Msg,
}

const WIDTH: f32 = 820.0;
const HEIGHT: f32 = 560.0;
const LIST: f32 = 210.0;
const DIALOG_BORDER_WIDTH: f32 = 2.0;

fn list_item<Msg: Clone + 'static>(key: &str, label: &str, selected: bool, indent: f32, msg: Msg) -> Element<Msg> {
    let typography = if selected { tokens::BOLD } else { tokens::TAB };
    Element::new(key, Role::ListItem)
        .named(label.to_owned())
        .state(State {
            selected,
            ..State::default()
        })
        .layout(LayoutStyle {
            size: Size {
                width: Dimension::Auto,
                height: Dimension::Auto,
            },
            min_size: Size {
                width: Dimension::Auto,
                height: Dimension::Px(30.0),
            },
            align_items: Align::Center,
            padding: Edges {
                left: 8.0 + indent,
                right: 8.0,
                top: 4.0,
                bottom: 4.0,
            },
            overflow_x: Overflow::Clip,
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .style(style(
            Some(if selected { tokens::TAB_MARKER } else { tokens::TAB_ITEM }),
            None,
            Some(radius::SM),
        ))
        .cursor(Cursor::Pointer)
        .on_press(msg)
        .child(text(format!("{key}-label"), label, typography, color::ON_SURFACE))
}

fn tools_header<Msg: Clone + 'static>(expanded: bool, msg: Msg) -> Element<Msg> {
    let points = if expanded {
        vec![[0.0, 2.0], [4.0, 6.0], [8.0, 2.0]]
    } else {
        vec![[2.0, 0.0], [6.0, 4.0], [2.0, 8.0]]
    };
    Element::new("help-tools", Role::Button)
        .named("Tools")
        .state(State {
            expanded: Some(expanded),
            ..State::default()
        })
        .layout(LayoutStyle {
            size: Size {
                width: Dimension::Auto,
                height: Dimension::Px(28.0),
            },
            align_items: Align::Center,
            gap: 8.0,
            padding: Edges::symmetric(0.0, 8.0),
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .style(style(Some(tokens::TAB_ITEM), None, Some(radius::SM)))
        .cursor(Cursor::Pointer)
        .on_press(msg)
        .child(
            Element::polyline("help-tools-chevron", points, 1.5)
                .layout(LayoutStyle {
                    size: fixed(8.0, 8.0),
                    shrink: 0.0,
                    ..LayoutStyle::default()
                })
                .style(Style {
                    foreground: Some(Token::new(color::ON_SURFACE)),
                    ..Style::default()
                }),
        )
        .child(text("help-tools-label", "Tools", tokens::BOLD, color::ON_SURFACE))
}

/// Where Krokiet's heading sits against its text, measured on its screenshot.
const HEADING_TOP: f32 = 2.0;
const HEADING_BOTTOM: f32 = 1.0;

fn block<Msg>(key: &str, block: Block) -> Element<Msg> {
    let (content, typography, muted, indent, top, bar) = match block {
        Block::Heading(content) => (content, tokens::HEADING, false, 0.0, HEADING_TOP, false),
        Block::Paragraph(content) => (content, tokens::WRAPPED, false, 0.0, 0.0, false),
        Block::Bullet(content) => (content, tokens::WRAPPED, false, 10.0, 0.0, false),
        Block::Question(content) => (content, tokens::BOLD, false, 0.0, 8.0, false),
        Block::Answer(content) => (content, tokens::WRAPPED, true, 14.0, 0.0, true),
    };
    let mut row = Element::container(key).layout(LayoutStyle {
        gap: 8.0,
        padding: Edges {
            left: indent,
            right: 0.0,
            top,
            bottom: if matches!(block, Block::Heading(_)) {
                HEADING_BOTTOM
            } else {
                0.0
            },
        },
        shrink: 0.0,
        ..LayoutStyle::default()
    });
    if bar {
        row = row.child(
            Element::container(format!("{key}-bar"))
                .layout(LayoutStyle {
                    size: Size {
                        width: Dimension::Px(3.0),
                        height: Dimension::Auto,
                    },
                    shrink: 0.0,
                    ..LayoutStyle::default()
                })
                .style(style(Some(tokens::HELP_BORDER), None, Some(radius::SM))),
        );
    }
    if matches!(block, Block::Bullet(_)) {
        row = row.child(text(
            format!("{key}-dot"),
            "\u{2022}",
            typography::BODY,
            color::ON_SURFACE,
        ));
    }
    let foreground = if muted {
        color::ON_SURFACE_MUTED
    } else {
        color::ON_SURFACE
    };
    row.child(
        text(format!("{key}-text"), content, typography, foreground).layout(LayoutStyle {
            grow: 1.0,
            basis: Dimension::Px(0.0),
            ..LayoutStyle::default()
        }),
    )
}

/// The popup over the window: `sections` with `state` chosen.
pub fn view<Msg: Clone + Send + Sync + 'static>(
    sections: &[Section],
    state: HelpState,
    msgs: &HelpMsgs<Msg>,
) -> Element<Msg> {
    let section = sections.get(state.section).or_else(|| sections.first());
    let mut list = Vec::new();
    for (index, found) in sections.iter().enumerate() {
        let first_tool = found.is_tool
            && !index
                .checked_sub(1)
                .and_then(|at| sections.get(at))
                .is_some_and(|before| before.is_tool);
        if first_tool {
            list.push(tools_header(state.tools_expanded, msgs.toggle_tools.clone()));
        }
        if !found.is_tool || state.tools_expanded {
            list.push(list_item(
                &format!("help-section-{index}"),
                found.title,
                index == state.section,
                if found.is_tool { 16.0 } else { 0.0 },
                (msgs.section)(index),
            ));
        }
    }
    let tabs = section.map_or(&[][..], |found| found.tabs);
    let tab = tabs.get(state.tab).or_else(|| tabs.first());
    let mut content = Element::container("help-content").layout(LayoutStyle {
        direction: FlexDirection::Column,
        grow: 1.0,
        gap: 8.0,
        padding: Edges::all(10.0),
        size: Size {
            width: Dimension::Px(0.0),
            height: Dimension::Auto,
        },
        ..LayoutStyle::default()
    });
    if tabs.len() > 1 {
        content = content.child(
            Element::new("help-tabs", Role::TabList)
                .named("Help tabs")
                .layout(LayoutStyle {
                    gap: 5.0,
                    shrink: 0.0,
                    ..LayoutStyle::default()
                })
                .with_children(tabs.iter().enumerate().map(|(index, found)| {
                    let key = format!("help-tab-{index}");
                    if index == state.tab {
                        accent_button(&key, found.title, (msgs.tab)(index))
                    } else {
                        button(&key, None, found.title, true, (msgs.tab)(index))
                    }
                })),
        );
    }
    let blocks = tab.map_or(&[][..], |found| found.blocks);
    content = content.child(
        Element::container("help-text")
            .layout(LayoutStyle {
                direction: FlexDirection::Column,
                gap: 6.0,
                grow: 1.0,
                padding: Edges {
                    left: 0.0,
                    right: 12.0,
                    top: 0.0,
                    bottom: 0.0,
                },
                size: Size {
                    width: Dimension::Auto,
                    height: Dimension::Px(0.0),
                },
                overflow_y: Overflow::ScrollHidden,
                ..LayoutStyle::default()
            })
            .with_children(
                blocks
                    .iter()
                    .enumerate()
                    .map(|(index, found)| block(&format!("help-block-{index}"), *found)),
            ),
    );
    let middle = Element::container("help-middle")
        .layout(LayoutStyle {
            grow: 1.0,
            size: Size {
                width: Dimension::Auto,
                height: Dimension::Px(0.0),
            },
            ..LayoutStyle::default()
        })
        .style(style(Some(tokens::DIALOG_BODY), None, None))
        .child(
            Element::new("help-sections", Role::List)
                .named("Help sections")
                .layout(LayoutStyle {
                    direction: FlexDirection::Column,
                    padding: Edges::all(8.0),
                    size: Size {
                        width: Dimension::Px(LIST),
                        height: Dimension::Auto,
                    },
                    shrink: 0.0,
                    overflow_y: Overflow::ScrollHidden,
                    ..LayoutStyle::default()
                })
                .with_children(list),
        )
        .child(
            Element::container("help-divider")
                .layout(LayoutStyle {
                    size: Size {
                        width: Dimension::Px(1.0),
                        height: Dimension::Auto,
                    },
                    shrink: 0.0,
                    ..LayoutStyle::default()
                })
                .style(style(Some(tokens::DIALOG_BORDER), None, None)),
        )
        .child(content);
    let bar = |key: &str, fill: &'static str| {
        Element::container(key.to_owned())
            .layout(LayoutStyle {
                align_items: Align::Center,
                justify: Justify::Center,
                size: Size {
                    width: Dimension::Auto,
                    height: Dimension::Px(36.0),
                },
                shrink: 0.0,
                ..LayoutStyle::default()
            })
            .style(style(Some(fill), None, None))
    };
    let title =
        bar("help-title", tokens::DIALOG_TITLE).child(text("help-title-text", "Help", tokens::BOLD, color::ON_SURFACE));
    let footer = bar("help-footer", tokens::DIALOG_FOOTER)
        .layout(LayoutStyle {
            justify: Justify::End,
            align_items: Align::Center,
            padding: Edges::symmetric(0.0, 10.0),
            size: Size {
                width: Dimension::Auto,
                height: Dimension::Px(BUTTON_HEIGHT + 20.0),
            },
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .child(button("help-cancel", None, "Cancel", true, msgs.close.clone()));
    let escape = msgs.close.clone();
    let dialog = Element::new("help-dialog", Role::Dialog)
        .named("Help")
        .layout(LayoutStyle {
            direction: FlexDirection::Column,
            padding: Edges::all(2.0),
            size: fixed(WIDTH, HEIGHT),
            max_size: Size {
                width: Dimension::Percent(96.0),
                height: Dimension::Percent(94.0),
            },
            overflow_x: Overflow::Clip,
            overflow_y: Overflow::Clip,
            ..LayoutStyle::default()
        })
        .style(
            style(Some(tokens::DIALOG_BODY), Some(tokens::DIALOG_BORDER), Some(radius::LG))
                .border_width(DIALOG_BORDER_WIDTH),
        )
        .on_key(move |key, _| (key == Key::Escape).then(|| escape.clone()))
        .child(title)
        .child(middle)
        .child(footer);
    Element::container("help-scrim")
        .layer(Layer::Modal)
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
