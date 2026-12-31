//! Krokiet's `SelectableTableView`: a header of column titles with thin separators, then rows of 23 px with rounded
//! corners, a checkbox and the values; a group starts with a dark header row. Only the rows on screen are built, so a
//! million rows cost as much as a screenful. The keyboard and the mouse select rows as [`Navigation`] says.

use std::borrow::Cow;

use zelazo::{
    app::{Element, Key, Modifiers, ViewCx},
    behavior::visible_rows,
    ir::{
        Align, Cursor, Dimension, Edges, FlexDirection, LayoutStyle, Overflow, Position, Role, Shown, Size, State,
        tokens::{color, typography},
    },
    widgets::{RowBlock, with_tooltip},
};

use crate::widgets::{
    controls::{checkbox, fixed, icon_image, style, tinted_mask, verbatim, verbatim_line},
    icons::{Icon, Tint},
    navigation::{self, Navigation},
    table_drag::ResizeStep,
    tokens,
};

pub const ROW: f32 = 23.0;
/// A row's text sits one pixel lower than the centred line box.
const TEXT_NUDGE: f32 = 1.0;
/// The width of the checkbox column.
pub const CHECK: f32 = 35.0;
const HEADER: f32 = 30.0;
const GAP: f32 = 0.0;
/// Room a cell's text keeps from the cell's left edge, and from the right one together with the separator.
const CELL_PAD: f32 = 8.0;
const SEPARATOR_INSET: f32 = 7.0;
/// Room the list leaves on the right for its scroll bar.
const SCROLLBAR: f32 = 25.0;

/// A row the table shows and selects.
pub trait TableRow {
    fn is_header(&self) -> bool;
    fn is_checked(&self) -> bool;
    fn set_checked(&mut self, on: bool);
    fn is_selected(&self) -> bool;
    fn set_selected(&mut self, on: bool);
    /// How many values it has; a group separator has none, the header of a reference folder carries its original.
    fn values(&self) -> usize;
    fn value(&self, column: usize) -> Cow<'_, str>;
}

/// What the table's events become in the application.
pub struct TableMsgs<Msg> {
    pub check: fn(usize) -> Msg,
    pub click: fn(usize, Modifiers) -> Msg,
    pub open: fn(usize) -> Msg,
    /// A right click on a row, where on it.
    pub menu: fn(usize, f32, f32) -> Msg,
    /// A key for the list, with how many rows it shows at once.
    pub key: fn(Key, Modifiers, usize) -> Msg,
    /// A press on the title of column `index` (0 is the checkbox column): sort by it.
    pub sort: fn(usize) -> Msg,
    /// A step of dragging the separator after a column (Ctrl squeezes the other columns).
    pub resize: fn(ResizeStep) -> Msg,
    /// A middle click on the title of column `index`: lock or unlock its width. The number is the width the column
    /// should keep in its new state (a locked column holds pixels, an unlocked one a weight), so that neither it nor
    /// the other columns change size by the click.
    pub lock: fn(usize, f32) -> Msg,
}

/// How narrow a dragged column can get.
pub const MIN_COLUMN: f32 = 30.0;
/// How wide the grip on a column separator is (Krokiet's resize handle).
const GRIP: f32 = 10.0;
/// The room the title keeps clear at the right of its column, besides the 8 px at the left (Krokiet's `width - 12px`).
const LABEL_MARGIN: f32 = 12.0;
const LOCK_ICON: f32 = 12.0;
const SORT_ARROW: f32 = 8.0;
/// The gap between the sort arrow and the separator, as in Krokiet.
const SORT_ARROW_RIGHT: f32 = 6.0;
/// Measured against Krokiet's header lock (3 px right, 1 px lower there than here).
const LOCK_NUDGE_X: f32 = 3.0;
const LOCK_NUDGE_Y: f32 = 1.0;
const LOCK_SLOT: f32 = 16.0;
const ARROW_SLOT: f32 = 18.0;
const ICON_CELL: f32 = 16.0;

// Function pointers copy whatever `Msg` is; a derive would ask `Msg: Copy`.
impl<Msg> Clone for TableMsgs<Msg> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<Msg> Copy for TableMsgs<Msg> {}

/// One table: its key, its accessible name, its columns (title and width, the checkbox column first), its rows, where the keyboard is, and
/// the context menu open at a row, if one is.
pub struct Table<'a, R, Msg> {
    pub key: String,
    pub name: String,
    pub columns: Vec<(&'a str, f32)>,
    /// Which columns (the checkbox column first) have a locked width.
    pub locked: Vec<bool>,
    /// The column the rows are sorted by (the checkbox column is 0) and whether the order is descending.
    pub sorted: Option<(usize, bool)>,
    /// Whether the unlocked columns share the width of the window by their widths as weights.
    pub fill: bool,
    pub rows: &'a [R],
    pub nav: Navigation,
    pub msgs: TableMsgs<Msg>,
    pub menu: Option<(usize, Element<Msg>)>,
    /// A value column drawn as an icon instead of its text: the column (after the checkbox) and what its text means.
    pub icons: Option<(usize, fn(&str) -> Option<Icon>)>,
    /// The least width the list keeps, so that it does not shrink and scroll away from the mouse while a column of a
    /// fixed-width table is dragged narrower.
    pub hold_width: f32,
    /// A row drawn as under the pointer without it (a gallery cell).
    pub posed_hover: Option<usize>,
}

/// The layout measures a text a little wider than the caret offsets say; this much of the room stays free.
const FIT_SLACK: f32 = 1.0;

/// The one-character ellipsis a cut text ends with.
const ELLIPSIS: &str = "\u{2026}";

/// `content` cut to `width` with an ellipsis; whole when the view cannot measure.
pub fn elide(cx: &ViewCx, content: &str, width: f32, typography: &str) -> String {
    let key = cache_key(content, width, typography);
    if let Some(cut) = ELIDED.with(|cache| {
        cache
            .borrow()
            .get(&key)
            .filter(|(whole, _)| whole == content)
            .map(|(_, cut)| cut.clone())
    }) {
        return cut;
    }
    let Some(cut) = measure_cut(cx, content, width, typography) else {
        return content.to_owned();
    };
    ELIDED.with(|cache| {
        let mut cache = cache.borrow_mut();
        if cache.len() >= ELIDED_CAPACITY {
            cache.clear();
        }
        cache.insert(key, (content.to_owned(), cut.clone()));
    });
    cut
}

/// How many cut texts are kept: a view is built for every pointer move and shaping a text is what costs.
const ELIDED_CAPACITY: usize = 8192;

thread_local! {
    static ELIDED: std::cell::RefCell<std::collections::HashMap<u64, (String, String)>> = std::cell::RefCell::default();
}

fn cache_key(content: &str, width: f32, typography: &str) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    (content, width.to_bits(), typography).hash(&mut hasher);
    hasher.finish()
}

/// `None` when the view cannot measure the text.
fn measure_cut(cx: &ViewCx, content: &str, width: f32, typography: &str) -> Option<String> {
    let offsets = cx.caret_offsets(content, typography)?;
    if offsets.last().is_none_or(|end| *end + FIT_SLACK <= width) {
        return Some(content.to_owned());
    }
    let dots = cx
        .caret_offsets(ELLIPSIS, typography)
        .and_then(|dots| dots.last().copied())
        .unwrap_or(8.0);
    let keep = offsets
        .iter()
        .rposition(|offset| *offset + dots + FIT_SLACK <= width)
        .unwrap_or(0);
    let mut cut: String = content.chars().take(keep).collect();
    cut.push_str(ELLIPSIS);
    Some(cut)
}

fn cell<Msg>(key: String, width: f32, child: Element<Msg>) -> Element<Msg> {
    Element::container(key)
        .layout(LayoutStyle {
            size: fixed(width, ROW),
            padding: Edges::symmetric(0.0, CELL_PAD),
            align_items: Align::Center,
            overflow_x: Overflow::Clip,
            overflow_y: Overflow::Clip,
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .child(child)
}

/// Scales the unlocked columns (never the checkbox column) so that all of them take `available` together, as Krokiet's
/// header does: the widths they have are their weights, the pool they share is never smaller than [`MIN_COLUMN`] per
/// column (the list scrolls sideways then) and a single column is not clamped on its own.
pub fn fill_columns(columns: &mut [(&str, f32)], locked: &[bool], available: f32) -> f32 {
    let is_locked = |index: usize| index == 0 || locked.get(index).copied().unwrap_or(false);
    let fixed: f32 = columns
        .iter()
        .enumerate()
        .filter(|(index, _)| is_locked(*index))
        .map(|(_, (_, width))| *width)
        .sum();
    let (weights, count) = columns
        .iter()
        .enumerate()
        .filter(|(index, _)| !is_locked(*index))
        .fold((0.0, 0.0), |(sum, count), (_, (_, width))| (sum + *width, count + 1.0));
    let gaps = columns.len().saturating_sub(1) as f32 * GAP;
    if weights <= 0.0 {
        return 1.0;
    }
    let pool = (available - fixed - gaps).max(count * MIN_COLUMN);
    let scale = pool / weights;
    for (index, (_, width)) in columns.iter_mut().enumerate() {
        if !is_locked(index) {
            *width *= scale;
        }
    }
    scale
}

/// The width every column takes with the gaps between them: what the header and the rows need at least.
pub fn total_width(columns: &[(&str, f32)]) -> f32 {
    columns.iter().map(|(_, width)| width + GAP).sum::<f32>() - GAP
}

fn header<Msg: Clone + 'static>(
    cx: &ViewCx,
    key: &str,
    columns: &[(&str, f32)],
    (locked, sorted, scale, fill): (&[bool], Option<(usize, bool)>, f32, bool),
    msgs: TableMsgs<Msg>,
    hold_width: f32,
) -> Element<Msg> {
    // The header is as wide as the rows, which leave the room of the scroll bar free.
    let min_width = cx.viewport(key).map(|size| (size.width - SCROLLBAR).max(hold_width));
    // As in Krokiet, a column holds its title and, at its right edge, a 1 px separator.
    let titles = columns.iter().copied().enumerate().map(|(index, (title, width))| {
        let title_key = format!("{key}-column-{index}");
        let title = crate::widgets::i18n::tr(title).into_owned();
        let title = title.as_str();
        let is_locked = locked.get(index).copied().unwrap_or(false);
        let text_width = cx
            .caret_offsets(title, tokens::BOLD)
            .and_then(|offsets| offsets.last().copied())
            .unwrap_or(0.0);
        // As Krokiet's `TableHeaderLabel`: the title is clipped, the arrow and the lock go over free space at the right.
        let label_width = (width - LABEL_MARGIN).max(0.0);
        let arrow = sorted
            .filter(|(at, _)| *at == index && index > 0)
            .map(|(_, descending)| descending);
        let shows_arrow = arrow.is_some() && text_width + ARROW_SLOT <= label_width;
        let arrow_room = if shows_arrow { ARROW_SLOT } else { 0.0 };
        let shows_lock = is_locked && text_width + LOCK_SLOT + arrow_room <= label_width;
        let icon_at = |left: f32, size: f32, dy: f32| LayoutStyle {
            position: Position::Absolute,
            inset: Edges {
                left: Some(left),
                top: Some((HEADER - size) / 2.0 + dy),
                right: None,
                bottom: None,
            },
            size: fixed(size, size),
            ..LayoutStyle::default()
        };
        let title_box = Element::new(format!("{title_key}-title-box"), Role::ColumnHeader)
            .named(title.to_owned())
            .layout(LayoutStyle {
                grow: 1.0,
                align_items: Align::Center,
                padding: Edges {
                    left: CELL_PAD,
                    ..Edges::all(0.0)
                },
                overflow_x: Overflow::Clip,
                ..LayoutStyle::default()
            })
            .on_press((msgs.sort)(index))
            .with_children((index > 0).then(|| {
                verbatim(
                    format!("{title_key}-title"),
                    title.to_owned(),
                    tokens::BOLD,
                    color::ON_SURFACE,
                )
                .layout(LayoutStyle {
                    shrink: 0.0,
                    ..LayoutStyle::default()
                })
            }))
            .with_children(shows_lock.then(|| {
                icon_image(format!("{title_key}-lock"), Icon::Lock, LOCK_ICON, true).layout(icon_at(
                    CELL_PAD + label_width - LOCK_ICON - arrow_room - LOCK_NUDGE_X,
                    LOCK_ICON,
                    -LOCK_NUDGE_Y,
                ))
            }))
            .with_children(arrow.filter(|_| shows_arrow).map(|descending| {
                let icon = if descending {
                    Icon::SortDescending
                } else {
                    Icon::SortAscending
                };
                icon_image(format!("{title_key}-sort"), icon, SORT_ARROW, true).layout(icon_at(
                    CELL_PAD + label_width - SORT_ARROW - SORT_ARROW_RIGHT,
                    SORT_ARROW,
                    0.0,
                ))
            }));
        let title_box = if index > 0 {
            title_box.on_middle_press(move |_| (msgs.lock)(index, if is_locked { width / scale } else { width }))
        } else {
            title_box
        };
        Element::container(title_key.clone())
            .layout(LayoutStyle {
                size: fixed(width, HEADER),
                shrink: 0.0,
                ..LayoutStyle::default()
            })
            .child(title_box)
            .with_children((!fill || index + 1 < columns.len()).then(|| {
                Element::container(format!("{title_key}-separator"))
                    .layout(LayoutStyle {
                        size: fixed(1.0, HEADER - 2.0 * SEPARATOR_INSET),
                        margin: Edges {
                            top: SEPARATOR_INSET,
                            ..Edges::all(0.0)
                        },
                        shrink: 0.0,
                        ..LayoutStyle::default()
                    })
                    .style(style(Some(tokens::TABLE_DIVIDER), None, None))
            }))
    });
    let mut edge = 0.0;
    let grips: Vec<Element<Msg>> = columns
        .iter()
        .copied()
        .enumerate()
        .filter_map(|(index, (title, width))| {
            edge += width + GAP;
            let has_handle = index > 0 && (!fill || index + 1 < columns.len());
            has_handle.then(|| {
                let title = crate::widgets::i18n::tr(title).into_owned();
                // Centred on the separator so the cursor changes equally on both sides; the last one stays inside the header.
                Element::new(format!("{key}-column-{index}-grip"), Role::Slider)
                    .named(format!("Width of {title}"))
                    .state(State {
                        value: Some(zelazo::ir::Value::Number(f64::from(width))),
                        ..State::default()
                    })
                    .layout(LayoutStyle {
                        position: Position::Absolute,
                        inset: Edges {
                            top: Some(0.0),
                            left: Some(
                                (if index + 1 == columns.len() {
                                    edge - GRIP
                                } else {
                                    edge - GRIP / 2.0
                                })
                                .max(0.0),
                            ),
                            right: None,
                            bottom: None,
                        },
                        size: fixed(GRIP, HEADER),
                        ..LayoutStyle::default()
                    })
                    .cursor(Cursor::ColResize)
                    .on_drag(move |drag| {
                        (msgs.resize)(ResizeStep {
                            index,
                            dx: drag.dx,
                            ctrl: drag.modifiers.ctrl,
                            started: drag.started,
                            scale,
                            fill,
                            ended: false,
                        })
                    })
                    .on_drop(move |drag| {
                        (msgs.resize)(ResizeStep {
                            index,
                            dx: 0.0,
                            ctrl: drag.modifiers.ctrl,
                            started: false,
                            scale,
                            fill,
                            ended: true,
                        })
                    })
            })
        })
        .collect();
    Element::new(format!("{key}-header"), Role::Row)
        .style(style(Some(tokens::TABLE_HEADER), None, None))
        .layout(LayoutStyle {
            gap: GAP,
            size: Size {
                width: Dimension::Px(total_width(columns)),
                height: Dimension::Px(HEADER),
            },
            min_size: Size {
                width: min_width.map_or(Dimension::Auto, Dimension::Px),
                height: Dimension::Auto,
            },
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .with_children(titles)
        .with_children(grips)
        .child(
            Element::container(format!("{key}-header-line"))
                .layout(LayoutStyle {
                    position: Position::Absolute,
                    inset: Edges {
                        top: Some(HEADER - 1.0),
                        left: Some(0.0),
                        right: Some(0.0),
                        bottom: None,
                    },
                    size: Size {
                        width: Dimension::Auto,
                        height: Dimension::Px(1.0),
                    },
                    ..LayoutStyle::default()
                })
                .style(style(Some(tokens::TABLE_DIVIDER), None, None)),
        )
}

fn row_view<R: TableRow, Msg: Clone + 'static>(
    cx: &ViewCx,
    table: &Table<'_, R, Msg>,
    index: usize,
    row: &R,
    menu: Option<Element<Msg>>,
) -> Element<Msg> {
    let (key, msgs) = (&table.key, table.msgs);
    let row_key = format!("{key}-row-{index}");
    let header = row.is_header();
    let weight = if header { tokens::BOLD } else { typography::BODY };
    let fill = match (header, row.is_selected()) {
        (true, _) => tokens::GROUP_HEADER,
        (false, true) => tokens::ROW_SELECTED,
        (false, false) if index % 2 == 1 => tokens::ROW_ZEBRA,
        (false, false) => tokens::ROW,
    };
    let check_cell = Element::container(format!("{row_key}-check")).layout(LayoutStyle {
        size: fixed(table.columns.first().map_or(CHECK, |(_, width)| *width) - 5.0, ROW),
        align_items: Align::Center,
        shrink: 0.0,
        ..LayoutStyle::default()
    });
    let check_cell = if header {
        check_cell
    } else {
        check_cell.child(checkbox(
            &format!("{row_key}-checkbox"),
            &format!("Select row {index}"),
            row.is_checked(),
            (msgs.check)(index),
        ))
    };
    let mut values = Vec::new();
    for (column, (_, width)) in table.columns.iter().skip(1).enumerate().take(row.values()) {
        let value = row.value(column);
        let icon = table
            .icons
            .filter(|(at, _)| *at == column)
            .and_then(|(_, of)| of(&value));
        if let Some(icon) = icon {
            let icon_key = format!("{row_key}-cell-{column}-icon");
            let image = tinted_mask(icon_key.clone(), icon, Tint::Plain, ICON_CELL);
            values.push(cell(
                format!("{row_key}-cell-{column}"),
                *width,
                with_tooltip(cx, &icon_key, image, crate::widgets::i18n::tr(&value)),
            ));
            continue;
        }
        values.push(cell(
            format!("{row_key}-cell-{column}"),
            *width,
            // `elide` measures too little until the system font of a CJK name is loaded, so the text must not wrap on its own.
            verbatim_line(
                format!("{row_key}-cell-{column}-text"),
                elide(cx, &value, *width - 2.0 * CELL_PAD, weight),
                weight,
                color::ON_SURFACE,
            )
            .layout(LayoutStyle {
                margin: Edges {
                    top: 2.0 * TEXT_NUDGE,
                    ..Edges::all(0.0)
                },
                ..LayoutStyle::default()
            }),
        ));
    }
    let element = Element::new(row_key, if header { Role::Group } else { Role::ListItem })
        .named(if header {
            "Group".to_owned()
        } else {
            row.value(1).into_owned()
        })
        .state(State {
            selected: row.is_selected(),
            ..State::default()
        })
        .layout(LayoutStyle {
            padding: Edges {
                left: 5.0,
                right: 0.0,
                top: 0.0,
                bottom: 0.0,
            },
            size: Size {
                width: Dimension::Auto,
                height: Dimension::Px(ROW),
            },
            align_items: Align::Center,
            shrink: 0.0,
            overflow_x: Overflow::Clip,
            ..LayoutStyle::default()
        })
        .style(style(Some(fill), None, None))
        .child(check_cell)
        .child(
            Element::container(format!("{key}-row-{index}-values"))
                .layout(LayoutStyle {
                    gap: GAP,
                    align_items: Align::Center,
                    shrink: 0.0,
                    ..LayoutStyle::default()
                })
                .with_children(values),
        );
    if header && row.values() == 0 {
        return element;
    }
    let element = if !header && table.posed_hover == Some(index) {
        element.map_node(|mut node| {
            node.style = std::mem::take(&mut node.style).shown_as(Shown::Hovered);
            node
        })
    } else {
        element
    };
    let element = if header {
        element
    } else {
        element
            .cursor(Cursor::Arrow)
            .forward_focus(format!("{key}-list"))
            .on_pointer_down(move |press| (msgs.click)(index, press.modifiers))
            .on_double_press((msgs.open)(index))
    }
    .on_context_menu(move |press| (msgs.menu)(index, press.x, press.y));
    match menu {
        Some(menu) => element.child(menu),
        None => element,
    }
}

pub fn view<R: TableRow, Msg: Clone + 'static>(cx: &ViewCx, mut table: Table<'_, R, Msg>) -> Element<Msg> {
    let (rows, nav, msgs) = (table.rows, table.nav, table.msgs);
    let key = table.key.clone();
    let list_key = format!("{key}-list");
    let fill_room = table.fill.then(|| cx.viewport(&key)).flatten();
    // The list is as wide as its columns, so only the outer box says how much room there is.
    let scale = fill_room.map_or(1.0, |size| {
        fill_columns(&mut table.columns, &table.locked, size.width - SCROLLBAR)
    });
    let viewport = cx.viewport(&list_key).map_or(800.0, |size| size.height);
    let visible = visible_rows(
        rows.len(),
        f64::from(ROW),
        f64::from(viewport),
        cx.scroll(&list_key).y,
        10,
    );
    let block = RowBlock::new(visible.start, ROW);
    let page = (viewport / ROW) as usize;
    let mut list = Element::new(list_key.clone(), Role::List)
        .named(table.name.clone())
        .layout(LayoutStyle {
            direction: FlexDirection::Column,
            grow: 1.0,
            overflow_x: Overflow::Clip,
            size: Size {
                width: Dimension::Px(total_width(&table.columns).max(table.hold_width) + SCROLLBAR),
                height: Dimension::Px(0.0),
            },
            min_size: Size {
                width: Dimension::Percent(100.0),
                height: Dimension::Auto,
            },
            padding: Edges {
                left: 0.0,
                right: SCROLLBAR,
                top: 0.0,
                bottom: 0.0,
            },
            overflow_y: Overflow::Scroll,
            ..LayoutStyle::default()
        })
        .on_key(move |key, modifiers| navigation::wants(key, modifiers).then(|| (msgs.key)(key, modifiers, page)))
        .child(
            // Only the rows on screen exist as nodes; the content is as tall as all of them, and the block of built
            // rows sits where they belong, so a million results cost as much as a screenful.
            Element::container(format!("{key}-content"))
                .layout(LayoutStyle {
                    size: Size {
                        width: Dimension::Percent(100.0),
                        height: Dimension::Px(rows.len() as f32 * ROW),
                    },
                    shrink: 0.0,
                    ..LayoutStyle::default()
                })
                .child(
                    block.element(
                        format!("{key}-rows"),
                        visible
                            .filter_map(|index| rows.get(index).map(|row| (index, row)))
                            .map(|(index, row)| {
                                let menu = match table.menu.take() {
                                    Some((at, menu)) if at == index => Some(menu),
                                    other => {
                                        table.menu = other;
                                        None
                                    }
                                };
                                Element::container(format!("{key}-slot-{index}"))
                                    .layout(LayoutStyle {
                                        position: Position::Absolute,
                                        inset: Edges {
                                            top: Some(block.row_top(index)),
                                            left: Some(0.0),
                                            right: Some(0.0),
                                            bottom: None,
                                        },
                                        direction: FlexDirection::Column,
                                        size: Size {
                                            width: Dimension::Auto,
                                            height: Dimension::Px(ROW),
                                        },
                                        ..LayoutStyle::default()
                                    })
                                    .child(row_view(cx, &table, index, row, menu))
                            })
                            .collect(),
                    ),
                ),
        );
    if let (Some(last), true) = (nav.last, nav.reveal > 0) {
        let scrolled = cx.scroll(&list_key).y;
        list = list.scroll_to(
            nav.reveal,
            Navigation::reveal_offset(last, f64::from(ROW), f64::from(viewport), scrolled),
        );
    }
    Element::new(key.clone(), Role::Table)
        .layout(LayoutStyle {
            direction: FlexDirection::Column,
            grow: 1.0,
            // Wide tables scroll sideways, the header with the rows.
            overflow_x: Overflow::Scroll,
            ..LayoutStyle::default()
        })
        .child(header(
            cx,
            &key,
            &table.columns,
            (&table.locked, table.sorted, scale, table.fill),
            msgs,
            table.hold_width,
        ))
        .child(list)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A row for tests: a header or a file with one value.
    #[derive(Clone, Debug, PartialEq, Eq)]
    pub struct TestRow {
        pub header: bool,
        pub checked: bool,
        pub selected: bool,
    }

    impl TestRow {
        pub fn new(header: bool) -> Self {
            Self {
                header,
                checked: false,
                selected: false,
            }
        }
    }

    impl TableRow for TestRow {
        fn is_header(&self) -> bool {
            self.header
        }
        fn is_checked(&self) -> bool {
            self.checked
        }
        fn set_checked(&mut self, on: bool) {
            self.checked = on;
        }
        fn is_selected(&self) -> bool {
            self.selected
        }
        fn set_selected(&mut self, on: bool) {
            self.selected = on;
        }
        fn values(&self) -> usize {
            usize::from(!self.header)
        }
        fn value(&self, _column: usize) -> Cow<'_, str> {
            Cow::Borrowed(if self.header { "" } else { "file.txt" })
        }
    }
}
