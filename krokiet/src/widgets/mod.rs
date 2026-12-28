//! Krokiet's look on zelazo primitives: the theme (dark and light), its tokens, the icons, buttons and checkboxes, the
//! selectable table with its keyboard navigation, menus, and the translations.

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

/// Krokiet's look: the fluent-dark or fluent-light palette with Krokiet's own list colors.
pub fn theme(dark: bool) -> Theme {
    let scheme = if dark { Scheme::Dark } else { Scheme::Light };
    zelazo::theme::load_choice(include_str!("krokiet.toml"), None).map_or_else(
        |_| if dark { Theme::dark() } else { Theme::light() },
        |loaded| loaded.choice.pick(Some(scheme)).clone(),
    )
}
