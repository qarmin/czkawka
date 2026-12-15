//! What the application asks of its window: the manual scale as the zoom, and the window size kept between runs.

use zelazo::app::Task;

use crate::{
    DataSource, Krokiet, Msg, krokiet_config,
    options::{Combo, General, Switch},
};

/// The zoom of the application when the manual scale is off.
const NO_ZOOM: f32 = 1.0;

impl Krokiet {
    /// Sets the zoom to the manual scale (or none) when that differs from what is applied: the settings change it at
    /// run time, Krokiet itself needs a restart.
    pub(crate) fn zoom_task(&mut self) -> Task<Msg> {
        let wanted = if self.settings.is_on(Switch::General(General::ManualScale)) {
            self.settings.scale
        } else {
            NO_ZOOM
        };
        if (wanted - self.applied_zoom).abs() < f32::EPSILON {
            return Task::none();
        }
        self.applied_zoom = wanted;
        Task::set_zoom(wanted)
    }

    /// The window got a size; the first one, which comes with the first frame, also applies the saved manual scale.
    pub(crate) fn window_resized(&mut self, size: (u32, u32)) -> Task<Msg> {
        let first = self.window.is_none();
        self.window = Some(size);
        if first { self.zoom_task() } else { Task::none() }
    }

    /// Saves the window size next to the other settings of the chosen preset; only the real application writes files.
    #[expect(
        clippy::print_stderr,
        reason = "the window is closing, so the message has nowhere else to go"
    )]
    pub(crate) fn save_window_size(&self) {
        let (DataSource::Real, Some(size)) = (self.source, self.window) else {
            return;
        };
        let preset = self.settings.chosen_index(Combo::Preset);
        if let Err(error) = krokiet_config::write_window_size(preset, size) {
            eprintln!("Cannot save the window size: {error}");
        }
    }
}
