//! Custom Select / Unselect: a filter per column of the tool, checked rows are the
//! ones that match every enabled filter. Text filters take `*` wildcards; a filter starting with `>=`, `<=`, `>`, `<`
//! or `=` compares sizes in KB and numbers by value, dates as text (YYYY-MM-DD sorts as it reads).

use std::{borrow::Cow, path::MAIN_SEPARATOR};

use zelazo::{
    app::{Element, Key, ViewCx},
    ir::{
        Align, Dimension, Edges, FlexDirection, Justify, Layer, LayoutStyle, Overflow, Position, RevealFocus, Role,
        Size, TextOverflow,
        tokens::{color, radius, typography},
    },
    widgets::{ElementExt, text_input},
};

use crate::{
    Krokiet, Msg, Popup,
    data::{Column, Row, Tool},
    widgets::{
        controls::{accent_button, checkbox, dialog_button, field_look, focus_line, style, text, with_clear_button},
        tokens,
    },
};

/// The filters of each column and the options under them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CustomSelect {
    pub columns: Vec<(bool, String)>,
    pub case_sensitive: bool,
    pub leave_one: bool,
    pub save_restore: bool,
}

impl Default for CustomSelect {
    fn default() -> Self {
        Self {
            columns: Vec::new(),
            case_sensitive: false,
            leave_one: true,
            save_restore: false,
        }
    }
}

/// The focus and window of the last presented dialog frame.
pub(crate) struct FocusFrame {
    key: String,
    window: u64,
    scrolled: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CustomMsg {
    Open,
    FocusPresented(String, u64),
    Scrolled,
    Enable(usize),
    Filter(usize, String),
    CaseSensitive,
    LeaveOne,
    SaveRestore,
    /// Select (true) or Unselect (false) the matching rows.
    Apply(bool),
}

const WIDTH: f32 = 620.0;
const HEIGHT: f32 = 540.0;
const MIN_DIALOG_SIZE: f32 = 300.0;
const NAME: f32 = 180.0;
/// Krokiet's checkbox slot is 32 px wide, ours 18: the name starts this much further.
const NAME_INSET: f32 = 14.0;
const HEADER_GAP: f32 = 32.0;
const FILTER_PADDING: f32 = 12.0;
const FULL_PATH: &str = "Full Path";

fn wildcard(pattern: &str, value: &str) -> bool {
    let parts: Vec<&str> = pattern.split('*').collect();
    let (Some(first), Some(last)) = (parts.first(), parts.last()) else {
        return pattern == value;
    };
    if parts.len() == 1 {
        return pattern == value;
    }
    let Some(mut rest) = value.strip_prefix(first) else {
        return false;
    };
    for middle in parts.iter().skip(1).take(parts.len() - 2) {
        match rest.find(middle) {
            Some(at) => rest = rest.get(at + middle.len()..).unwrap_or_default(),
            None => return false,
        }
    }
    rest.ends_with(last)
}

/// A number from the start of a value: a size in KB, or a plain number.
fn amount(value: &str) -> Option<f64> {
    let mut parts = value.split_whitespace();
    let number: f64 = parts.next()?.parse().ok()?;
    Some(match parts.next() {
        Some("B") => number / 1024.0,
        Some("MiB") => number * 1024.0,
        Some("GiB") => number * 1024.0 * 1024.0,
        _ => number,
    })
}

/// `DD-MM-YYYY[ time]` as `YYYY-MM-DD[ time]`, which sorts as a date; anything else unchanged.
fn iso_date(operand: &str) -> String {
    let (date, time) = operand
        .split_once(' ')
        .map_or((operand, ""), |(date, time)| (date, time));
    let parts: Vec<&str> = date.split('-').collect();
    match parts.as_slice() {
        [day, month, year] if day.len() == 2 && month.len() == 2 && year.len() == 4 => {
            format!("{year}-{month}-{day} {time}").trim_end().to_owned()
        }
        _ => operand.to_owned(),
    }
}

/// The columns Krokiet filters as numbers or dates; the others take `>`, `<` and `=` as plain text.
fn compares(column: Column) -> bool {
    matches!(
        column,
        Column::Size
            | Column::ModificationDate
            | Column::Similarity
            | Column::Dimensions
            | Column::Duration
            | Column::Bitrate
            | Column::Fps
            | Column::Length
            | Column::ExifTags
    )
}

fn matches(filter: &str, value: &str, case_sensitive: bool, operators: bool) -> bool {
    let filter = filter.trim();
    for operator in [">=", "<=", ">", "<", "="] {
        if !operators {
            break;
        }
        if let Some(operand) = filter.strip_prefix(operator) {
            let operand = iso_date(operand.trim());
            let operand = operand.as_str();
            let ordering = match (amount(value), operand.parse::<f64>()) {
                (Some(value), Ok(operand)) => value.partial_cmp(&operand),
                _ => Some(value.cmp(operand)),
            };
            return ordering.is_some_and(|ordering| match operator {
                ">=" => ordering.is_ge(),
                "<=" => ordering.is_le(),
                ">" => ordering.is_gt(),
                "<" => ordering.is_lt(),
                _ => ordering.is_eq(),
            });
        }
    }
    let fold = |text: &str| -> String {
        if case_sensitive {
            text.to_owned()
        } else {
            text.to_lowercase()
        }
    };
    wildcard(&fold(filter), &fold(value))
}

/// The tool column behind each filter row (`None` is the full path); Krokiet lists the size after the path.
fn filter_order(tool: Tool) -> Vec<Option<usize>> {
    let columns = tool.columns();
    let mut order: Vec<usize> = (0..columns.len()).collect();
    if let Some(at) = columns.iter().position(|(column, _)| *column == Column::Size) {
        order.remove(at);
        let path = columns.iter().position(|(column, _)| *column == Column::Path);
        let target = path.map_or(at, |path| {
            order.iter().position(|index| *index == path).map_or(at, |p| p + 1)
        });
        order.insert(target.min(order.len()), at);
    }
    std::iter::once(None).chain(order.into_iter().map(Some)).collect()
}

fn full_path(row: &Row, tool: Tool) -> String {
    let columns = tool.columns();
    let at = |wanted: &[Column]| columns.iter().position(|(column, _)| wanted.contains(column));
    let name = at(&[Column::FileName, Column::FolderName]).map_or(Cow::Borrowed(""), |index| row.value(index));
    let path = at(&[Column::Path]).map_or(Cow::Borrowed(""), |index| row.value(index));
    if path.is_empty() {
        name.into_owned()
    } else {
        format!("{}{MAIN_SEPARATOR}{name}", path.trim_end_matches(MAIN_SEPARATOR))
    }
}

impl CustomSelect {
    /// Filter 0 is the full path (path and name joined); filter `n` is column `n - 1` of the tool.
    fn matches(&self, row: &Row, tool: Tool) -> bool {
        let order = filter_order(tool);
        let enabled: Vec<_> = self
            .columns
            .iter()
            .enumerate()
            .filter(|(_, (on, filter))| *on && !filter.is_empty())
            .collect();
        !enabled.is_empty()
            && enabled.iter().all(|(column, (_, filter))| {
                let at = order.get(*column).copied().flatten();
                let value: Cow<'_, str> = match at {
                    Some(index) => row.value(index),
                    None => Cow::Owned(full_path(row, tool)),
                };
                let columns = tool.columns();
                let operators = at
                    .and_then(|index| columns.get(index))
                    .is_some_and(|(column, _)| compares(*column));
                matches(filter, &value, self.case_sensitive, operators)
            })
    }
}

impl Krokiet {
    pub(crate) fn custom_select(&mut self, msg: CustomMsg) {
        let custom = &mut self.custom;
        match msg {
            CustomMsg::Open => {
                let wanted = self.tool.columns().len() + 1;
                let restored = self.source == crate::DataSource::Real
                    && custom.save_restore
                    && crate::custom_state::default_file()
                        .is_some_and(|path| crate::custom_state::restore(&path, self.tool, wanted, custom));
                if !restored && (custom.columns.len() != wanted || !custom.save_restore) {
                    custom.columns = vec![(false, String::new()); wanted];
                }
                self.custom_focus_frame = None;
                self.popup = Some(Popup::CustomSelect);
            }
            CustomMsg::FocusPresented(key, window) => {
                let scrolled = self
                    .custom_focus_frame
                    .as_ref()
                    .is_some_and(|last| last.key == key && last.scrolled);
                self.custom_focus_frame = Some(FocusFrame { key, window, scrolled });
            }
            CustomMsg::Scrolled => {
                if let Some(frame) = &mut self.custom_focus_frame {
                    frame.scrolled = true;
                }
            }
            CustomMsg::Enable(column) => {
                if let Some((on, _)) = custom.columns.get_mut(column) {
                    *on = !*on;
                }
            }
            CustomMsg::Filter(column, filter) => {
                if let Some((_, value)) = custom.columns.get_mut(column) {
                    *value = filter;
                }
            }
            CustomMsg::CaseSensitive => custom.case_sensitive = !custom.case_sensitive,
            CustomMsg::LeaveOne => custom.leave_one = !custom.leave_one,
            CustomMsg::SaveRestore => {
                custom.save_restore = !custom.save_restore;
                if self.source == crate::DataSource::Real
                    && let Err(error) = crate::krokiet_config::write_custom_select_restore(0, custom.save_restore)
                {
                    self.messages.push(error);
                }
            }
            CustomMsg::Apply(select) => {
                let custom = self.custom.clone();
                if self.source == crate::DataSource::Real
                    && custom.save_restore
                    && let Some(path) = crate::custom_state::default_file()
                    && let Err(error) = crate::custom_state::store(&path, self.tool, &custom)
                {
                    self.messages.push(error);
                }
                let (tool, grouped) = (self.tool, self.tool.has_groups());
                if let Some(rows) = self.rows_mut() {
                    apply(rows, &custom, select, grouped, tool);
                }
                self.popup = None;
            }
        }
    }
}

fn apply(rows: &mut [Row], custom: &CustomSelect, select: bool, grouped: bool, tool: Tool) {
    let matching = |row: &Row| !row.header && row.checked != select && custom.matches(row, tool);
    if !(select && custom.leave_one && grouped) {
        for row in rows.iter_mut().filter(|row| matching(row)) {
            row.checked = select;
        }
        return;
    }
    for range in crate::selection::groups(rows) {
        let Some(group) = rows.get_mut(range) else {
            continue;
        };
        let mut changing: Vec<usize> = (0..group.len())
            .filter(|index| group.get(*index).is_some_and(matching))
            .collect();
        let unchecked = group.iter().filter(|row| !row.checked).count();
        if unchecked == changing.len() {
            changing.pop();
        }
        for index in changing {
            if let Some(row) = group.get_mut(index) {
                row.checked = true;
            }
        }
    }
}

fn option(key: &str, label: &str, on: bool, msg: Msg) -> Element<Msg> {
    Element::container(key.to_owned())
        .layout(LayoutStyle {
            gap: 10.0,
            align_items: Align::Center,
            ..LayoutStyle::default()
        })
        .child(checkbox(&format!("{key}-box"), label, on, msg))
        .child(text(format!("{key}-label"), label, typography::BODY, color::ON_SURFACE))
}

/// The example a column's empty filter shows, by the kind of value in it.
const fn placeholder(column: Option<Column>) -> &'static str {
    let Some(column) = column else {
        return "/home/user/*.rs  or  *backup*";
    };
    match column {
        Column::Size | Column::Bitrate | Column::Fps | Column::Year | Column::Similarity => ">= 1024  or  < 512",
        Column::ModificationDate => ">= 2020-01-01 12:00 or 12:00 or < 30-12-2025",
        _ => "name*  or  *.rs",
    }
}

fn field_layout(width: f32) -> LayoutStyle {
    let max_width = if width < MIN_DIALOG_SIZE {
        Dimension::Px((width - 2.0 * (crate::confirm::DIALOG_BORDER_WIDTH + FILTER_PADDING)).max(0.0))
    } else {
        Dimension::Auto
    };
    LayoutStyle {
        grow: 1.0,
        basis: Dimension::Px(NAME),
        min_size: Size {
            width: Dimension::Px(0.0),
            height: Dimension::Auto,
        },
        max_size: Size {
            width: max_width,
            height: Dimension::Auto,
        },
        direction: FlexDirection::Column,
        ..LayoutStyle::default()
    }
}

fn column_row(
    cx: &ViewCx,
    width: f32,
    index: usize,
    column: Option<Column>,
    (on, filter): &(bool, String),
) -> Element<Msg> {
    let key = format!("custom-column-{index}");
    let name = match column {
        None => FULL_PATH.to_owned(),
        Some(Column::Size) => format!("{} [KB]", Column::Size.as_str()),
        Some(column) => column.as_str().to_owned(),
    };
    let name = name.as_str();
    let input = text_input(cx, &key, format!("Filter of {name}"), filter.clone())
        .placeholder(placeholder(column))
        // The wrapping row determines the field width.
        .width_chars(1)
        .look(field_look(*on))
        .disabled(!on)
        .build()
        .on_input(move |value| Msg::Custom(CustomMsg::Filter(index, value)))
        .style(style(
            Some(if *on { tokens::FIELD } else { tokens::FIELD_DISABLED }),
            Some(if *on {
                tokens::DIALOG_FIELD_BORDER
            } else {
                tokens::FIELD_BORDER_DISABLED
            }),
            Some(radius::SM),
        ));
    let input = with_clear_button(
        cx,
        &key,
        (false, *on && !filter.is_empty()),
        Msg::cleared(&key, Msg::Custom(CustomMsg::Filter(index, String::new()))),
        input,
    );
    let input = focus_line(cx, &key, false, input);
    Element::container(format!("{key}-row"))
        .layout(LayoutStyle {
            wrap: true,
            gap: 4.0,
            align_items: Align::Center,
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .child(checkbox(
            &format!("{key}-on"),
            name,
            *on,
            Msg::Custom(CustomMsg::Enable(index)),
        ))
        .child(
            Element::container(format!("{key}-name"))
                .layout(LayoutStyle {
                    size: Size {
                        width: Dimension::Px(NAME + NAME_INSET),
                        height: Dimension::Auto,
                    },
                    padding: Edges {
                        left: NAME_INSET,
                        ..Edges::all(0.0)
                    },
                    shrink: 0.0,
                    ..LayoutStyle::default()
                })
                .child(text(
                    format!("{key}-label"),
                    name,
                    typography::BODY,
                    if *on {
                        color::ON_SURFACE
                    } else {
                        color::ON_SURFACE_MUTED
                    },
                )),
        )
        .child(
            Element::container(format!("{key}-field"))
                .layout(field_layout(width))
                .child(input),
        )
}

fn hint(key: &str, content: &str) -> Element<Msg> {
    text(key, content, tokens::SMALL, tokens::HINT)
}

fn details(custom: &CustomSelect, grouped: bool, option_width: Dimension) -> [Element<Msg>; 3] {
    let hints = Element::container("custom-hints")
        .layout(LayoutStyle {
            direction: FlexDirection::Column,
            gap: 2.0,
            padding: Edges::all(6.0),
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .style(style(Some(tokens::DIALOG_TITLE), Some(tokens::DIALOG_BORDER), None))
        .child(hint(
            "custom-hint-text",
            "Text columns: wildcards  *name*  /home/*  *.rs",
        ))
        .child(hint(
            "custom-hint-number",
            "Size [KB] / numeric columns: >= 2048  < 512  = 0  (operators: >=  <=  >  <  =)",
        ))
        .child(hint(
            "custom-hint-date",
            "Date columns: DD-MM-YYYY or YYYY-MM-DD, optional time HH:MM:SS  e.g.  >= 2020-01-01  or  < 31-12-2022 23:59:59",
        ));
    let mut options = Element::container("custom-options")
        .layout(LayoutStyle {
            wrap: true,
            gap: 12.0,
            align_items: Align::Center,
            min_size: Size {
                width: Dimension::Auto,
                height: Dimension::Px(36.0),
            },
            max_size: Size {
                width: option_width,
                height: Dimension::Auto,
            },
            padding: Edges::symmetric(9.0, FILTER_PADDING),
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .child(option(
            "custom-case",
            "Case sensitive",
            custom.case_sensitive,
            Msg::Custom(CustomMsg::CaseSensitive),
        ));
    if grouped {
        options = options.child(option(
            "custom-leave-one",
            "Select all items except one, in each group",
            custom.leave_one,
            Msg::Custom(CustomMsg::LeaveOne),
        ));
    }
    let save_restore = Element::container("custom-save-row")
        .layout(LayoutStyle {
            align_items: Align::Center,
            min_size: Size {
                width: Dimension::Auto,
                height: Dimension::Px(36.0),
            },
            max_size: Size {
                width: option_width,
                height: Dimension::Auto,
            },
            padding: Edges::symmetric(9.0, FILTER_PADDING),
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .child(option(
            "custom-save",
            "Save and restore filter data",
            custom.save_restore,
            Msg::Custom(CustomMsg::SaveRestore),
        ));
    [hints, options, save_restore]
}

fn filters(app: &Krokiet, cx: &ViewCx, tool: Tool, width: f32) -> Element<Msg> {
    let custom = &app.custom;
    let names = tool.columns();
    let rows = filter_order(tool)
        .into_iter()
        .map(|index| index.and_then(|index| names.get(index)).map(|(column, _)| *column))
        .zip(&custom.columns)
        .enumerate()
        .map(|(index, (column, state))| column_row(cx, width, index, column, state));
    let header = Element::container("custom-header")
        .layout(LayoutStyle {
            wrap: true,
            gap: 4.0,
            align_items: Align::Center,
            padding: Edges::symmetric(4.0, 0.0),
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .child(Element::container("custom-header-gap").layout(LayoutStyle {
            size: Size {
                width: Dimension::Px(HEADER_GAP),
                height: Dimension::Auto,
            },
            shrink: 0.0,
            ..LayoutStyle::default()
        }))
        .child(
            Element::container("custom-header-column")
                .layout(LayoutStyle {
                    size: Size {
                        width: Dimension::Px(NAME),
                        height: Dimension::Auto,
                    },
                    shrink: 0.0,
                    ..LayoutStyle::default()
                })
                .child(hint("custom-header-column-text", "Column")),
        )
        .child(hint("custom-header-filter", "Filter value (wildcard / regex)").layout(field_layout(width)));
    Element::container("custom-columns")
        .layout(LayoutStyle {
            direction: FlexDirection::Column,
            gap: 2.0,
            padding: Edges::symmetric(4.0, FILTER_PADDING),
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .child(header)
        .with_children(rows)
}

fn title() -> Element<Msg> {
    Element::container("custom-title")
        .layout(LayoutStyle {
            justify: Justify::Center,
            padding: Edges::symmetric(8.0, 32.0),
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .style(style(Some(tokens::DIALOG_TITLE), None, None))
        .child(text(
            "custom-title-text",
            "Custom Select / Unselect",
            tokens::BOLD,
            color::ON_SURFACE,
        ))
        .child(crate::confirm::close_in_title("custom-close"))
}

fn footer(max_width: Dimension) -> Element<Msg> {
    let fit = |button: Element<Msg>| {
        if max_width == Dimension::Auto {
            return button;
        }
        // The scroll content can be wider than its viewport. Each action must still fit when focused.
        button.map_node(|mut node| {
            node.layout.max_size.width = max_width;
            node.layout.min_size.height = node.layout.size.height;
            node.layout.size.height = Dimension::Auto;
            for label in node.children.iter_mut().filter(|child| child.role == Role::Label) {
                label.layout.min_size.width = Dimension::Px(0.0);
                label.style = std::mem::take(&mut label.style).text_overflow(TextOverflow::BreakWords);
            }
            node
        })
    };
    Element::container("custom-footer")
        .layout(LayoutStyle {
            wrap: true,
            align_items: Align::Center,
            gap: 8.0,
            padding: Edges::all(8.0),
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .style(style(Some(tokens::DIALOG_FOOTER), None, None))
        .child(fit(accent_button(
            "custom-select",
            "Select",
            Msg::Custom(CustomMsg::Apply(true)),
        )))
        .child(fit(dialog_button(
            "custom-unselect",
            None,
            "Unselect",
            true,
            Msg::Custom(CustomMsg::Apply(false)),
        )))
        .child(Element::container("custom-footer-gap").layout(LayoutStyle {
            grow: 1.0,
            ..LayoutStyle::default()
        }))
        .child(fit(dialog_button(
            "custom-cancel",
            None,
            "Cancel",
            true,
            Msg::ClosePopup,
        )))
}

pub fn view(app: &Krokiet, cx: &ViewCx, tool: Tool) -> Element<Msg> {
    let (window_width, window_height) = cx.window_size();
    let window = (u64::from(window_width.to_bits()) << 32) | u64::from(window_height.to_bits());
    // App zoom can leave less than the minimum window in layout units. In that case the whole dialog scrolls.
    let scroll_all = window_width.min(window_height) < MIN_DIALOG_SIZE;
    let margin = if scroll_all { 0.0 } else { crate::confirm::SCRIM_MARGIN };
    let width = (window_width - 2.0 * margin).clamp(0.0, WIDTH);
    let height = (window_height - 2.0 * margin).clamp(0.0, HEIGHT);
    let focused = cx.focused().filter(|focus| focus.key.starts_with("custom-"));
    let previous_frame = app.custom_focus_frame.as_ref();
    let last_frame = focused
        .as_ref()
        .and_then(|focus| previous_frame.filter(|last| last.key == focus.key));
    let mut reveal = RevealFocus::ByKeyboard;
    if let Some(focus) = &focused {
        let keyboard = cx.shows_focus_on(focus.key);
        let resized =
            previous_frame.is_some_and(|last| last.window != window) && last_frame.is_none_or(|last| !last.scrolled);
        if keyboard || resized {
            // Leave room for the dialog's clipped border, without revealing a checkbox under a pointer press.
            reveal = RevealFocus::NearestWithRoom;
            // Reveal the whole option when the viewport can fit it.
            let option = if width < MIN_DIALOG_SIZE
                && width.min(height) >= MIN_DIALOG_SIZE / 2.0
                && matches!(
                    focus.key,
                    "custom-case-box" | "custom-leave-one-box" | "custom-save-box"
                ) {
                Some(focus.key.trim_end_matches("-box"))
            } else {
                None
            };
            if keyboard && let Some(option) = option {
                cx.reveal_on_show(option);
            }
            // A resize can move a focused control. Follow it until the user scrolls the body.
            // Ordinary focus changes use Zelazo's native keyboard reveal policy.
            if resized {
                cx.reveal_on_request(option.unwrap_or(focus.key), window);
            }
        }
    }
    let scroll = Element::new("custom-body", Role::ScrollView)
        .layout(LayoutStyle {
            direction: FlexDirection::Column,
            overflow_x: Overflow::Scroll,
            overflow_y: Overflow::Scroll,
            grow: 1.0,
            ..LayoutStyle::default()
        })
        .reveals_focus(reveal);
    // While the same focus and window are already presented, body scrolling is the user's choice.
    // The framework also sends Scroll for focus reveals, before the new frame's InView event.
    let scroll = if last_frame.is_some_and(|last| last.window == window && !last.scrolled) {
        scroll.on_scroll(|_, _| Msg::Custom(CustomMsg::Scrolled))
    } else {
        scroll
    };
    let dialog = Element::new("custom-dialog", Role::Dialog)
        .named("Custom Select / Unselect")
        .layout(LayoutStyle {
            direction: FlexDirection::Column,
            overflow_x: Overflow::Clip,
            overflow_y: Overflow::Clip,
            size: Size {
                width: Dimension::Px(WIDTH),
                height: Dimension::Px(HEIGHT),
            },
            max_size: Size {
                width: Dimension::Percent(100.0),
                height: Dimension::Percent(100.0),
            },
            ..LayoutStyle::default()
        })
        .style(
            style(Some(tokens::DIALOG_BODY), Some(tokens::DIALOG_BORDER), Some(radius::LG))
                .border_width(crate::confirm::DIALOG_BORDER_WIDTH),
        )
        .on_key(|key, _| (key == Key::Escape).then_some(Msg::ClosePopup));
    let filters = filters(app, cx, tool, width);
    let option_width = if width < MIN_DIALOG_SIZE {
        Dimension::Px((width - 2.0 * crate::confirm::DIALOG_BORDER_WIDTH).max(0.0))
    } else {
        Dimension::Auto
    };
    let details = details(&app.custom, tool.has_groups(), option_width);
    let dialog = if scroll_all {
        let footer_width = Dimension::Px((width - 2.0 * crate::confirm::DIALOG_BORDER_WIDTH).max(0.0));
        let content = Element::container("custom-content")
            .layout(LayoutStyle {
                direction: FlexDirection::Column,
                min_size: Size {
                    width: Dimension::Px(240.0),
                    height: Dimension::Auto,
                },
                shrink: 0.0,
                ..LayoutStyle::default()
            })
            .child(title())
            .child(filters)
            .with_children(details)
            .child(footer(footer_width));
        dialog.child(scroll.child(content))
    } else {
        let dialog = dialog.child(title());
        let body = scroll.child(filters);
        // Keep options in sight on tall windows. On shorter ones they scroll with the filters.
        let dialog = if height < HEIGHT {
            dialog.child(body.with_children(details))
        } else {
            dialog.child(body).with_children(details)
        };
        dialog.child(footer(Dimension::Auto))
    };
    // Acknowledge every presented focus/size, including the frame before any control has focus.
    // The unfocused frame lets a click followed by a resize reveal the new focus without scrolling on the click.
    let key = focused.map_or_else(String::new, |focus| focus.key.to_owned());
    let border = crate::confirm::border_overlay(&format!("custom-dialog-{key}-{window}"))
        .on_in_view(0.0, move |visible| {
            visible.then(|| Msg::Custom(CustomMsg::FocusPresented(key.clone(), window)))
        });
    let dialog = dialog.child(border);
    Element::container("custom-scrim")
        .layer(Layer::Modal)
        .layout(LayoutStyle {
            position: Position::Absolute,
            inset: Edges {
                top: Some(0.0),
                right: Some(0.0),
                bottom: Some(0.0),
                left: Some(0.0),
            },
            padding: Edges::all(margin),
            align_items: Align::Center,
            justify: Justify::Center,
            ..LayoutStyle::default()
        })
        .style(style(Some(tokens::BACKDROP), None, None))
        .child(dialog)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filters_take_wildcards_and_comparisons() {
        assert!(matches("*.jpg", "IMG_0001.JPG", false, true));
        assert!(!matches("*.jpg", "IMG_0001.JPG", true, true));
        assert!(matches("/home/*/old", "/home/user/Documents/old", false, true));
        assert!(matches(">= 100", "117.19 KiB", false, true));
        assert!(!matches("< 100", "117.19 KiB", false, true));
        assert!(matches("< 2026-12-01", "2026-11-13 16:33:22", false, true));
        assert!(matches("report.pdf", "report.pdf", false, true));
        assert!(matches("> note", "> note", false, false));
        assert!(!matches("> note", "note", false, false));
        assert!(matches("< 31-12-2026", "2026-11-13 16:33:22", false, true));
        assert!(!matches(">= 01-12-2026", "2026-11-13 16:33:22", false, true));
    }

    fn two_groups() -> Vec<Row> {
        let file = |name: &str| Row::from_values(vec![String::new(), name.to_owned(), "/d".to_owned()]);
        vec![
            Row::header(),
            file("a.jpg"),
            file("b.jpg"),
            Row::header(),
            file("c.jpg"),
            file("d.txt"),
        ]
    }

    #[test]
    fn leave_one_keeps_the_last_match_only_in_groups_that_would_be_fully_checked() {
        let mut columns = vec![(false, String::new()); Tool::DuplicateFiles.columns().len() + 1];
        columns[1] = (true, "*.jpg".to_owned());
        columns[2] = (true, String::new());
        let custom = CustomSelect {
            columns,
            leave_one: true,
            ..CustomSelect::default()
        };
        let mut rows = two_groups();
        apply(&mut rows, &custom, true, true, Tool::DuplicateFiles);
        let checked: Vec<bool> = rows.iter().map(|row| row.checked).collect();
        assert_eq!(checked, [false, true, false, false, true, false]);
    }

    #[test]
    fn size_filter_comes_after_the_path() {
        let order = filter_order(Tool::DuplicateFiles);
        assert_eq!(order, [None, Some(1), Some(2), Some(0), Some(3)]);
    }
}
