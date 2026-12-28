//! The result list of a tool: Krokiet's selectable table over the rows of the mock, and what its keys and clicks do.

use std::{borrow::Cow, collections::HashMap};

use krokiet_zelazo_widgets::{
    navigation::KeyOutcome,
    table::{self, CHECK, Table, TableMsgs, TableRow},
    table_drag::{self, ResizeStep},
};
use zelazo::app::{Element, Key, Modifiers, ViewCx};

use crate::{
    Krokiet, Msg, Popup,
    data::{Row, Tool},
    options::{General, Switch},
    popups, selection,
};

impl TableRow for Row {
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
        self.len()
    }

    fn value(&self, column: usize) -> Cow<'_, str> {
        Self::value(self, column)
    }
}

const MSGS: TableMsgs<Msg> = TableMsgs {
    check: Msg::Check,
    click: Msg::RowClick,
    open: Msg::OpenRow,
    menu: |row, x, y| Msg::Open(Popup::Context { row, x, y }),
    key: Msg::ListKey,
    sort: Msg::SortColumn,
    resize: Msg::ResizeColumn,
    lock: |index, width| Msg::LockColumn(index, Some(width)),
};

/// The widths of each tool's columns once the user dragged one, and the column each tool is sorted by.
#[derive(Clone, Debug, PartialEq)]
pub struct Columns {
    widths: HashMap<Tool, Vec<f32>>,
    pub(crate) sorted: HashMap<Tool, (usize, bool)>,
    locked: HashMap<Tool, std::collections::HashSet<usize>>,
    drag: Option<ColumnDrag>,
}

/// The widths in pixels when the drag of a separator began and how far it went since.
#[derive(Clone, Debug, PartialEq)]
struct ColumnDrag {
    tool: Tool,
    base: Vec<f32>,
    moved: f32,
}

/// File Search lists the biggest entries first: its Size column (after the checkbox, type and name and folder).
const FILE_SEARCH_SIZE_COLUMN: usize = 4;

impl Default for Columns {
    fn default() -> Self {
        Self {
            widths: HashMap::new(),
            sorted: HashMap::from([(Tool::FileSearch, (FILE_SEARCH_SIZE_COLUMN, true))]),
            locked: HashMap::new(),
            drag: None,
        }
    }
}

impl Columns {
    /// The dragged widths by tool key, for a preset.
    pub fn export(&self) -> std::collections::BTreeMap<String, Vec<f32>> {
        self.widths
            .iter()
            .map(|(tool, widths)| (tool.key(), widths.clone()))
            .collect()
    }

    pub fn import(&mut self, stored: &std::collections::BTreeMap<String, Vec<f32>>) {
        self.widths = Tool::ALL
            .iter()
            .filter_map(|tool| {
                let widths = stored.get(&tool.key())?;
                (widths.len() == tool.columns().len() + 1).then(|| (*tool, widths.clone()))
            })
            .collect();
    }

    /// The locked columns by tool key, for a preset; only the tools whose locks differ from the default.
    pub fn export_locks(&self) -> std::collections::BTreeMap<String, Vec<usize>> {
        self.locked
            .iter()
            .map(|(tool, set)| {
                let mut columns: Vec<usize> = set.iter().copied().collect();
                columns.sort_unstable();
                (tool.key(), columns)
            })
            .collect()
    }

    pub fn import_locks(&mut self, stored: &std::collections::BTreeMap<String, Vec<usize>>) {
        self.locked = Tool::ALL
            .iter()
            .filter_map(|tool| {
                let columns = stored.get(&tool.key())?;
                let count = tool.columns().len() + 1;
                columns
                    .iter()
                    .all(|column| *column < count)
                    .then(|| (*tool, columns.iter().copied().collect()))
            })
            .collect();
    }

    fn locked_set(&self, tool: Tool) -> std::collections::HashSet<usize> {
        self.locked
            .get(&tool)
            .cloned()
            .unwrap_or_else(|| tool.default_locked().iter().copied().collect())
    }

    /// One flag per column of `of`, the checkbox column first.
    pub fn locked(&self, tool: Tool) -> Vec<bool> {
        let set = self.locked_set(tool);
        (0..=tool.columns().len()).map(|index| set.contains(&index)).collect()
    }

    /// The checkbox column, then the tool's own, at their widths.
    /// The width the columns had when a drag of this tool's separator began, zero when none is dragged.
    pub fn dragged_width(&self, tool: Tool) -> f32 {
        self.drag.as_ref().filter(|drag| drag.tool == tool).map_or(0.0, |drag| {
            table::total_width(&drag.base.iter().map(|width| ("", *width)).collect::<Vec<_>>())
        })
    }

    pub fn of(&self, tool: Tool) -> Vec<(&'static str, f32)> {
        let defaults = std::iter::once(("Selection", CHECK)).chain(
            tool.columns()
                .into_iter()
                .map(|(column, width)| (tool.column_title(column), width)),
        );
        match self.widths.get(&tool) {
            Some(widths) => defaults
                .zip(widths)
                .map(|((title, _), width)| (title, *width))
                .collect(),
            None => defaults.collect(),
        }
    }
}

pub fn view(app: &Krokiet, cx: &ViewCx, tool: Tool) -> Element<Msg> {
    let menu = match app.popup {
        Some(Popup::Context { row, x, y }) => Some((row, popups::context_menu(tool, row, (x, y)))),
        _ => None,
    };
    table::view(
        cx,
        Table {
            key: format!("results-{}", tool.key()),
            name: format!("{} results", tool.name()),
            columns: app.columns.of(tool),
            locked: app.columns.locked(tool),
            sorted: app.columns.sorted.get(&tool).copied(),
            fill: app.settings.is_on(Switch::General(General::FillColumnWidths)),
            rows: app.rows(),
            nav: app.nav,
            msgs: MSGS,
            menu,
            icons: (tool == Tool::FileSearch).then_some((0, crate::file_search::icon_of)),
            hold_width: app.columns.dragged_width(tool),
            posed_hover: None,
        },
    )
}

impl Krokiet {
    /// The first press on a title sorts by it descending, the next one ascending, and so on.
    pub(crate) fn sort_column(&mut self, index: usize) {
        if self.scanning().is_some() {
            return;
        }
        let tool = self.tool;
        let descending = self
            .columns
            .sorted
            .get(&tool)
            .is_none_or(|(at, descending)| *at != index || !descending);
        self.columns.sorted.insert(tool, (index, descending));
        if let Some(rows) = self.rows_mut() {
            selection::sort_by_column(tool, rows, index, descending);
        }
        self.nav = krokiet_zelazo_widgets::navigation::Navigation::default();
    }

    pub fn columns_locked(&self, tool: Tool) -> Vec<bool> {
        self.columns.locked(tool)
    }

    /// A step of dragging a separator: the widths follow the whole movement since the button went down, from the
    /// widths captured then, so Ctrl and going back through the start work as in Krokiet.
    pub(crate) fn resize_column(&mut self, step: ResizeStep) {
        if step.ended {
            self.columns.drag = None;
            return;
        }
        let tool = self.tool;
        // A locked column keeps its width against the window, but its own separator still moves it.
        let locked_columns = self.columns.locked_set(tool);
        let current: Vec<f32> = self.columns.of(tool).into_iter().map(|(_, width)| width).collect();
        let widths = self.columns.widths.entry(tool).or_insert(current);
        let locked: Vec<bool> = (0..widths.len()).map(|at| locked_columns.contains(&at)).collect();
        let to_pixels = |widths: &[f32]| -> Vec<f32> {
            widths
                .iter()
                .enumerate()
                .map(|(at, width)| {
                    if locked.get(at).copied().unwrap_or(false) || at == 0 {
                        *width
                    } else {
                        width * step.scale
                    }
                })
                .collect()
        };
        let drag = match self.columns.drag.take() {
            Some(drag) if !step.started && drag.tool == tool => drag,
            _ => ColumnDrag {
                tool,
                base: to_pixels(widths),
                moved: 0.0,
            },
        };
        let moved = drag.moved + step.dx;
        let pixels = if step.fill {
            table_drag::drag_divider(&drag.base, &locked, step.index, moved, step.ctrl)
        } else {
            table_drag::resize_alone(&drag.base, step.index, moved)
        };
        for (at, (width, pixel)) in widths.iter_mut().zip(&pixels).enumerate() {
            if at != 0 && step.scale > 0.0 {
                *width = if locked.get(at).copied().unwrap_or(false) {
                    *pixel
                } else {
                    pixel / step.scale
                };
            }
        }
        self.columns.drag = Some(ColumnDrag { moved, ..drag });
    }

    pub(crate) fn lock_column(&mut self, index: usize, keep_width: Option<f32>) {
        let tool = self.tool;
        let default = self.columns.locked_set(tool);
        let set = self.columns.locked.entry(tool).or_insert(default);
        if !set.remove(&index) {
            set.insert(index);
        }
        if let Some(width) = keep_width {
            let current: Vec<f32> = self.columns.of(tool).into_iter().map(|(_, width)| width).collect();
            if let Some(slot) = self.columns.widths.entry(tool).or_insert(current).get_mut(index) {
                *slot = width;
            }
        }
    }

    pub(crate) fn row_click(&mut self, index: usize, modifiers: Modifiers) {
        let mut nav = self.nav;
        if let Some(rows) = self.rows_mut() {
            nav.click(rows, index, modifiers);
        }
        self.nav = nav;
    }

    pub(crate) fn list_key(&mut self, key: Key, modifiers: Modifiers, page: usize) {
        let mut nav = self.nav;
        let outcome = self.rows_mut().map(|rows| nav.key(rows, key, modifiers, page));
        self.nav = nav;
        if let Some(KeyOutcome::Open(index)) = outcome {
            self.open_row(index);
        }
    }

    pub(crate) fn open_row(&mut self, index: usize) {
        if let Some(row) = self.rows().get(index).filter(|row| !row.header) {
            let path = selection::full_path(self.tool, row);
            self.open_path(&path);
        }
    }

    pub(crate) fn refresh_cache_info(&mut self) {
        if self.source == crate::DataSource::Real && self.settings.section == crate::settings::Section::Cache {
            self.settings.cache_info = Some(crate::cache_info::CacheInfo::read());
        }
    }

    pub(crate) fn open_settings_folder(&mut self, which: crate::cache_info::Folder) {
        match crate::cache_info::folder(which) {
            Some(path) => self.open_path(&path.to_string_lossy()),
            None => self.messages.push("No configuration folder".to_owned()),
        }
    }

    /// The mock opens nothing and says what Krokiet would open.
    pub(crate) fn open_path(&mut self, path: &str) {
        if self.source == crate::DataSource::Mock {
            self.messages.push(format!("Open {path}: not available in the mock"));
        } else if let Err(error) = crate::backend::files::open(std::path::Path::new(path)) {
            self.messages.push(error);
        }
    }
}
