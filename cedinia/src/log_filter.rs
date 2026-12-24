//! Which log lines are kept: the application's own crates at debug level, the rest only from warnings up.

use log::{Level, LevelFilter};

pub const OWN_LEVEL: LevelFilter = LevelFilter::Debug;
const FOREIGN_LEVEL: LevelFilter = LevelFilter::Warn;
/// Debug lines of other crates (naga prints thousands per shader) bury everything else.
const OWN_TARGETS: [&str; 4] = ["cedinia", "czkawka", "zelazo", "log_panics"];

pub fn wanted(target: &str, level: Level) -> bool {
    let limit = if OWN_TARGETS.iter().any(|own| target.starts_with(own)) {
        OWN_LEVEL
    } else {
        FOREIGN_LEVEL
    };
    level <= limit
}

#[cfg(test)]
mod tests {
    use log::Level;

    use super::wanted;

    #[test]
    fn own_crates_log_debug_and_the_rest_only_warnings() {
        assert!(wanted("cedinia::backend", Level::Debug));
        assert!(wanted("czkawka_core::tools::similar_images::core", Level::Debug));
        assert!(wanted("zelazo_shell::window::safe_area", Level::Info));
        assert!(!wanted("naga::front::wgsl", Level::Debug));
        assert!(!wanted("wgpu_hal::vulkan", Level::Info));
        assert!(!wanted("i18n_embed", Level::Debug));
        assert!(wanted("wgpu_core::device", Level::Warn));
    }
}
