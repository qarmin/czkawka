//! Krokiet's controls in Slint's fluent look, apart from the mock application so they can be built and tested on
//! their own: the theme (dark and light), its tokens, the icons, buttons and checkboxes, and the selectable table
//! with its keyboard navigation.

pub mod combo;
pub mod controls;
pub mod help;
pub mod i18n;
pub mod icons;
pub mod menu;
pub mod navigation;
pub mod slider;
pub mod table;
pub mod table_drag;
pub mod tokens;

use zelazo::theme::{Scheme, Theme};

/// Krokiet's look: Slint's fluent-dark or fluent-light with Krokiet's own list colors.
pub fn theme(dark: bool) -> Theme {
    let scheme = if dark { Scheme::Dark } else { Scheme::Light };
    zelazo::theme::load_choice(include_str!("krokiet.toml"), None).map_or_else(
        |_| if dark { Theme::dark() } else { Theme::light() },
        |loaded| loaded.choice.pick(Some(scheme)).clone(),
    )
}
