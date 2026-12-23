//! The application the window mode starts with: it reads the saved settings before any scan has set the paths.

use std::path::Path;

use krokiet_zelazo::Krokiet;

#[test]
fn the_saved_settings_load_before_any_scan_initialised_the_paths() {
    let base = Path::new(env!("CARGO_TARGET_TMPDIR")).join("krokiet_zelazo_startup");
    // SAFETY: the only test of this binary, so no other thread reads the environment.
    unsafe {
        std::env::set_var("CZKAWKA_CACHE_PATH", base.join("cache"));
        std::env::set_var("CZKAWKA_CONFIG_PATH", base.join("config"));
    }
    let app = Krokiet::real_with_saved_settings();
    assert!(app.messages.is_empty(), "{:?}", app.messages);
}
