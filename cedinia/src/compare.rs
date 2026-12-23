//! Two pictures of one group side by side: which group and which two of its files are shown.

use zelazo::app::Task;

use crate::{Cedinia, Msg, ToolState, data::Tool, diff, i18n::ids};

/// The files of a group are needed in pairs.
const MIN_GROUP: usize = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Left,
    Right,
}

impl Side {
    pub const fn slug(self) -> &'static str {
        match self {
            Self::Left => "left",
            Self::Right => "right",
        }
    }
}

/// How the two pictures are shown.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mode {
    #[default]
    Side,
    Split,
    Overlay,
    Diff,
}

impl Mode {
    pub const ALL: [Self; 4] = [Self::Side, Self::Split, Self::Overlay, Self::Diff];

    pub const fn slug(self) -> &'static str {
        match self {
            Self::Side => "side",
            Self::Split => "split",
            Self::Overlay => "overlay",
            Self::Diff => "diff",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Side => ids::COMPARE_MODE_NORMAL,
            Self::Split => ids::COMPARE_MODE_SPLIT,
            Self::Overlay => ids::COMPARE_MODE_OVERLAY,
            Self::Diff => ids::COMPARE_MODE_DIFF,
        }
    }

    pub const fn has_slider(self) -> bool {
        matches!(self, Self::Split | Self::Overlay)
    }
}

/// Where the slider of the split and overlay modes starts.
const SLIDER_START: f64 = 0.5;

/// The state of the compare view; `left` and `right` are positions in the files of the group.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Compare {
    pub tool: Tool,
    pub group: usize,
    pub left: usize,
    pub right: usize,
    pub mode: Mode,
    /// The panel with the names, sizes and folders of the two files is open.
    pub info: bool,
    /// The split position or the opacity of the right picture, 0 to 1.
    pub slider: f64,
}

/// The groups of a grouped result list: the title and the indices of the files, in the order of the list.
pub fn groups(state: &ToolState) -> Vec<(&str, Vec<usize>)> {
    let mut groups: Vec<(&str, Vec<usize>)> = Vec::new();
    for (index, row) in state.rows.iter().enumerate() {
        if row.header {
            groups.push((row.title.as_str(), Vec::new()));
        } else if let Some(group) = groups.last_mut() {
            group.1.push(index);
        }
    }
    groups
}

/// What a delete in the gallery removes: checked images, groups with a checked image and groups where all are checked.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GalleryDeletion {
    pub images: usize,
    pub groups: usize,
    pub unsafe_groups: usize,
}

pub fn gallery_deletion(state: &ToolState) -> GalleryDeletion {
    let mut total = GalleryDeletion::default();
    for (_, files) in groups(state) {
        let checked = files
            .iter()
            .filter(|&&index| {
                state
                    .rows
                    .get(index)
                    .is_some_and(|row| state.checked.contains(&row.path))
            })
            .count();
        if checked > 0 {
            total.images += checked;
            total.groups += 1;
            if checked == files.len() {
                total.unsafe_groups += 1;
            }
        }
    }
    total
}

fn step(next: bool) -> i32 {
    if next { 1 } else { -1 }
}

/// Moves `value` by `delta` inside `0..len`; `None` at either end.
fn step_within(value: usize, delta: i32, len: usize) -> Option<usize> {
    let moved = usize::try_from(i64::try_from(value).ok()? + i64::from(delta)).ok()?;
    (moved < len).then_some(moved)
}

impl Compare {
    /// The file rows (list indices) shown on the left and on the right, when the group still has them.
    pub fn rows(&self, state: &ToolState) -> Option<(usize, usize)> {
        let groups = groups(state);
        let files = &groups.get(self.group)?.1;
        Some((*files.get(self.left)?, *files.get(self.right)?))
    }
}

impl Cedinia {
    /// Starts at the first group that has two files; `None` when no group does.
    pub(crate) fn start_compare(&mut self, tool: Tool) -> Task<Msg> {
        let first = self
            .scan_state(tool)
            .and_then(|state| groups(state).iter().position(|group| group.1.len() >= MIN_GROUP));
        match first {
            Some(group) => self.start_compare_group(tool, group),
            None => Task::none(),
        }
    }

    pub(crate) fn start_compare_group(&mut self, tool: Tool, group: usize) -> Task<Msg> {
        self.compare = Some(Compare {
            tool,
            group,
            left: 0,
            right: 1,
            mode: Mode::default(),
            info: false,
            slider: SLIDER_START,
        });
        self.compare_previews()
    }

    pub(crate) fn compare_group(&mut self, next: bool) -> Task<Msg> {
        let delta = step(next);
        let Some(compare) = self.compare else {
            return Task::none();
        };
        let Some(state) = self.scan_state(compare.tool) else {
            return Task::none();
        };
        let groups = groups(state);
        let mut group = compare.group;
        while let Some(moved) = step_within(group, delta, groups.len()) {
            group = moved;
            if groups.get(group).is_some_and(|group| group.1.len() >= MIN_GROUP) {
                self.compare = Some(Compare {
                    group,
                    left: 0,
                    right: 1,
                    ..compare
                });
                break;
            }
        }
        self.compare_previews()
    }

    /// Shows the file at `position` of the group on `side`; the other side keeps its file.
    pub(crate) fn compare_set(&mut self, side: Side, position: usize) -> Task<Msg> {
        if let Some(compare) = &mut self.compare {
            match side {
                Side::Left => compare.left = position,
                Side::Right => compare.right = position,
            }
        }
        self.compare_previews()
    }

    pub(crate) fn compare_info(&mut self) {
        if let Some(compare) = &mut self.compare {
            compare.info = !compare.info;
        }
    }

    pub(crate) fn compare_swap(&mut self) {
        if let Some(compare) = &mut self.compare {
            std::mem::swap(&mut compare.left, &mut compare.right);
        }
    }

    pub(crate) fn compare_mode(&mut self, mode: Mode) -> Task<Msg> {
        if let Some(compare) = &mut self.compare {
            compare.mode = mode;
        }
        self.compare_previews()
    }

    /// Makes the difference of the two pictures shown, unless it is made already.
    fn compare_diff(&self, tool: Tool, left: usize, right: usize) -> Task<Msg> {
        let paths = self
            .scan_state(tool)
            .and_then(|state| Some((state.rows.get(left)?.path.clone(), state.rows.get(right)?.path.clone())));
        let Some((left, right)) = paths else {
            return Task::none();
        };
        if self.diff.as_ref().is_some_and(|diff| diff.is_of(&left, &right)) {
            return Task::none();
        }
        let source = self.source;
        Task::run(move || Msg::Diff(diff::make(source, &left, &right)))
    }

    /// Makes the previews of the two files shown that do not have one yet.
    fn compare_previews(&self) -> Task<Msg> {
        let Some(compare) = self.compare else {
            return Task::none();
        };
        let Some((left, right)) = self.scan_state(compare.tool).and_then(|state| compare.rows(state)) else {
            return Task::none();
        };
        let diff = if compare.mode == Mode::Diff {
            self.compare_diff(compare.tool, left, right)
        } else {
            Task::none()
        };
        Task::batch([
            self.make_preview(compare.tool, left),
            self.make_preview(compare.tool, right),
            diff,
        ])
    }
}
