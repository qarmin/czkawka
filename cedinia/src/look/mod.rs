//! Cedinia's look on zelazo primitives: its theme, tokens, icons and the pieces every screen is made of.

pub mod category;
mod chrome;
mod controls;
mod dialogs;
pub mod fonts;
mod icons;
mod rows;
mod settings;
pub mod tokens;
mod widgets;

pub use chrome::{BAR_HEIGHT, FabState, NAV_HEIGHT, NavItem, fab, nav_bar, top_bar};
pub use controls::{action_bar, chip, edge_bar, progress_strip, round_check, sized_button, touch_button};
pub use dialogs::{DialogLook, dialog_card};
pub use icons::{Icon, assets, icon};
pub use rows::circle_icon;
pub use settings::{category_label, choice_row, divider, group_header, switch_row, tab_bar, text_row};
pub use widgets::{card_row, line, paragraph, tool_card, two_lines};
use zelazo::theme::{Scheme, Theme};

/// Cedinia's colors on the built-in themes: dark gold, or light paper.
pub fn theme(dark: bool) -> Theme {
    let scheme = if dark { Scheme::Dark } else { Scheme::Light };
    zelazo::theme::load_choice(include_str!("cedinia.toml"), None).map_or_else(
        |error| {
            log::error!("cedinia.toml does not load, the built-in theme is used: {error:?}");
            if dark { Theme::dark() } else { Theme::light() }
        },
        |loaded| {
            for warning in &loaded.warnings {
                log::warn!("cedinia.toml: {}", warning.message);
            }
            loaded.choice.pick(Some(scheme)).clone()
        },
    )
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_theme_file_loads_without_warnings() {
        let loaded = zelazo::theme::load_choice(include_str!("cedinia.toml"), None).unwrap();
        assert!(loaded.warnings.is_empty(), "{:?}", loaded.warnings);
    }
}
