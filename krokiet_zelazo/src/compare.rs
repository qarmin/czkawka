//! Compare of Similar Images (`image_compare.slint`): two pictures of a group side by side, their difference, a
//! split or one over the other, with the group's thumbnails under them. The pictures are made up (`pictures`).

use std::ops::Range;

use zelazo::app::Task;

use crate::{
    DataSource, Krokiet, Msg,
    compare_images::{self, Preview},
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

/// One picture of the group: its row, its file name and the values the info bar shows, and what to draw it by
/// once it is decoded (the made-up ones of the mock always are).
pub struct Picture<'a> {
    pub row: usize,
    pub name: String,
    pub path: String,
    pub source: Option<String>,
    /// The small copy of `source` for the strip of the group.
    pub thumbnail: Option<String>,
    pub size: (u32, u32),
    pub values: &'a Row,
}

/// The groups of the rows: the ranges of rows between headers.
pub fn groups(rows: &[Row]) -> Vec<Range<usize>> {
    selection::groups(rows)
}

pub fn pictures(app: &Krokiet, group: Range<usize>) -> Vec<Picture<'_>> {
    let rows = app.rows();
    group
        .filter_map(|index| rows.get(index).map(|row| (index, row)))
        .filter(|(_, row)| !row.header)
        .map(|(row, values)| {
            let name = pictures::name(values);
            let path = selection::full_path(Tool::SimilarImages, values);
            let (source, thumbnail, size) = match app.source {
                DataSource::Mock => (Some(pictures::source(&name)), None, (pictures::WIDTH, pictures::HEIGHT)),
                DataSource::Real => app
                    .compare_images
                    .preview(&path)
                    .map_or((None, None, (pictures::WIDTH, pictures::HEIGHT)), |preview| {
                        (Some(preview.source.clone()), preview.thumbnail.clone(), preview.size)
                    }),
            };
            Picture {
                row,
                name,
                path,
                source,
                thumbnail,
                size,
                values,
            }
        })
        .collect()
}

impl Krokiet {
    pub(crate) fn compare(&mut self, msg: CompareMsg) -> Task<Msg> {
        self.compare_step(msg);
        self.compare_fetch()
    }

    fn compare_step(&mut self, msg: CompareMsg) {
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
            let row = pictures(self, range).get(index).map(|picture| picture.row);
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
            CompareMsg::Back => {
                self.compare_state = None;
                self.compare_images.clear();
            }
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

    /// Decodes what the shown group lacks and, in the Diff view, makes the difference of the pair; the mock has
    /// made-up pictures and needs neither.
    fn compare_fetch(&mut self) -> Task<Msg> {
        let Some(state) = self.compare_state.filter(|_| self.source == DataSource::Real) else {
            return Task::none();
        };
        let range = groups(self.rows()).get(state.group).cloned().unwrap_or_default();
        let paths: Vec<String> = pictures(self, range).into_iter().map(|picture| picture.path).collect();
        let missing = self.compare_images.request(&paths);
        let generation = self.compare_images.generation;
        let mut tasks: Vec<Task<Msg>> = missing
            .into_iter()
            .map(|path| {
                Task::run(move || {
                    let preview = compare_images::load(&path);
                    Msg::CompareLoaded(generation, path, preview)
                })
            })
            .collect();
        if state.view == View::Diff
            && !self.compare_images.loading()
            && let (Some(left), Some(right)) = (paths.get(state.left), paths.get(state.right))
            && self.compare_images.preview(left).is_some()
            && self.compare_images.preview(right).is_some()
            && !self.compare_images.diff_started(left, right)
        {
            self.compare_images.start_diff(left, right);
            let (left, right) = (left.clone(), right.clone());
            tasks.push(Task::run(move || {
                let preview = compare_images::make_diff(&left, &right);
                Msg::CompareDiffMade(left, right, preview)
            }));
        }
        Task::batch(tasks)
    }

    pub(crate) fn compare_loaded(&mut self, generation: u64, path: String, preview: Option<Preview>) -> Task<Msg> {
        if generation != self.compare_images.generation || self.compare_state.is_none() {
            if !self.compare_images.wants(&path) {
                compare_images::forget(&path);
            }
            return Task::none();
        }
        self.compare_images.loaded(path, preview);
        self.compare_fetch()
    }

    pub(crate) fn compare_diff_made(&mut self, left: &str, right: &str, preview: Option<Preview>) {
        self.compare_images.finish_diff(left, right, preview);
    }

    /// The difference of the pair as the Diff view draws it: the made-up one of the mock, the computed one otherwise.
    pub(crate) fn diff_shown(&self, left: &Picture, right: &Picture) -> Option<Preview> {
        match self.source {
            DataSource::Mock => Some(Preview {
                source: pictures::diff_source(&left.name, &right.name),
                size: (pictures::WIDTH, pictures::HEIGHT),
                thumbnail: None,
            }),
            DataSource::Real => self.compare_images.diff_of(&left.path, &right.path).cloned(),
        }
    }
}
