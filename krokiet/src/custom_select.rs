//! Custom Select / Unselect: a filter per column of the tool, checked rows are the
//! ones that match every enabled filter. Text filters take `*` wildcards; a filter starting with `>=`, `<=`, `>`, `<`
//! or `=` compares sizes in KB and numbers by value, dates as text (YYYY-MM-DD sorts as it reads).

use std::{borrow::Cow, path::MAIN_SEPARATOR};

use zelazo::{
    app::{Element, Key, ViewCx},
    ir::{
        Align, Dimension, Edges, FlexDirection, Justify, Layer, LayoutStyle, Overflow, Position, Role, Size,
        tokens::{color, radius, typography},
    },
    widgets::{ElementExt, text_input},
};

use crate::{
    Krokiet, Msg, Popup,
    data::{Column, Row, Tool},
    widgets::{
        controls::{
            BUTTON_HEIGHT, accent_button, checkbox, dialog_button, field_look, focus_line, style, text,
            with_clear_button,
        },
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

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CustomMsg {
    Open,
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
const NAME: f32 = 180.0;
/// Krokiet's checkbox slot is 32 px wide, ours 18: the name starts this much further.
const NAME_INSET: f32 = 14.0;
const HEADER_GAP: f32 = 32.0;
const ROW_HEIGHT: f32 = 30.0;
/// Krokiet's 32 px field sits at the top of its 30 px row.
const FIELD_TOP_MARGIN: f32 = 2.0;
const HINTS_HEIGHT: f32 = 84.0;
const FOOTER_PADDING: f32 = 8.0;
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
                self.popup = Some(Popup::CustomSelect);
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

fn column_row(cx: &ViewCx, index: usize, column: Option<Column>, (on, filter): &(bool, String)) -> Element<Msg> {
    let key = format!("custom-column-{index}");
    let name = match column {
        None => FULL_PATH.to_owned(),
        Some(Column::Size) => format!("{} [KB]", Column::Size.as_str()),
        Some(column) => column.as_str().to_owned(),
    };
    let name = name.as_str();
    let input = text_input(cx, &key, format!("Filter of {name}"), filter.clone())
        .placeholder(placeholder(column))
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
            gap: 4.0,
            align_items: Align::Center,
            size: Size {
                width: Dimension::Auto,
                height: Dimension::Px(ROW_HEIGHT),
            },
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
                .layout(LayoutStyle {
                    grow: 1.0,
                    basis: Dimension::Px(0.0),
                    direction: FlexDirection::Column,
                    margin: Edges {
                        top: FIELD_TOP_MARGIN,
                        ..Edges::all(0.0)
                    },
                    ..LayoutStyle::default()
                })
                .child(input),
        )
}

fn bar(key: &str, fill: &'static str, height: f32) -> Element<Msg> {
    Element::container(key.to_owned())
        .layout(LayoutStyle {
            align_items: Align::Center,
            justify: Justify::Center,
            gap: 8.0,
            padding: Edges::symmetric(0.0, 10.0),
            size: Size {
                width: Dimension::Auto,
                height: Dimension::Px(height),
            },
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .style(style(Some(fill), None, None))
}

pub fn view(app: &Krokiet, cx: &ViewCx, tool: Tool) -> Element<Msg> {
    let custom = &app.custom;
    let names = tool.columns();
    let rows = filter_order(tool)
        .into_iter()
        .map(|index| index.and_then(|index| names.get(index)).map(|(column, _)| *column))
        .zip(&custom.columns)
        .enumerate()
        .map(|(index, (column, state))| column_row(cx, index, column, state));
    let hint = |key: &str, content: &str| text(key, content, tokens::SMALL, tokens::HINT);
    let hints = Element::container("custom-hints")
        .layout(LayoutStyle {
            direction: FlexDirection::Column,
            gap: 2.0,
            padding: Edges::all(6.0),
            size: Size {
                width: Dimension::Auto,
                height: Dimension::Px(HINTS_HEIGHT),
            },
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
    let mut options = bar("custom-options", tokens::DIALOG_BODY, 36.0)
        .layout(LayoutStyle {
            gap: 14.0,
            align_items: Align::Center,
            padding: Edges::symmetric(0.0, 10.0),
            size: Size {
                width: Dimension::Auto,
                height: Dimension::Auto,
            },
            min_size: Size {
                width: Dimension::Auto,
                height: Dimension::Px(36.0),
            },
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .child(option(
            "custom-case",
            "Case sensitive",
            custom.case_sensitive,
            Msg::Custom(CustomMsg::CaseSensitive),
        ));
    if tool.has_groups() {
        options = options.child(option(
            "custom-leave-one",
            "Select all items except one, in each group",
            custom.leave_one,
            Msg::Custom(CustomMsg::LeaveOne),
        ));
    }
    let save_restore = bar("custom-save-row", tokens::DIALOG_BODY, 36.0)
        .layout(LayoutStyle {
            align_items: Align::Center,
            padding: Edges::symmetric(0.0, 10.0),
            size: Size {
                width: Dimension::Auto,
                height: Dimension::Auto,
            },
            min_size: Size {
                width: Dimension::Auto,
                height: Dimension::Px(36.0),
            },
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .child(option(
            "custom-save",
            "Save and restore filter data",
            custom.save_restore,
            Msg::Custom(CustomMsg::SaveRestore),
        ));
    let header = bar("custom-header", tokens::DIALOG_BODY, 24.0)
        .layout(LayoutStyle {
            gap: 4.0,
            align_items: Align::Center,
            padding: Edges::symmetric(0.0, 10.0),
            size: Size {
                width: Dimension::Auto,
                height: Dimension::Px(24.0),
            },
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
        .child(hint("custom-header-filter", "Filter value (wildcard / regex)"));
    let footer = bar(
        "custom-footer",
        tokens::DIALOG_FOOTER,
        BUTTON_HEIGHT + 2.0 * FOOTER_PADDING,
    )
    .layout(LayoutStyle {
        align_items: Align::Center,
        gap: FOOTER_PADDING,
        padding: Edges::symmetric(0.0, FOOTER_PADDING),
        size: Size {
            width: Dimension::Auto,
            height: Dimension::Px(BUTTON_HEIGHT + 2.0 * FOOTER_PADDING),
        },
        shrink: 0.0,
        ..LayoutStyle::default()
    })
    .child(accent_button(
        "custom-select",
        "Select",
        Msg::Custom(CustomMsg::Apply(true)),
    ))
    .child(dialog_button(
        "custom-unselect",
        None,
        "Unselect",
        true,
        Msg::Custom(CustomMsg::Apply(false)),
    ))
    .child(Element::container("custom-footer-gap").layout(LayoutStyle {
        grow: 1.0,
        ..LayoutStyle::default()
    }))
    .child(dialog_button("custom-cancel", None, "Cancel", true, Msg::ClosePopup));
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
        .on_key(|key, _| (key == Key::Escape).then_some(Msg::ClosePopup))
        .child(
            bar("custom-title", tokens::DIALOG_TITLE, 34.0)
                .child(text(
                    "custom-title-text",
                    "Custom Select / Unselect",
                    tokens::BOLD,
                    color::ON_SURFACE,
                ))
                .child(crate::confirm::close_in_title("custom-close")),
        )
        .child(header)
        .child(
            Element::container("custom-columns")
                .layout(LayoutStyle {
                    direction: FlexDirection::Column,
                    gap: 2.0,
                    padding: Edges::symmetric(4.0, 10.0),
                    grow: 1.0,
                    overflow_y: Overflow::Scroll,
                    ..LayoutStyle::default()
                })
                .with_children(rows),
        )
        .child(hints)
        .child(options)
        .child(save_restore)
        .child(footer)
        .child(crate::confirm::border_overlay("custom-dialog"));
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
            padding: Edges::all(crate::confirm::SCRIM_MARGIN),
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
