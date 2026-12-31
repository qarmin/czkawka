//! A running action (delete, move, link, rename, optimize, EXIF): its progress in the summary line and the Stop button.

use std::time::Duration;

use czkawka_core::common::progress_data::ToolStage;
use zelazo::app::Task;

use crate::{Krokiet, Msg, backend::action_run::ActionRun, data::Tool};

const ACTION_TICK: Duration = Duration::from_millis(100);

fn action_summary(run: &ActionRun) -> String {
    let (current, total) = run.progress();
    format!("Processing {current} of {total}...")
}

impl Krokiet {
    /// Starts `work` on a worker thread with the progress and stop flag the Stop button and the summary line read.
    pub(crate) fn run_action(
        &mut self,
        stage: ToolStage,
        total: usize,
        work: impl FnOnce(ActionRun) -> Msg + Send + 'static,
    ) -> Task<Msg> {
        let threads = self.settings.number(crate::options::TextField::Threads).unwrap_or(0);
        crate::backend::init_threads(threads);
        let run = ActionRun::with_stage(total, stage).with_threads(threads);
        self.action = Some(run.clone());
        self.action_tool = self.tool;
        self.set_status(self.tool, action_summary(&run));
        Task::batch([Task::run(move || work(run)), Task::after(ACTION_TICK, Msg::ActionTick)])
    }

    pub(crate) fn action_tick(&mut self) -> Task<Msg> {
        let Some(run) = self.action.as_ref() else {
            return Task::none();
        };
        if !run.stopped() {
            let summary = action_summary(run);
            self.set_status(self.action_tool, summary);
        }
        Task::after(ACTION_TICK, Msg::ActionTick)
    }

    pub(crate) fn stop_action(&mut self) {
        if let Some(run) = self.action.as_ref() {
            run.request_stop();
            let summary = crate::widgets::i18n::tr("Stopping scan, please wait...").into_owned();
            self.set_status(self.action_tool, summary);
        }
    }

    /// The bottom line belongs to one tool: another tool's line is parked until the user switches to it.
    pub(crate) fn set_status(&mut self, tool: Tool, summary: String) {
        if tool == self.tool {
            self.summary = summary;
        } else {
            self.parked.entry(tool).or_default().0 = summary;
        }
    }

    pub(crate) fn set_status_with_messages(&mut self, tool: Tool, summary: String, messages: Vec<String>) {
        if tool == self.tool {
            (self.summary, self.messages) = (summary, messages);
        } else {
            self.parked.insert(tool, (summary, messages));
        }
    }
}
