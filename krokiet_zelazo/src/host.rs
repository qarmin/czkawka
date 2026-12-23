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

    /// Saves everything of the chosen preset (settings, paths, column widths and locks, window size) and the general
    /// settings with that preset as the one to start with, as Krokiet does on close; only the real application writes
    /// files.
    pub(crate) fn save_on_close(&self) {
        let (DataSource::Real, Some(size)) = (self.source, self.window) else {
            return;
        };
        let preset = self.settings.chosen_index(Combo::Preset);
        let mut state = self.settings.clone();
        state.tab_widths = self.columns.export();
        state.tab_locks = self.columns.export_locks();
        if let Err(error) = crate::persist::save(&state, preset) {
            log::error!("Cannot save the settings: {error}");
        }
        if let Some(kept) = self.kept_default_preset
            && let Err(error) = crate::base_config::write(&state, kept)
        {
            log::error!("Cannot save the general settings: {error}");
        }
        if let Err(error) = krokiet_config::write_paths(preset, &self.included, &self.excluded) {
            log::error!("Cannot save the paths: {error}");
        }
        if let Err(error) = crate::base_config::write_window_size(size) {
            log::error!("Cannot save the window size: {error}");
        }
        log::info!(
            "Saved settings of preset {} and the window size {}x{}",
            preset + 1,
            size.0,
            size.1
        );
    }
}
