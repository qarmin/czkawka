//! The language the settings start with when nothing was saved yet: the closest one to the locale of the system, chosen as Krokiet does.

pub fn index() -> usize {
    sys_locale::get_locale().map_or(0, |locale| czkawka_core::localizer_core::find_language_idx(&locale))
}

#[cfg(test)]
mod tests {
    use czkawka_core::localizer_core::{LANGUAGE_LIST, find_language_idx};

    /// The index is used as a place in `Combo::Language`, so both lists need the same order.
    #[test]
    fn the_languages_of_the_core_are_in_the_order_of_the_settings() {
        for language in LANGUAGE_LIST {
            assert_eq!(
                Some(find_language_idx(language.short_name)),
                crate::base_config::language_index(language.short_name),
                "{}",
                language.short_name
            );
        }
    }
}
