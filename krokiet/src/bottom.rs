//! Under the buttons: the summary of the last scan with the version beside it, and the panel of included and
//! excluded paths, or the messages of the last scan instead.

use zelazo::{
    app::{Element, Task, ViewCx},
    ir::{
        Align, Cursor, Dimension, Edges, FlexDirection, Justify, LayoutStyle, Overflow, Role, Size, State, Style,
        TextOverflow, Token,
        tokens::{color, radius, typography},
    },
    widgets::{with_rich_tooltip, with_tooltip},
};

use crate::{
    Bottom, Krokiet, Msg, PathEntry, VERSION,
    scope_ui::ScopeMsg,
    widgets::{
        controls::{
            BUTTON_HEIGHT, checkbox, fixed, focus_line, icon_button, scope_icon_button, style, text, text_line,
            verbatim,
        },
        i18n::{fl, tr},
        icons::Icon,
        tokens,
    },
};

const TIP_ADD_FOLDER: &str = "Add folder";
const TIP_ADD_FILE: &str = "Add file";
const TIP_ADD_MANUALLY: &str = "Add paths manually";
const TIP_REMOVE_PATH: &str = "Remove from the list";

const PANEL: f32 = 150.0;
const TOOLTIP_LINE_GAP: f32 = 4.0;

/// Where an added path comes from: the folder or file chooser, or typed in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PathSource {
    Folder,
    File,
    Manual,
}

impl PathSource {
    /// What the mock offers instead of a real chooser: made-up paths, the next one not in the list yet.
    const fn candidates(self) -> &'static [&'static str] {
        match self {
            Self::Folder => &[
                "/home/user/Pictures",
                "/home/user/Downloads",
                "/home/user/Music",
                "/home/user/Videos",
                "/media/backup",
            ],
            Self::File => &[
                "/home/user/Documents/notes.txt",
                "/home/user/Downloads/installer.iso",
                "/home/user/Pictures/wallpaper.png",
            ],
            Self::Manual => &["/mnt/nas/shared", "/srv/archive", "/opt/data"],
        }
    }
}

impl Krokiet {
    /// A path of either list focused, made a reference, or removed.
    pub(crate) fn path_msg(&mut self, msg: &Msg) {
        match *msg {
            Msg::FocusPath(included, index) => {
                let list = if included {
                    &mut self.included
                } else {
                    &mut self.excluded
                };
                for (at, entry) in list.iter_mut().enumerate() {
                    entry.selected = at == index && !entry.selected;
                }
            }
            Msg::OpenPathEntry(included, index, parent) => {
                let list = if included {
                    &mut self.included
                } else {
                    &mut self.excluded
                };
                let Some(path) = list.get(index).map(|entry| entry.path.clone()) else {
                    return;
                };
                if !parent {
                    for (at, entry) in list.iter_mut().enumerate() {
                        entry.selected = at == index;
                    }
                }
                let target = if parent {
                    std::path::Path::new(&path)
                        .parent()
                        .map_or(path.clone(), |folder| folder.to_string_lossy().into_owned())
                } else {
                    path
                };
                self.open_path(&target);
            }
            Msg::Reference(index) => {
                if let Some(entry) = self.included.get_mut(index) {
                    entry.reference = !entry.reference;
                }
            }
            Msg::RemovePath(included, index) => {
                let list = if included {
                    &mut self.included
                } else {
                    &mut self.excluded
                };
                if index < list.len() {
                    list.remove(index);
                }
            }
            _ => {}
        }
    }

    pub(crate) fn add_path(&mut self, included: bool, source: PathSource) -> Task<Msg> {
        if self.source == crate::DataSource::Real {
            return match source {
                PathSource::Folder | PathSource::File => Task::run(move || {
                    let title = if source == PathSource::Folder {
                        "Choose folders"
                    } else {
                        "Choose files"
                    };
                    Msg::PathsChosen(
                        included,
                        crate::backend::files::choose(title, source == PathSource::Folder, true),
                    )
                }),
                PathSource::Manual => {
                    self.manual_draft.clear();
                    self.popup = Some(crate::Popup::ManualPath(included));
                    Task::none()
                }
            };
        }
        let list = if included {
            &mut self.included
        } else {
            &mut self.excluded
        };
        let next = source
            .candidates()
            .iter()
            .find(|candidate| !list.iter().any(|entry| entry.path == **candidate));
        match next {
            Some(path) => {
                list.push(PathEntry::new(path));
                self.messages
                    .push(format!("Added {path} (a made-up path, the mock has no file chooser)"));
            }
            None => self.messages.push("No more made-up paths to add".to_owned()),
        }
        Task::none()
    }

    pub(crate) fn paths_chosen(&mut self, included: bool, paths: Result<Vec<String>, String>) {
        let paths = match paths {
            Ok(paths) => paths,
            Err(error) => {
                self.messages.push(error);
                return;
            }
        };
        let list = if included {
            &mut self.included
        } else {
            &mut self.excluded
        };
        for path in paths {
            if !path.is_empty() && !list.iter().any(|entry| entry.path == path) {
                list.push(PathEntry::new(&path));
            }
        }
    }
}
const PATH_ROW: f32 = 30.0;
const REF_COLUMN: f32 = 33.0;
const REMOVE: f32 = 50.0;

/// As tall as the two lines of the version beside it.
const SUMMARY_HEIGHT: f32 = 36.0;

/// The summary line: read-only, as Krokiet's `LineEdit`, so its text can be selected and copied.
pub fn summary(app: &Krokiet, cx: &ViewCx) -> Element<Msg> {
    let field = zelazo::widgets::text_input(cx, "summary", "Summary", app.summary.clone())
        .read_only(true)
        .build()
        .layout(LayoutStyle {
            grow: 1.0,
            align_items: Align::Center,
            padding: Edges::symmetric(0.0, 12.0),
            size: Size {
                width: Dimension::Auto,
                height: Dimension::Px(SUMMARY_HEIGHT),
            },
            overflow_x: Overflow::Scroll,
            ..LayoutStyle::default()
        })
        .style(Style {
            typography: Some(Token::new(typography::BODY)),
            ..style(Some(tokens::FIELD), Some(tokens::BUTTON_BORDER), Some(radius::SM))
        });
    let field = focus_line(cx, "summary", false, field);
    let version = Element::container("version")
        .layout(LayoutStyle {
            direction: FlexDirection::Column,
            align_items: Align::Center,
            justify: Justify::Center,
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .child(text("version-name", "Krokiet", typography::BODY, color::ON_SURFACE))
        .child(text("version-number", VERSION, typography::BODY, color::ON_SURFACE));
    Element::container("summary-row")
        .layout(LayoutStyle {
            gap: 5.0,
            shrink: 0.0,
            align_items: Align::Center,
            ..LayoutStyle::default()
        })
        .child(field)
        .child(version)
}

fn path_row(cx: &ViewCx, included: bool, index: usize, entry: &PathEntry) -> Element<Msg> {
    let side = if included { "included" } else { "excluded" };
    let key = format!("{side}-path-{index}");
    let fill = if entry.selected {
        tokens::ROW_SELECTED
    } else {
        tokens::ROW
    };
    let mut cells = Vec::new();
    if included {
        cells.push(
            Element::container(format!("{key}-ref"))
                .layout(LayoutStyle {
                    size: fixed(REF_COLUMN + 7.5, PATH_ROW),
                    padding: Edges {
                        left: 7.5,
                        right: 0.0,
                        top: 0.0,
                        bottom: 0.0,
                    },
                    align_items: Align::Center,
                    shrink: 0.0,
                    ..LayoutStyle::default()
                })
                .child(checkbox(
                    &format!("{key}-reference"),
                    "Reference folder",
                    entry.reference,
                    Msg::Reference(index),
                )),
        );
    }
    cells.push(
        Element::container(format!("{key}-text-box"))
            .layout(LayoutStyle {
                grow: 1.0,
                align_items: Align::Center,
                padding: Edges {
                    left: if included { 0.0 } else { 5.0 },
                    right: 0.0,
                    top: 0.0,
                    bottom: 0.0,
                },
                overflow_x: Overflow::Clip,
                ..LayoutStyle::default()
            })
            .child(
                text_line(
                    format!("{key}-text"),
                    entry.path.clone(),
                    typography::BODY,
                    color::ON_SURFACE,
                )
                .style(
                    Style {
                        typography: Some(Token::new(typography::BODY)),
                        foreground: Some(Token::new(color::ON_SURFACE)),
                        ..Style::default()
                    }
                    .text_overflow(TextOverflow::Clip)
                    .part(),
                ),
            ),
    );
    let remove_key = format!("{key}-remove");
    let remove = icon_button(&remove_key, Icon::Delete, REMOVE, Msg::RemovePath(included, index)).layout(LayoutStyle {
        size: fixed(REMOVE, PATH_ROW),
        align_items: Align::Center,
        justify: Justify::Center,
        shrink: 0.0,
        ..LayoutStyle::default()
    });
    cells.push(hinted(cx, &remove_key, remove, TIP_REMOVE_PATH));
    Element::new(key, Role::ListItem)
        .named(entry.path.clone())
        .state(State {
            selected: entry.selected,
            ..State::default()
        })
        .layout(LayoutStyle {
            size: Size {
                width: Dimension::Auto,
                height: Dimension::Px(PATH_ROW),
            },
            align_items: Align::Center,
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .style(style(Some(fill), None, Some(radius::MD)))
        .cursor(Cursor::Arrow)
        .on_press(Msg::FocusPath(included, index))
        .on_double_press(Msg::OpenPathEntry(included, index, false))
        .on_context_menu(move |_| Msg::OpenPathEntry(included, index, true))
        .with_children(cells)
}

/// An icon button of the panel's head: wider than tall, like a fluent button around an icon.
fn hinted(cx: &ViewCx, key: &str, element: Element<Msg>, tip: &str) -> Element<Msg> {
    with_tooltip(cx, key, element, tr(tip)).layout(LayoutStyle {
        direction: FlexDirection::Column,
        shrink: 0.0,
        ..LayoutStyle::default()
    })
}

/// A tooltip of several lines: `with_tooltip` has a box of one line only.
fn hinted_lines(cx: &ViewCx, key: &str, element: Element<Msg>, tip: &str) -> Element<Msg> {
    let lines = tip
        .lines()
        .filter(|line| !line.is_empty())
        .enumerate()
        .map(|(index, line)| {
            verbatim(
                format!("{key}-tooltip-line-{index}"),
                line.to_owned(),
                typography::CAPTION,
                color::ON_SURFACE,
            )
        });
    let content = || {
        Element::container(format!("{key}-tooltip-lines"))
            .layout(LayoutStyle {
                direction: FlexDirection::Column,
                gap: TOOLTIP_LINE_GAP,
                ..LayoutStyle::default()
            })
            .with_children(lines)
    };
    with_rich_tooltip(cx, key, element, tip, content).layout(LayoutStyle {
        direction: FlexDirection::Column,
        shrink: 0.0,
        ..LayoutStyle::default()
    })
}

fn head_button(cx: &ViewCx, key: &str, icon: Icon, tip: &str, msg: Msg) -> Element<Msg> {
    let button = icon_button(key, icon, 44.0, msg).layout(LayoutStyle {
        size: fixed(44.0, 32.0),
        align_items: Align::Center,
        justify: Justify::Center,
        shrink: 0.0,
        ..LayoutStyle::default()
    });
    hinted(cx, key, button, tip)
}

fn paths(cx: &ViewCx, included: bool, entries: &[PathEntry]) -> Element<Msg> {
    let side = if included { "included" } else { "excluded" };
    let title = if included { "Included Paths" } else { "Excluded Paths" };
    let head = Element::container(format!("{side}-head"))
        .layout(LayoutStyle {
            gap: 0.0,
            align_items: Align::Center,
            size: Size {
                width: Dimension::Auto,
                height: Dimension::Px(BUTTON_HEIGHT + 2.0),
            },
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .child(head_button(
            cx,
            &format!("{side}-add-folder"),
            Icon::FolderAdd,
            TIP_ADD_FOLDER,
            Msg::AddPath(included, PathSource::Folder),
        ))
        .child(head_button(
            cx,
            &format!("{side}-add-file"),
            Icon::FileAdd,
            TIP_ADD_FILE,
            Msg::AddPath(included, PathSource::File),
        ))
        .child(
            Element::container(format!("{side}-title-box"))
                .layout(LayoutStyle {
                    grow: 1.0,
                    justify: Justify::Center,
                    ..LayoutStyle::default()
                })
                .child(text(format!("{side}-title"), title, tokens::BOLD, color::ON_SURFACE)),
        )
        .child(head_button(
            cx,
            &format!("{side}-manual"),
            Icon::ManualAdd,
            TIP_ADD_MANUALLY,
            Msg::AddPath(included, PathSource::Manual),
        ));
    let mut columns = Element::container(format!("{side}-columns")).layout(LayoutStyle {
        gap: 5.0,
        padding: Edges {
            left: if included { 0.0 } else { 5.0 },
            right: 0.0,
            top: 1.0,
            bottom: 0.0,
        },
        shrink: 0.0,
        ..LayoutStyle::default()
    });
    if included {
        columns = columns.child(
            Element::container("ref-title-box")
                .layout(LayoutStyle {
                    size: Size {
                        width: Dimension::Px(REF_COLUMN),
                        height: Dimension::Auto,
                    },
                    justify: Justify::Center,
                    shrink: 0.0,
                    ..LayoutStyle::default()
                })
                .child(text_line("ref-title", "Ref", tokens::BOLD, color::ON_SURFACE)),
        );
    }
    columns = columns.child(text(
        format!("{side}-path-title"),
        "Path",
        tokens::BOLD,
        color::ON_SURFACE,
    ));
    let list = Element::new(format!("{side}-paths"), Role::List)
        .named(title)
        .layout(LayoutStyle {
            direction: FlexDirection::Column,
            grow: 1.0,
            size: Size {
                width: Dimension::Auto,
                height: Dimension::Px(0.0),
            },
            overflow_x: Overflow::Clip,
            overflow_y: Overflow::Scroll,
            ..LayoutStyle::default()
        })
        .with_children(
            entries
                .iter()
                .enumerate()
                .map(|(index, entry)| path_row(cx, included, index, entry)),
        );
    Element::container(format!("{side}-panel"))
        .layout(LayoutStyle {
            direction: FlexDirection::Column,
            grow: 1.0,
            basis: Dimension::Px(0.0),
            padding: Edges {
                top: 5.0,
                right: 0.0,
                bottom: 0.0,
                left: 0.0,
            },
            ..LayoutStyle::default()
        })
        .child(head)
        .child(Element::container(format!("{side}-head-gap")).layout(LayoutStyle {
            size: fixed(1.0, 5.0),
            shrink: 0.0,
            ..LayoutStyle::default()
        }))
        .child(columns)
        .child(list)
}

const SCOPE_COLUMN: f32 = 34.0;
const SCOPE_LINE: f32 = 3.0;
const SCOPE_TOP: f32 = 5.0;

/// The column between the two lists: the divider line with the scope button (orange when the tool overrides the
/// default) and, then, a button that brings back the defaults of the tool.
fn scope_column(app: &Krokiet, cx: &ViewCx) -> Element<Msg> {
    let (differs, status) = app.scope_status();
    let tip = format!(
        "{}\n\n{status}",
        fl(
            "scope_button_tooltip",
            &[],
            "Scan scope - folders and filters of this tool, linked to the preset or overridden".to_owned()
        )
    );
    let line = Element::container("paths-divider")
        .layout(LayoutStyle {
            position: zelazo::ir::Position::Absolute,
            inset: Edges {
                top: Some(0.0),
                bottom: Some(0.0),
                left: Some((SCOPE_COLUMN - SCOPE_LINE) / 2.0),
                right: None,
            },
            size: Size {
                width: Dimension::Px(SCOPE_LINE),
                height: Dimension::Auto,
            },
            ..LayoutStyle::default()
        })
        .style(style(Some(tokens::DIVIDER), None, None));
    let scope = hinted_lines(
        cx,
        "scope-open",
        scope_icon_button("scope-open-button", Icon::Scope, differs, Msg::Scope(ScopeMsg::Open)),
        &tip,
    );
    let mut column = Element::container("scope-column")
        .layout(LayoutStyle {
            direction: FlexDirection::Column,
            align_items: Align::Center,
            gap: SCOPE_TOP,
            padding: Edges {
                top: SCOPE_TOP,
                ..Edges::all(0.0)
            },
            size: Size {
                width: Dimension::Px(SCOPE_COLUMN),
                height: Dimension::Auto,
            },
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .child(line)
        .child(scope);
    if differs {
        column = column.child(hinted(
            cx,
            "scope-reset",
            scope_icon_button("scope-reset-button", Icon::Reset, false, Msg::Scope(ScopeMsg::ResetAll)),
            &fl("scope_reset_all", &[], "Reset to the defaults of the tool".to_owned()),
        ));
    }
    column
}

pub fn view(app: &Krokiet, cx: &ViewCx) -> Element<Msg> {
    match app.bottom {
        Bottom::Messages => crate::messages::view(app, cx, PANEL),
        Bottom::Directories | Bottom::Hidden => Element::container("directories")
            .layout(LayoutStyle {
                gap: 5.0,
                size: Size {
                    width: Dimension::Auto,
                    height: Dimension::Px(PANEL),
                },
                shrink: 0.0,
                ..LayoutStyle::default()
            })
            .child(paths(cx, true, &app.included))
            .child(scope_column(app, cx))
            .child(paths(cx, false, &app.excluded)),
    }
}
