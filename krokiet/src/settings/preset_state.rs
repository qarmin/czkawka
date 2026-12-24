use std::cell::RefCell;

use slint::ComponentHandle;

use crate::{
    ChangedRows, MainWindow, Settings,
    settings::{
        changes::changed_rows,
        model::SettingsCustom,
        scope::{collect_preset_settings, without_set_values},
    },
};

thread_local! {
    static SAVED: RefCell<Option<SettingsCustom>> = const { RefCell::new(None) };
}

/// Remembers the current GUI state as the one stored in the preset file
pub(crate) fn mark_preset_clean(app: &MainWindow) {
    let current = without_set_values(collect_preset_settings(app));
    SAVED.with(|saved| *saved.borrow_mut() = Some(current));
    let settings = app.global::<Settings>();
    settings.set_preset_dirty(false);
    settings.set_changed(ChangedRows::default());
    settings.set_settings_preset_committed_idx(settings.get_settings_preset_idx());
}

pub(crate) fn refresh_preset_dirty(app: &MainWindow) -> bool {
    let current = without_set_values(collect_preset_settings(app));
    let (dirty, rows) = SAVED.with(|saved| {
        let saved = saved.borrow();
        saved.as_ref().map_or_else(
            || (false, ChangedRows::default()),
            |saved| (*saved != current, changed_rows(saved, &current)),
        )
    });
    let settings = app.global::<Settings>();
    settings.set_preset_dirty(dirty);
    settings.set_changed(rows);
    dirty
}
