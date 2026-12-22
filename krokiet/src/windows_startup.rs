use std::mem::size_of;

use windows_sys::Win32::{
    System::Threading::{GetStartupInfoW, STARTF_USESHOWWINDOW, STARTUPINFOW},
    UI::WindowsAndMessaging::SW_SHOWMAXIMIZED,
};

/// Detects whether the Windows shortcut requested a maximized window (`WindowStyle = 3`).
pub(crate) fn shortcut_requests_maximized() -> bool {
    let mut startup_info = STARTUPINFOW {
        cb: u32::try_from(size_of::<STARTUPINFOW>()).expect("STARTUPINFOW size fits in u32"),
        ..STARTUPINFOW::default()
    };
    // SAFETY: GetStartupInfoW only writes to the provided STARTUPINFOW pointer, which is valid for the call.
    unsafe {
        GetStartupInfoW(&raw mut startup_info);
    }
    should_start_maximized(startup_info.dwFlags, startup_info.wShowWindow)
}

fn should_start_maximized(flags: u32, show_window: u16) -> bool {
    flags & STARTF_USESHOWWINDOW != 0 && i32::from(show_window) == SW_SHOWMAXIMIZED
}

#[cfg(test)]
mod tests {
    use windows_sys::Win32::{
        System::Threading::STARTF_USESIZE,
        UI::WindowsAndMessaging::{SW_MINIMIZE, SW_SHOW, SW_SHOWMINIMIZED, SW_SHOWNORMAL},
    };

    use super::*;

    #[test]
    fn maximized_when_flag_set_and_show_maximized() {
        assert!(should_start_maximized(STARTF_USESHOWWINDOW, SW_SHOWMAXIMIZED as u16));
        assert!(should_start_maximized(
            STARTF_USESHOWWINDOW | STARTF_USESIZE,
            SW_SHOWMAXIMIZED as u16
        ));
    }

    #[test]
    fn not_maximized_when_flag_missing() {
        assert!(!should_start_maximized(0, SW_SHOWMAXIMIZED as u16));
        assert!(!should_start_maximized(STARTF_USESIZE, SW_SHOWMAXIMIZED as u16));
    }

    #[test]
    fn not_maximized_for_normal_or_other_show_commands() {
        assert!(!should_start_maximized(STARTF_USESHOWWINDOW, SW_SHOWNORMAL as u16));
        assert!(!should_start_maximized(STARTF_USESHOWWINDOW, SW_SHOWMINIMIZED as u16));
        assert!(!should_start_maximized(STARTF_USESHOWWINDOW, SW_MINIMIZE as u16));
        assert!(!should_start_maximized(STARTF_USESHOWWINDOW, SW_SHOW as u16));
    }
}
