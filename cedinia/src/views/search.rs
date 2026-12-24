//! The file search screen as Cedinia draws it: the text field, pills, the bar of the selection and rows of 56 px.

use czkawka_core::tools::disk_usage::category::FileCategory;
use zelazo::{
    app::{Element, Hold, ViewCx},
    ir::{
        Align, Cursor, Dimension, Edges, FlexDirection, Justify, LayoutStyle, Overflow, Position, Role, Size, Style,
        Token,
        tokens::{color, radius},
    },
    widgets::{ElementExt, FieldLook, text_input, virtual_list},
};

use super::{guttered, results::LONG_PRESS_MS};
use crate::{
    Cedinia, Msg, ToolState,
    data::{Row, Tool},
    edit_menu,
    i18n::{ids, tr, tr_with},
    keys,
    look::{self, Icon, category, fonts, icon, line, tokens},
    search::{FileSearchData, SearchOption, SearchSort},
    selection::DeselectMode,
};

const ROW_HEIGHT: f32 = 56.0;
const BAR_HEIGHT: f32 = 48.0;
const PILL_ROW_HEIGHT: f32 = 44.0;
const PILL_HEIGHT: f32 = 34.0;
const PILL_PADDING: f32 = 12.0;
const CATEGORY_PADDING: f32 = 10.0;
const CATEGORY_ICON: f32 = 18.0;
const PILL_GAP: f32 = 6.0;
const PILL_ROW_PADDING: f32 = 8.0;
const PILL_ROW_TOP: f32 = 5.0;
const SORT_GAP: f32 = 12.0;
const ACTIVE_OPACITY: u8 = 25;
const FIELD_HEIGHT: f32 = 32.0;
const FIELD_PADDING: f32 = 10.0;
const BUTTON_HEIGHT: f32 = 40.0;
const ROW_LEFT: f32 = 12.0;
const ROW_GAP: f32 = 10.0;
const TEXT_GAP: f32 = 5.0;
const TEXT_LIFT: f32 = 4.0;
const ICON: f32 = 26.0;
const CHECK: f32 = 22.0;
const SELECTED_OPACITY: u8 = 28;
const SIZE_DECIMALS: usize = 2;
const SORT_DESCENDING: &str = " -";
const SORT_ASCENDING: &str = " +";

fn pill_frame(key: &str, active: bool, accent: &'static str, msg: Msg) -> Element<Msg> {
    let mut frame = Element::new(key, Role::Button)
        .layout(LayoutStyle {
            direction: FlexDirection::Row,
            align_items: Align::Center,
            justify: Justify::Center,
            size: Size {
                width: Dimension::Auto,
                height: Dimension::Px(PILL_HEIGHT),
            },
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .style(Style {
            border: Some(Token::new(if active { accent } else { tokens::DIVIDER })),
            radius: Some(Token::new(radius::FULL)),
            ..Style::default()
        })
        .cursor(Cursor::Pointer)
        .on_press(msg);
    if active {
        let mut style = Style {
            fill: Some(Token::new(accent)),
            radius: Some(Token::new(radius::FULL)),
            ..Style::default()
        };
        style.effects.opacity = Some(ACTIVE_OPACITY);
        frame = frame.child(
            Element::container(format!("{key}-fill"))
                .layout(LayoutStyle {
                    position: Position::Absolute,
                    inset: Edges {
                        top: Some(0.0),
                        left: Some(0.0),
                        right: Some(0.0),
                        bottom: Some(0.0),
                    },
                    ..LayoutStyle::default()
                })
                .style(style),
        );
    }
    frame
}

fn pill(key: &str, label: &str, active: bool, msg: Msg) -> Element<Msg> {
    pill_frame(key, active, color::ACCENT, msg)
        .named(label.to_owned())
        .layout(LayoutStyle {
            padding: Edges::symmetric(0.0, PILL_PADDING),
            direction: FlexDirection::Row,
            align_items: Align::Center,
            justify: Justify::Center,
            size: Size {
                width: Dimension::Auto,
                height: Dimension::Px(PILL_HEIGHT),
            },
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .child(line(
            format!("{key}-text"),
            label,
            fonts::BODY_LG,
            if active {
                color::ON_SURFACE
            } else {
                color::ON_SURFACE_MUTED
            },
        ))
}

fn category_pill(key: &str, category: FileCategory, count: usize, active: bool) -> Element<Msg> {
    let accent = category::tint(category);
    let glyph = if category == FileCategory::Folder {
        Icon::NavFolder
    } else {
        category::icon(category)
    };
    pill_frame(key, active, accent, Msg::SearchCategory(category))
        .named(category.name().to_owned())
        .layout(LayoutStyle {
            // The pill is 30 + text + 20 wide, so the text has 6 px more room at its right
            padding: Edges {
                top: 0.0,
                right: CATEGORY_PADDING + PILL_GAP,
                bottom: 0.0,
                left: CATEGORY_PADDING,
            },
            gap: PILL_GAP,
            direction: FlexDirection::Row,
            align_items: Align::Center,
            justify: Justify::Center,
            size: Size {
                width: Dimension::Auto,
                height: Dimension::Px(PILL_HEIGHT),
            },
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .child(icon(format!("{key}-icon"), glyph, CATEGORY_ICON, accent))
        .child(line(
            format!("{key}-text"),
            count.to_string(),
            fonts::BODY,
            if active {
                color::ON_SURFACE
            } else {
                color::ON_SURFACE_MUTED
            },
        ))
}

fn strip(key: &str, children: Vec<Element<Msg>>) -> Element<Msg> {
    Element::container(key.to_owned())
        .layout(LayoutStyle {
            direction: FlexDirection::Row,
            gap: PILL_GAP,
            padding: Edges {
                top: PILL_ROW_TOP,
                right: PILL_ROW_PADDING,
                bottom: 0.0,
                left: PILL_ROW_PADDING,
            },
            size: Size {
                width: Dimension::Auto,
                height: Dimension::Px(PILL_ROW_HEIGHT),
            },
            overflow_x: Overflow::ScrollHidden,
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .style(Style {
            fill: Some(Token::new(color::SURFACE)),
            ..Style::default()
        })
        .with_children(children)
}

fn search_bar(app: &Cedinia, cx: &ViewCx, search: &FileSearchData) -> Element<Msg> {
    let look = FieldLook {
        style: Style {
            fill: Some(Token::new(color::SURFACE_VARIANT)),
            border: Some(Token::new(tokens::DIVIDER)),
            radius: Some(Token::new(radius::SM)),
            ..Style::default()
        },
        typography: Token::new(fonts::BODY_LG),
        text: Token::new(color::ON_SURFACE),
        placeholder: Token::new(tokens::TEXT_DISABLED),
        padding: Edges::symmetric(0.0, FIELD_PADDING),
        height: FIELD_HEIGHT,
        ..FieldLook::of(cx)
    };
    let input = text_input(cx, keys::SEARCH_TEXT, "Search by name", search.text.clone())
        .placeholder(tr(ids::FILE_SEARCH_FILTER_PLACEHOLDER))
        .look(look.clone())
        .invalid(search.invalid)
        .width_chars(0)
        .build()
        .on_input(Msg::SearchText)
        .grow();
    let input = edit_menu::attach(cx, app, input, keys::SEARCH_TEXT, &search.text, &look);
    Element::container("file-search-bar")
        .layout(LayoutStyle {
            direction: FlexDirection::Row,
            align_items: Align::Center,
            gap: 8.0,
            padding: Edges::all(8.0),
            size: Size {
                width: Dimension::Auto,
                height: Dimension::Px(BAR_HEIGHT),
            },
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .style(Style {
            fill: Some(Token::new(color::SURFACE)),
            ..Style::default()
        })
        .child(input)
        .child(pill(
            keys::SEARCH_OPTIONS,
            &tr(ids::FILE_SEARCH_OPTIONS),
            search.options_open,
            Msg::SearchOptionsOpen(!search.options_open),
        ))
}

fn options_row(search: &FileSearchData) -> Element<Msg> {
    let mut pills: Vec<Element<Msg>> = SearchOption::ALL
        .into_iter()
        .map(|option| {
            let on = match option {
                SearchOption::Regex => search.regex,
                SearchOption::CaseSensitive => search.case_sensitive,
                SearchOption::FullPath => search.full_path,
            };
            pill(
                &keys::search_option(option),
                &option.label(),
                on,
                Msg::SearchOption(option),
            )
        })
        .collect();
    pills.push(Element::container("file-search-gap").layout(LayoutStyle {
        size: Size {
            width: Dimension::Px(SORT_GAP - PILL_GAP),
            height: Dimension::Auto,
        },
        shrink: 0.0,
        ..LayoutStyle::default()
    }));
    pills.extend(SearchSort::ALL.map(|sort| {
        let active = sort == search.sort;
        let mark = match (active, search.descending) {
            (false, _) => "",
            (true, true) => SORT_DESCENDING,
            (true, false) => SORT_ASCENDING,
        };
        pill(
            &keys::search_sort(sort),
            &format!("{}{mark}", sort.label()),
            active,
            Msg::SearchSort(sort),
        )
    }));
    strip("file-search-options-row", pills)
}

fn chips_row(search: &FileSearchData) -> Element<Msg> {
    let pills = FileCategory::ALL
        .into_iter()
        .filter_map(|category| {
            let marked = search.categories.contains(category);
            let count = search.counts.get(category.index()).copied().unwrap_or(0);
            (count > 0 || marked)
                .then(|| category_pill(&keys::search_category(category.index()), category, count, marked))
        })
        .collect();
    strip("file-search-categories", pills)
}

fn selected_text(state: &ToolState) -> Option<String> {
    let (count, bytes) = state.visible_checked_summary();
    if count == 0 {
        return None;
    }
    Some(tr_with(
        ids::FILE_SEARCH_SELECTED,
        &[
            ("count", count.into()),
            ("size", humansize::format_size(bytes, humansize::BINARY).into()),
        ],
    ))
}

fn selection_bar(state: &ToolState, search: &FileSearchData) -> Element<Msg> {
    let tool = Tool::FileSearch;
    let text = if search.invalid {
        tr(ids::FILE_SEARCH_REGEX_INVALID)
    } else {
        selected_text(state).unwrap_or_else(|| {
            tr_with(
                ids::FILE_SEARCH_STATUS,
                &[("shown", state.rows.len().into()), ("total", search.matching.into())],
            )
        })
    };
    let has_selected = state.visible_checked_summary().0 > 0;
    let mut bar = look::action_bar(
        keys::selected_count(tool).as_str(),
        [line(
            format!("{}-text", keys::selected_count(tool)),
            text,
            fonts::BODY_LG,
            color::ON_SURFACE_MUTED,
        )
        .layout(LayoutStyle {
            grow: 1.0,
            min_size: Size {
                width: Dimension::Px(0.0),
                height: Dimension::Auto,
            },
            ..LayoutStyle::default()
        })],
    );
    if has_selected {
        bar = bar
            .child(look::sized_button(
                &keys::clear(tool),
                &tr(ids::DESELECT_ALL),
                color::SURFACE,
                color::ON_SURFACE_MUTED,
                BUTTON_HEIGHT,
                false,
                Msg::Deselect(tool, DeselectMode::All),
            ))
            .child(look::sized_button(
                &keys::delete(tool),
                &tr(ids::DELETE),
                color::DANGER,
                color::ON_DANGER,
                BUTTON_HEIGHT,
                false,
                Msg::AskDelete(tool),
            ));
    }
    bar
}

fn entry(tool: Tool, index: usize, row: &Row, checked: bool, key: &str) -> Element<Msg> {
    let fill = if index.is_multiple_of(2) {
        tokens::CARD
    } else {
        color::BACKGROUND
    };
    let glyph = if row.folder {
        Icon::NavFolder
    } else {
        category::icon(row.category)
    };
    let tint = if row.folder {
        color::ACCENT
    } else {
        category::tint(row.category)
    };
    let size = humansize::format_size(row.size, humansize::BINARY.decimal_places(SIZE_DECIMALS));
    let text = Element::container(format!("{key}-text"))
        .layout(LayoutStyle {
            direction: FlexDirection::Column,
            justify: Justify::Center,
            gap: TEXT_GAP,
            padding: Edges {
                bottom: TEXT_LIFT,
                ..Edges::all(0.0)
            },
            grow: 1.0,
            min_size: Size {
                width: Dimension::Px(0.0),
                height: Dimension::Auto,
            },
            ..LayoutStyle::default()
        })
        .child(line(
            format!("{key}-title"),
            &row.title,
            fonts::LABEL_LG,
            color::ON_SURFACE,
        ))
        .child(line(
            format!("{key}-detail"),
            &row.detail,
            fonts::CAPTION,
            color::ON_SURFACE_MUTED,
        ));
    let mut container = Element::new(keys::result_open(tool, index), Role::Button)
        .named(row.title.clone())
        .layout(LayoutStyle {
            direction: FlexDirection::Row,
            align_items: Align::Center,
            gap: ROW_GAP,
            padding: Edges::symmetric(0.0, ROW_LEFT),
            size: Size {
                width: Dimension::Auto,
                height: Dimension::Px(ROW_HEIGHT),
            },
            ..LayoutStyle::default()
        })
        .style(Style {
            fill: Some(Token::new(fill)),
            ..Style::default()
        })
        .cursor(Cursor::Pointer)
        .on_press(Msg::ToggleRow(tool, index))
        .on_double_press(Msg::OpenMenu(tool, index))
        .on_hold_after(LONG_PRESS_MS, move |hold| {
            (hold == Hold::Started).then_some(Msg::OpenMenu(tool, index))
        })
        .on_context_menu(move |_| Msg::OpenMenu(tool, index));
    if checked {
        let mut style = Style {
            fill: Some(Token::new(color::ACCENT)),
            ..Style::default()
        };
        style.effects.opacity = Some(SELECTED_OPACITY);
        container = container.child(
            Element::container(format!("{key}-selected"))
                .layout(LayoutStyle {
                    position: Position::Absolute,
                    inset: Edges {
                        top: Some(0.0),
                        left: Some(0.0),
                        right: Some(0.0),
                        bottom: Some(0.0),
                    },
                    ..LayoutStyle::default()
                })
                .style(style),
        );
    }
    container = container
        .child(icon(format!("{key}-kind"), glyph, ICON, tint))
        .child(text)
        .child(
            line(format!("{key}-size"), size, fonts::BODY_LG_BOLD, color::ON_SURFACE).layout(LayoutStyle {
                shrink: 0.0,
                ..LayoutStyle::default()
            }),
        );
    if checked {
        container = container.child(icon(format!("{key}-check"), Icon::Check, CHECK, tokens::ACCENT_LIGHT));
    }
    container
}

fn list(cx: &ViewCx, tool: Tool, state: &ToolState) -> Element<Msg> {
    let heights = state.row_heights(|_| ROW_HEIGHT);
    virtual_list(cx, keys::results(tool), "Results", state.rows.len(), ROW_HEIGHT)
        .row_heights(&heights)
        .build(|index| {
            let key = keys::result_row(tool, index);
            match state.rows.get(index) {
                Some(row) => guttered(&key, entry(tool, index, row, state.checked.contains(&row.path), &key)),
                None => Element::container(format!("{key}-missing")),
            }
        })
        .style(Style {
            fill: Some(Token::new(color::BACKGROUND)),
            ..Style::default()
        })
}

/// The parts of the screen above the list and the list; empty parts are left out.
pub fn parts(app: &Cedinia, cx: &ViewCx, tool: Tool, state: &ToolState, search: &FileSearchData) -> Vec<Element<Msg>> {
    let mut parts = vec![search_bar(app, cx, search)];
    if search.options_open {
        parts.push(options_row(search));
    }
    parts.push(chips_row(search));
    parts.push(selection_bar(state, search));
    if !state.rows.is_empty() {
        parts.push(list(cx, tool, state));
    }
    parts
}
