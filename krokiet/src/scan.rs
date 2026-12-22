//! A made-up scan: stages with czkawka's own labels, ticking on the application's clock, and the progress panel that
//! Krokiet shows under the list meanwhile (the stage, then the current stage and all stages as bars with percents).

use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

use zelazo::{
    app::Element,
    ir::{
        Align, Dimension, Edges, FlexDirection, Justify, LayoutStyle, Size,
        tokens::{color, radius, typography},
    },
};

use crate::{
    Msg,
    data::Tool,
    widgets::{
        controls::{style, text},
        tokens,
    },
};

pub const TICK: Duration = Duration::from_millis(50);
/// The made-up scan spends this many ticks on each segment of the stage bar; a tool with one segment takes longer.
const TICKS_PER_STAGE: u32 = 6;
const SINGLE_STAGE_TICKS: u32 = 2 * TICKS_PER_STAGE;
const FILES: u32 = 12;
/// The stage counts `czkawka_core` reports for these tools.
const DUPLICATE_STAGES: u32 = 8;
const SIMILAR_IMAGE_STAGES: u32 = 4;

/// What the progress panel shows: the stage line and the two bars.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stage {
    pub label: String,
    /// `None` while the stage has no measure of its own: Krokiet hides the current bar then.
    pub current_percent: Option<u32>,
    /// What the bar of the panel shows instead of `current_percent` when the stage knows how many bytes it has to read.
    pub current_size_percent: Option<u32>,
    pub all_percent: u32,
    /// Which stage runs, counting from 0, and how many there are: one segment of the tab's line each.
    pub index: u32,
    pub count: u32,
    pub indeterminate: bool,
}

impl Stage {
    /// Before the first report of a scan: nothing to say yet, one sliding segment.
    pub fn idle() -> Self {
        Self {
            label: String::new(),
            current_percent: None,
            current_size_percent: None,
            all_percent: 0,
            index: 0,
            count: 0,
            indeterminate: true,
        }
    }

    /// What the line under the tool's tab shows; a scan of another tool is seen nowhere else.
    pub fn same_on_tab(&self, other: &Self) -> bool {
        self.index == other.index
            && self.count == other.count
            && self.indeterminate == other.indeterminate
            && self.current_percent == other.current_percent
    }

    /// A report of the scan replaces everything but the animation.
    pub fn replaced_by(&mut self, next: Self) {
        *self = next;
    }
}

#[derive(Clone, Debug)]
pub struct Progress {
    pub tool: Tool,
    /// Tells a scan from the one started after it, so a late report of the old one is dropped.
    pub id: u64,
    pub tick: u32,
    pub stop_requested: bool,
    pub stage: Stage,
    /// Set by Stop; the real scan reads it between files, the mock ignores it.
    pub stop: Arc<AtomicBool>,
}

impl PartialEq for Progress {
    fn eq(&self, other: &Self) -> bool {
        self.tool == other.tool
            && self.id == other.id
            && self.tick == other.tick
            && self.stop_requested == other.stop_requested
            && self.stage == other.stage
    }
}

impl Progress {
    /// The made-up scan, on its first tick.
    pub fn new(tool: Tool, id: u64) -> Self {
        let mut progress = Self::real(tool, id);
        progress.stage = Stage {
            label: progress.mock_label(),
            current_percent: Some(progress.current_percent()),
            current_size_percent: None,
            all_percent: progress.all_percent(),
            index: progress.mock_index(),
            count: progress.stages(),
            indeterminate: false,
        };
        progress
    }

    /// A scan of `czkawka_core`, before its first report.
    pub fn real(tool: Tool, id: u64) -> Self {
        Self {
            tool,
            id,
            tick: 0,
            stop_requested: false,
            stage: Stage::idle(),
            stop: Arc::new(AtomicBool::new(false)),
        }
    }

    pub fn request_stop(&mut self) {
        self.stop_requested = true;
        self.stop.store(true, Ordering::Relaxed);
    }

    fn stages(&self) -> u32 {
        match self.tool {
            Tool::DuplicateFiles => DUPLICATE_STAGES,
            Tool::SimilarImages => SIMILAR_IMAGE_STAGES,
            _ => 1,
        }
    }

    fn ticks_per_stage(&self) -> u32 {
        if self.stages() == 1 {
            SINGLE_STAGE_TICKS
        } else {
            TICKS_PER_STAGE
        }
    }

    pub fn total_ticks(&self) -> u32 {
        self.stages() * self.ticks_per_stage()
    }

    pub fn done(&self) -> bool {
        self.tick >= self.total_ticks()
    }

    /// The made-up scan moves one tick on and writes what the stage line would say.
    pub fn mock_tick(&mut self) {
        self.tick += 1;
        let next = Stage {
            label: self.mock_label(),
            current_percent: Some(self.current_percent()),
            current_size_percent: None,
            all_percent: self.all_percent(),
            index: self.mock_index(),
            count: self.stages(),
            indeterminate: false,
        };
        self.stage.replaced_by(next);
    }

    fn mock_index(&self) -> u32 {
        (self.tick / self.ticks_per_stage()).min(self.stages().saturating_sub(1))
    }

    /// What the stage line says, as `czkawka_core` words it.
    fn mock_label(&self) -> String {
        let per_stage = self.ticks_per_stage();
        let stage = self.tick / per_stage;
        let within = self.tick % per_stage * TICKS_PER_STAGE / per_stage + 1;
        let checked = FILES * within / TICKS_PER_STAGE;
        match (self.tool, stage) {
            (Tool::DuplicateFiles, 0) => format!("Scanning size of {checked} file"),
            (Tool::DuplicateFiles, 1) => {
                format!(
                    "Analyzed partial hash of {}/8 files ({} KiB / 937.5 KiB)",
                    within + 2,
                    within * 117
                )
            }
            (Tool::DuplicateFiles, _) => {
                format!(
                    "Analyzed full hash of {}/8 files ({} KiB / 937.5 KiB)",
                    within + 2,
                    within * 117
                )
            }
            (Tool::EmptyFolders, _) => format!("Scanning {checked} folder"),
            _ => format!("Scanning {checked} file"),
        }
    }

    fn current_percent(&self) -> u32 {
        (self.tick % self.ticks_per_stage() + 1) * 100 / self.ticks_per_stage()
    }

    fn all_percent(&self) -> u32 {
        (self.tick * 100 / self.total_ticks()).min(100)
    }
}

/// Fluent's progress indicator: a thin grey track with the accent over its done part.
pub(crate) fn bar(key: &str, percent: u32) -> Element<Msg> {
    let done = percent.min(100) as f32;
    Element::container(key.to_owned())
        .layout(LayoutStyle {
            grow: 1.0,
            size: Size {
                width: Dimension::Auto,
                height: Dimension::Px(4.0),
            },
            ..LayoutStyle::default()
        })
        .style(style(Some(tokens::CHECKBOX_BORDER), None, Some(radius::FULL)))
        .child(
            Element::container(format!("{key}-done"))
                .layout(LayoutStyle {
                    size: Size {
                        width: Dimension::Percent(done),
                        height: Dimension::Px(4.0),
                    },
                    ..LayoutStyle::default()
                })
                .style(style(Some(color::ACCENT), None, Some(radius::FULL))),
        )
}

/// A row of the panel; without a percent the bar and the number are hidden but keep their place, as in Krokiet.
fn line(key: &str, label: &str, percent: Option<u32>) -> Element<Msg> {
    let column = |part: &str, content: Element<Msg>, width: Option<f32>| {
        Element::container(format!("{key}-{part}-box"))
            .layout(LayoutStyle {
                align_items: Align::Center,
                grow: if width.is_none() { 1.0 } else { 0.0 },
                size: Size {
                    width: Dimension::Auto,
                    height: Dimension::Px(17.0),
                },
                min_size: Size {
                    width: width.map_or(Dimension::Auto, Dimension::Px),
                    height: Dimension::Auto,
                },
                shrink: 0.0,
                ..LayoutStyle::default()
            })
            .child(content)
    };
    Element::container(key.to_owned())
        .layout(LayoutStyle {
            gap: 5.0,
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .child(column(
            "label",
            text(format!("{key}-label"), label, typography::BODY, color::ON_SURFACE),
            Some(95.0),
        ))
        .child(column(
            "bar",
            percent.map_or_else(
                || Element::container(format!("{key}-bar-hidden")),
                |percent| bar(&format!("{key}-bar"), percent),
            ),
            None,
        ))
        .child(column(
            "percent",
            percent.map_or_else(
                || Element::container(format!("{key}-percent-hidden")),
                |percent| {
                    text(
                        format!("{key}-percent"),
                        format!("{percent}%"),
                        typography::BODY,
                        color::ON_SURFACE,
                    )
                },
            ),
            Some(40.0),
        ))
}

pub fn view(progress: &Progress) -> Element<Msg> {
    stage_view(&progress.stage)
}

/// The same panel for a running action, `None` while the action has no stage of `czkawka_core` to report.
pub fn action_view(run: &crate::backend::action_run::ActionRun) -> Option<Element<Msg>> {
    let data = run.data()?;
    Some(stage_view(&crate::backend::action_stage_of(&data)))
}

fn stage_view(stage: &Stage) -> Element<Msg> {
    Element::container("progress")
        .layout(LayoutStyle {
            direction: FlexDirection::Column,
            gap: 5.0,
            padding: Edges {
                top: 5.0,
                right: 0.0,
                bottom: 0.0,
                left: 0.0,
            },
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .child(
            Element::container("progress-stage-box")
                .layout(LayoutStyle {
                    justify: Justify::Center,
                    shrink: 0.0,
                    ..LayoutStyle::default()
                })
                .child(text(
                    "progress-stage",
                    stage.label.clone(),
                    typography::BODY,
                    color::ON_SURFACE,
                )),
        )
        .child(line(
            "progress-current",
            "Current Stage:",
            stage.current_size_percent.or(stage.current_percent),
        ))
        .child(line("progress-all", "All Stages:", Some(stage.all_percent)))
}
