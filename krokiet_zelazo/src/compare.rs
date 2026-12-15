//! Compare of Similar Images (`image_compare.slint`): two pictures of a group side by side, their difference, a
//! split or one over the other, with the group's thumbnails under them. The pictures are made up (`pictures`).

use std::ops::Range;

use crate::{
    Krokiet,
    data::{Row, Tool},
    pictures, selection,
};

/// How the two pictures are shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum View {
    SideBySide,
    Diff,
    Split,
    Overlay,
}

/// Which group is shown, which of its pictures are left and right, and how.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CompareState {
    pub group: usize,
    pub left: usize,
    pub right: usize,
    pub view: View,
    pub info: bool,
    /// Where the split line is, 0 to 1 of the width.
    pub split: f32,
    /// How much of the right picture shows over the left one, 0 to 1.
    pub alpha: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CompareMsg {
    Open,
    Back,
    Group(bool),
    Swap,
    Info,
    View(View),
    Left(usize),
    Right(usize),
    /// Flips the check of a picture, by its place in the group.
    Check(usize),
    Split(f32),
    Alpha(f32),
}

/// One picture of the group: its row, its file name and the values the info bar shows.
pub struct Picture<'a> {
    pub row: usize,
    pub name: String,
    pub values: &'a Row,
}

/// The groups of the rows: the ranges of rows between headers.
pub fn groups(rows: &[Row]) -> Vec<Range<usize>> {
    selection::groups(rows)
}

pub fn pictures(rows: &[Row], group: Range<usize>) -> Vec<Picture<'_>> {
    group
        .filter_map(|index| rows.get(index).map(|row| (index, row)))
        .filter(|(_, row)| !row.header)
        .map(|(row, values)| Picture {
            row,
            name: pictures::name(values),
            values,
        })
        .collect()
}

impl Krokiet {
    pub(crate) fn compare(&mut self, msg: CompareMsg) {
        if msg == CompareMsg::Open {
            let groups = groups(self.rows());
            let focused = self.nav.last.unwrap_or(0);
            let group = groups.iter().position(|range| range.contains(&focused)).unwrap_or(0);
            self.compare_state = Some(CompareState {
                group,
                left: 0,
                right: 1,
                view: View::SideBySide,
                info: false,
                split: 0.5,
                alpha: 0.5,
            });
            return;
        }
        let count = groups(self.rows()).len();
        if let CompareMsg::Check(index) = msg {
            let group = self.compare_state.map_or(0, |state| state.group);
            let range = groups(self.rows()).get(group).cloned().unwrap_or_default();
            let row = pictures(self.rows(), range).get(index).map(|picture| picture.row);
            if let (Some(row), Some(rows)) = (row, self.rows_mut())
                && let Some(row) = rows.get_mut(row)
            {
                row.checked = !row.checked;
            }
            return;
        }
        let Some(state) = self.compare_state.as_mut() else {
            return;
        };
        match msg {
            CompareMsg::Back => self.compare_state = None,
            CompareMsg::Group(next) => {
                let group = if next {
                    (state.group + 1).min(count.saturating_sub(1))
                } else {
                    state.group.saturating_sub(1)
                };
                (state.group, state.left, state.right) = (group, 0, 1);
            }
            CompareMsg::Swap => (state.left, state.right) = (state.right, state.left),
            CompareMsg::Info => state.info = !state.info,
            CompareMsg::View(view) => state.view = if state.view == view { View::SideBySide } else { view },
            CompareMsg::Left(index) if index != state.right => state.left = index,
            CompareMsg::Right(index) if index != state.left => state.right = index,
            CompareMsg::Left(_) | CompareMsg::Right(_) | CompareMsg::Open | CompareMsg::Check(_) => {}
            CompareMsg::Split(split) => state.split = split.clamp(0.0, 1.0),
            CompareMsg::Alpha(alpha) => state.alpha = alpha.clamp(0.0, 1.0),
        }
    }

    /// Compare is offered for Similar Images once there are results.
    pub(crate) fn compare_open(&self) -> bool {
        self.tool == Tool::SimilarImages && self.compare_state.is_some()
    }
}
