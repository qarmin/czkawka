//! A tool screen as Cedinia draws it: the progress strip, the bar of action buttons, the list of rows and the empty state.

use zelazo::{
    app::{Element, Hold, ViewCx},
    ir::{
        Align, Dimension, Edges, FlexDirection, Justify, LayoutStyle, Overflow, Role, Size, Style, Token, tokens::color,
    },
    widgets::{button, virtual_list},
};

use super::{disk, gallery::gallery, guttered, page, search, sheets::fix_label};
use crate::{
    Cedinia, Msg, Phase, ToolState,
    data::{Row, Tool},
    i18n::{ids, tr},
    keys,
    look::{self, FabState, Icon, fonts, icon, line, tokens},
};

/// The label of Cedinia's delete button: a plain X.
const DELETE_LABEL: &str = "X";
/// How long a row is held before its sheet opens, as in Cedinia.
pub(super) const LONG_PRESS_MS: u32 = 500;
const ROW_HEIGHT: f32 = 80.0;
const HEADER_HEIGHT: f32 = 36.0;
const EMPTY_ICON: f32 = 56.0;
const EMPTY_GAP: f32 = 4.0;
const SIZE_MIN_WIDTH: f32 = 60.0;
const SIZE_DECIMALS: usize = 2;
/// The text of a row is lifted by about 3 px against its line box.
const TEXT_LIFT: f32 = 6.0;
const SIZE_LIFT: f32 = 4.0;
const ROW_LEFT: f32 = 12.0;
const ROW_RIGHT: f32 = 8.0;
const ROW_GAP: f32 = 8.0;
const CHECK_SLOT: f32 = 24.0;

fn bar(app: &Cedinia, tool: Tool, state: &ToolState) -> Element<Msg> {
    let scanning = matches!(state.phase, Phase::Scanning(_));
    let checked = state.checked.len();
    let mut children = Vec::new();
    if checked > 0 && tool.fix().is_none() && !scanning {
        children.push(look::touch_button(
            &keys::delete(tool),
            DELETE_LABEL,
            color::DANGER,
            color::ON_DANGER,
            Msg::AskDelete(tool),
        ));
    }
    if let Some(fix) = tool.fix().filter(|_| checked > 0 && !scanning) {
        children.push(look::touch_button(
            &keys::fix(tool),
            &format!("{} ({checked})", fix_label(fix)),
            tokens::ACCENT_MUTED,
            tokens::ACCENT_LIGHT,
            Msg::Fix(tool),
        ));
    }
    if checked > 0 {
        children.push(look::chip(
            &keys::selected_count(tool),
            &checked.to_string(),
            tokens::ACCENT_MUTED,
            tokens::ACCENT_LIGHT,
        ));
    }
    children.push(Element::container(keys::actions_spacer(tool)).layout(LayoutStyle {
        grow: 1.0,
        ..LayoutStyle::default()
    }));
    let plain = |key: String, label: String, msg: Msg| {
        look::touch_button(&key, &label, color::SURFACE_VARIANT, color::ON_SURFACE_MUTED, msg)
    };
    children.push(plain(
        keys::select(tool),
        tr(ids::SELECT_LABEL),
        Msg::OpenSelection(tool),
    ));
    children.push(plain(
        keys::clear(tool),
        tr(ids::DESELECT_LABEL),
        Msg::OpenDeselection(tool),
    ));
    if tool.compares_resolutions() {
        if !app.gallery {
            children.push(plain(
                keys::compare(tool),
                tr(ids::COMPARE_LABEL),
                Msg::OpenCompare(tool),
            ));
        }
        let label = if app.gallery {
            ids::LIST_LABEL
        } else {
            ids::GALLERY_LABEL
        };
        children.push(plain(
            keys::GALLERY_TOGGLE.to_owned(),
            tr(label),
            Msg::Gallery(!app.gallery),
        ));
    }
    look::action_bar(&keys::actions(tool), children)
}

pub fn scan_strip(tool: Tool, state: &ToolState) -> Element<Msg> {
    let label = if state.stopping {
        tr(ids::STOPPING)
    } else if state.stage.label.is_empty() {
        tr(ids::SCANNING_FALLBACK)
    } else {
        state.stage.label.clone()
    };
    look::progress_strip(&keys::progress(tool), &label, state.stage.percent)
}

fn row_fill(index: usize, checked: bool, reference: bool) -> &'static str {
    if reference {
        tokens::REFERENCE_ROW
    } else if checked {
        color::SELECTION
    } else if index.is_multiple_of(2) {
        tokens::ROW_ALT
    } else {
        color::SURFACE
    }
}

fn header_row(key: &str, title: &str) -> Element<Msg> {
    Element::container(key.to_owned())
        .layout(LayoutStyle {
            direction: FlexDirection::Row,
            align_items: Align::Center,
            padding: Edges {
                top: 0.0,
                right: 0.0,
                bottom: 0.0,
                left: ROW_LEFT,
            },
            size: Size {
                width: Dimension::Auto,
                height: Dimension::Px(HEADER_HEIGHT),
            },
            ..LayoutStyle::default()
        })
        .style(Style {
            fill: Some(Token::new(tokens::ROW_HEADER)),
            ..Style::default()
        })
        .child(line(
            format!("{key}-text"),
            title,
            fonts::BODY_BOLD,
            color::ON_SURFACE_MUTED,
        ))
}

fn results(cx: &ViewCx, tool: Tool, state: &ToolState) -> Element<Msg> {
    let heights = state.row_heights(|row| if row.header { HEADER_HEIGHT } else { ROW_HEIGHT });
    virtual_list(cx, keys::results(tool), "Results", state.rows.len(), ROW_HEIGHT)
        .row_heights(&heights)
        .build(|index| {
            let Some(row) = state.rows.get(index) else {
                return Element::container(format!("{}-missing-{index}", keys::results(tool)));
            };
            let key = keys::result_row(tool, index);
            if row.header {
                return guttered(&key, header_row(&key, &row.title));
            }
            guttered(&key, file_row(tool, state, index, row, &key))
        })
        .on_visible(move |rows| Msg::Visible(tool, rows))
        .style(Style {
            fill: Some(Token::new(color::BACKGROUND)),
            ..Style::default()
        })
}

/// The path of a row: one line where the extra line follows in full, wrapped otherwise.
fn detail_line(tool: Tool, key: &str, row: &Row) -> Element<Msg> {
    let style = Style {
        typography: Some(Token::new(fonts::CAPTION)),
        foreground: Some(Token::new(color::ON_SURFACE_MUTED)),
        ..Style::default()
    };
    if tool.extra_below() {
        line(
            format!("{key}-detail"),
            &row.detail,
            fonts::CAPTION,
            color::ON_SURFACE_MUTED,
        )
    } else {
        Element::text(format!("{key}-detail"), row.detail.clone()).style(style)
    }
}

/// What the tool found about the file, under the path, muted: in full where the path is one line, else on one line.
fn extra_line(tool: Tool, key: &str, row: &Row) -> Option<Element<Msg>> {
    if row.extra.is_empty() {
        return None;
    }
    let id = format!("{key}-extra");
    Some(if tool.extra_below() {
        Element::text(id, row.extra.clone()).style(Style {
            typography: Some(Token::new(fonts::CAPTION)),
            foreground: Some(Token::new(tokens::TEXT_DISABLED)),
            ..Style::default()
        })
    } else {
        line(id, &row.extra, fonts::CAPTION, tokens::TEXT_DISABLED)
    })
}

fn file_row(tool: Tool, state: &ToolState, index: usize, row: &Row, key: &str) -> Element<Msg> {
    let checked = state.checked.contains(&row.path);
    let fill = row_fill(index, checked, row.reference);
    let mark = if row.reference {
        Element::container(format!("{key}-reference"))
            .layout(LayoutStyle {
                size: Size {
                    width: Dimension::Px(CHECK_SLOT),
                    height: Dimension::Px(CHECK_SLOT),
                },
                shrink: 0.0,
                align_items: Align::Center,
                justify: Justify::Center,
                ..LayoutStyle::default()
            })
            .child(line(
                format!("{key}-reference-text"),
                "R",
                fonts::SUBTITLE,
                color::ON_SURFACE_MUTED,
            ))
    } else {
        look::round_check(&format!("{key}-check"), checked, fill, Msg::ToggleRow(tool, index))
    };
    let bar = if row.reference {
        Some(tokens::REFERENCE_BAR)
    } else {
        checked.then_some(color::ACCENT)
    };
    let (name_tint, size_tint) = if row.reference {
        (color::ON_SURFACE_MUTED, color::ON_SURFACE_MUTED)
    } else {
        (color::ON_SURFACE, tokens::ACCENT_LIGHT)
    };
    let size = if row.sized {
        humansize::format_size(row.size, humansize::BINARY.decimal_places(SIZE_DECIMALS))
    } else {
        String::new()
    };
    let text = Element::new(keys::result_open(tool, index), Role::Button)
        .named(row.title.clone())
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
        .on_press(if row.dir {
            Msg::DiskEnter(index)
        } else {
            Msg::ToggleRow(tool, index)
        })
        .on_hold_after(LONG_PRESS_MS, move |hold| {
            (hold == Hold::Started).then_some(Msg::OpenMenu(tool, index))
        })
        .on_context_menu(move |_| Msg::OpenMenu(tool, index))
        .child(line(
            format!("{key}-title"),
            &row.title,
            fonts::SUBTITLE_BOLD,
            name_tint,
        ))
        .child(detail_line(tool, key, row))
        .with_children(extra_line(tool, key, row));
    let size_text = line(format!("{key}-size"), size, fonts::BODY_BOLD, size_tint)
        .layout(LayoutStyle {
            padding: Edges {
                bottom: SIZE_LIFT,
                ..Edges::all(0.0)
            },
            min_size: Size {
                width: Dimension::Px(SIZE_MIN_WIDTH),
                height: Dimension::Auto,
            },
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .style(
            Style {
                foreground: Some(Token::new(size_tint)),
                typography: Some(Token::new(fonts::BODY_BOLD)),
                ..Style::default()
            }
            .text_align(zelazo::ir::TextAlign::End),
        );
    let mut container = Element::container(key.to_owned())
        .layout(LayoutStyle {
            direction: FlexDirection::Row,
            align_items: Align::Center,
            gap: ROW_GAP,
            padding: Edges {
                top: 0.0,
                right: ROW_RIGHT,
                bottom: 0.0,
                left: ROW_LEFT,
            },
            size: Size {
                width: Dimension::Auto,
                height: Dimension::Px(ROW_HEIGHT),
            },
            ..LayoutStyle::default()
        })
        .style(Style {
            fill: Some(Token::new(fill)),
            ..Style::default()
        });
    if let Some(tint) = bar {
        container = container.child(look::edge_bar(format!("{key}-edge"), tint));
    }
    container.with_children(std::iter::once(mark).chain([text, size_text]))
}

fn empty(app: &Cedinia, cx: &ViewCx, tool: Tool, text: &str) -> Element<Msg> {
    let key = format!("{}-empty", keys::tool_page(tool));
    let (glyph, ..) = super::home::style(tool);
    let mut page = Element::container(key.clone())
        .layout(LayoutStyle {
            direction: FlexDirection::Column,
            align_items: Align::Center,
            justify: Justify::Center,
            gap: EMPTY_GAP,
            grow: 1.0,
            overflow_y: Overflow::Clip,
            ..LayoutStyle::default()
        })
        .child(icon(format!("{key}-icon"), glyph, EMPTY_ICON, tokens::TEXT_DISABLED))
        .child(line(
            format!("{key}-text"),
            text,
            fonts::LABEL_LG,
            tokens::TEXT_DISABLED,
        ));
    if let Some(warning) = no_access_warning(app, cx, &key) {
        page = page.child(warning);
    }
    page
}

/// What Cedinia shows under the empty state when the app cannot read the storage.
fn no_access_warning(app: &Cedinia, cx: &ViewCx, key: &str) -> Option<Element<Msg>> {
    (app.files_access == Some(false)).then(|| {
        Element::container(format!("{key}-no-access"))
            .layout(LayoutStyle {
                direction: FlexDirection::Column,
                align_items: Align::Center,
                gap: 8.0,
                ..LayoutStyle::default()
            })
            .child(line(
                format!("{key}-no-access-text"),
                tr(ids::NO_PERMISSION_SCAN_WARNING),
                fonts::BODY_LG,
                color::WARNING,
            ))
            .child(button(cx, keys::NO_ACCESS_GRANT, tr(ids::GRANT)).on_press(Msg::RequestFilesAccess))
    })
}

pub fn tool(app: &Cedinia, cx: &ViewCx, tool: Tool) -> Element<Msg> {
    let default = ToolState::default();
    let state = app.scan_state(tool).unwrap_or(&default);
    let scanning = matches!(state.phase, Phase::Scanning(_));
    let mut children = Vec::new();
    if let Some(disk) = &state.disk {
        children.push(disk::summary(disk));
        children.push(disk::breadcrumb(disk));
    } else if (!state.rows.is_empty() || (app.gallery && tool.compares_resolutions() && state.phase == Phase::Idle))
        && state.search.is_none()
    {
        children.push(bar(app, tool, state));
    }
    let search_parts = state
        .search
        .as_ref()
        .filter(|_| matches!(state.phase, Phase::Done))
        .map(|data| search::parts(app, cx, tool, state, data));
    if let Some(parts) = search_parts {
        children.extend(parts);
        if state.rows.is_empty() {
            children.push(empty(app, cx, tool, &tr(ids::NO_RESULTS)));
        }
    } else {
        children.push(match (state.phase, state.rows.is_empty()) {
            (Phase::Idle, _) if !state.summary.is_empty() => empty(app, cx, tool, &state.summary),
            (Phase::Idle, _) => empty(app, cx, tool, &tr(ids::PRESS_START)),
            (Phase::Scanning(_), true) => empty(app, cx, tool, &tr(ids::SCANNING)),
            (Phase::Done, true) if state.stopped => empty(app, cx, tool, &tr(ids::PRESS_START)),
            (Phase::Done, true) => empty(app, cx, tool, &tr(ids::NO_RESULTS)),
            _ if state.disk.is_some() => disk::list(cx, tool, state),
            _ if app.gallery && tool.compares_resolutions() => gallery(cx, tool, state),
            _ => results(cx, tool, state),
        });
    }
    let covered = cx.safe_area();
    let (glyph, name, msg, key, fab_state) = if scanning {
        (
            Icon::Stop,
            tr(ids::STOP),
            Msg::StopScan(tool),
            keys::stop(tool),
            if state.stopping {
                FabState::Blocked
            } else {
                FabState::Busy
            },
        )
    } else {
        let state = if app.files_access == Some(false) || app.scan_running() {
            FabState::Blocked
        } else {
            FabState::Ready
        };
        (
            Icon::Play,
            tr(ids::NAV_HOME),
            Msg::StartScan(tool),
            keys::scan(tool),
            state,
        )
    };
    children.push(look::fab(&key, &name, glyph, covered.right, fab_state, msg));
    page(cx, &keys::tool_page(tool), children)
}
