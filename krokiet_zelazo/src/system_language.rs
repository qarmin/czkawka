//! The language the settings start with when nothing was saved yet: the closest one to the locale of the system.

const ENGLISH: usize = 0;
const LANGUAGE_VARIABLES: [&str; 3] = ["LC_ALL", "LC_MESSAGES", "LANG"];

/// Language and region (when it matters) of a locale and the place of that language in `Combo::Language`.
const BY_LOCALE: [(&str, usize); 32] = [
    ("pl", 1),
    ("fr", 2),
    ("it", 3),
    ("ru", 4),
    ("uk", 5),
    ("ko", 6),
    ("cs", 7),
    ("de", 8),
    ("ja", 9),
    ("pt_PT", 10),
    ("pt_BR", 11),
    ("pt", 10),
    ("zh_CN", 12),
    ("zh_SG", 12),
    ("zh_TW", 13),
    ("zh_HK", 13),
    ("zh", 12),
    ("es", 14),
    ("nb", 15),
    ("nn", 15),
    ("no", 15),
    ("sv", 16),
    ("ar", 17),
    ("bg", 18),
    ("el", 19),
    ("nl", 20),
    ("ro", 21),
    ("tr", 22),
    ("fa", 23),
    ("hi", 24),
    ("id", 25),
    ("vi", 26),
];

pub fn index_of(locale: &str) -> usize {
    let tag = locale.split(['.', '@']).next().unwrap_or_default().replace('-', "_");
    let language = tag.split('_').next().unwrap_or_default();
    BY_LOCALE
        .iter()
        .find(|(known, _)| *known == tag || (!known.contains('_') && *known == language && !tag.is_empty()))
        .map_or(ENGLISH, |(_, index)| *index)
}

pub fn from_environment() -> usize {
    LANGUAGE_VARIABLES
        .iter()
        .filter_map(|name| std::env::var(name).ok())
        .find(|value| !value.is_empty())
        .map_or(ENGLISH, |locale| index_of(&locale))
}

#[cfg(test)]
mod tests {
    use super::index_of;

    #[test]
    fn locales_map_to_the_closest_language() {
        assert_eq!(index_of("pl_PL.UTF-8"), 1);
        assert_eq!(index_of("pt_BR.UTF-8"), 11);
        assert_eq!(index_of("pt_PT"), 10);
        assert_eq!(index_of("pt_AO"), 10);
        assert_eq!(index_of("de-AT"), 8);
        assert_eq!(index_of("nb_NO@euro"), 15);
        assert_eq!(index_of("id_ID.UTF-8"), 25);
        assert_eq!(index_of("zh_TW.UTF-8"), 13);
        assert_eq!(index_of("zh_CN"), 12);
        assert_eq!(index_of("C"), 0);
        assert_eq!(index_of("ja_JP.UTF-8"), 9);
        assert_eq!(index_of(""), 0);
    }
}
