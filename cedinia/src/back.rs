use zelazo::app::Task;

use crate::{Cedinia, Msg, Screen, access};

impl Cedinia {
    /// The message that closes the topmost overlay, in the reverse order of `render`; `None` when nothing is open.
    fn overlay_close(&self) -> Option<Msg> {
        if self.licenses {
            Some(Msg::Licenses(false))
        } else if self.log_export.is_some() {
            Some(Msg::DismissLogExport)
        } else if matches!(self.access_test, access::AccessTest::Done(_)) {
            Some(Msg::DismissAccessResult)
        } else if self.confirm_clear.is_some() {
            Some(Msg::CancelClear)
        } else if self.permission_popup {
            Some(Msg::DismissPermission)
        } else if !self.failures.is_empty() {
            Some(Msg::DismissFailures)
        } else if self.confirming_fix.is_some() {
            Some(Msg::CancelFix)
        } else if self.confirming_disk.is_some() {
            Some(Msg::CancelDiskDelete)
        } else if self.confirming.is_some() {
            Some(Msg::CancelDelete)
        } else if self.compare.is_some() {
            Some(Msg::CloseCompare)
        } else if self.edit_menu.is_some() {
            Some(Msg::CloseEditMenu)
        } else if self.menu.is_some() {
            Some(Msg::CloseMenu)
        } else if self.selecting.is_some() || self.deselecting.is_some() {
            Some(Msg::CloseSelection)
        } else if self.dir_check.is_some() {
            Some(Msg::CloseDirCheck)
        } else if self.choosing_language {
            Some(Msg::OpenLanguages(false))
        } else if self.path_edit.is_some() {
            Some(Msg::ClosePathEdit)
        } else if self.dirs_popup.is_some() {
            Some(Msg::CloseDirsPopup)
        } else {
            None
        }
    }

    /// Dialogs that cannot be dismissed (a running batch, a stopping scan) swallow Back.
    fn blocking_dialog(&self) -> bool {
        self.batch.is_some() || self.scan_stopping()
    }

    pub(crate) fn back(&mut self) -> Task<Msg> {
        if self.blocking_dialog() {
            return Task::none();
        }
        if let Some(close) = self.overlay_close() {
            return self.apply(close);
        }
        if self.screen != Screen::Home {
            return self.apply(Msg::Show(Screen::Home));
        }
        Task::quit()
    }
}
