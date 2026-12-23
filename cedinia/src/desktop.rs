//! What a desktop has nothing to ask for: the permissions and notifications of Android.

pub(crate) const fn files_access() -> Option<bool> {
    None
}

pub(crate) const fn request_files_access() {}

pub(crate) const fn notifications_enabled() -> Option<bool> {
    None
}

pub(crate) const fn enable_notifications() {}
