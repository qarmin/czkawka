//! The texts of Cedinia in Fluent: the files of `cedinia/i18n`, English as the fallback.

use std::sync::{PoisonError, RwLock};

use czkawka_core::localizer_core::{LANGUAGE_LIST, localizer_core};
use i18n_embed::unic_langid::LanguageIdentifier;
use zelazo::i18n::{Arg, Catalog};

/// Constants for every message id, generated from the English file by `build.rs`.
pub mod ids {
    include!(concat!(env!("OUT_DIR"), "/ids.rs"));
}

const FALLBACK_TAG: &str = "en";
const FALLBACK: &str = include_str!("../i18n/en/cedinia.ftl");

const TRANSLATIONS: &[(&str, &str)] = &[
    ("ar", include_str!("../i18n/ar/cedinia.ftl")),
    ("bg", include_str!("../i18n/bg/cedinia.ftl")),
    ("cs", include_str!("../i18n/cs/cedinia.ftl")),
    ("de", include_str!("../i18n/de/cedinia.ftl")),
    ("el", include_str!("../i18n/el/cedinia.ftl")),
    ("es-ES", include_str!("../i18n/es-ES/cedinia.ftl")),
    ("fa", include_str!("../i18n/fa/cedinia.ftl")),
    ("fr", include_str!("../i18n/fr/cedinia.ftl")),
    ("hi", include_str!("../i18n/hi/cedinia.ftl")),
    ("id", include_str!("../i18n/id/cedinia.ftl")),
    ("it", include_str!("../i18n/it/cedinia.ftl")),
    ("ja", include_str!("../i18n/ja/cedinia.ftl")),
    ("ko", include_str!("../i18n/ko/cedinia.ftl")),
    ("nl", include_str!("../i18n/nl/cedinia.ftl")),
    ("no", include_str!("../i18n/no/cedinia.ftl")),
    ("pl", include_str!("../i18n/pl/cedinia.ftl")),
    ("pt-BR", include_str!("../i18n/pt-BR/cedinia.ftl")),
    ("pt-PT", include_str!("../i18n/pt-PT/cedinia.ftl")),
    ("ro", include_str!("../i18n/ro/cedinia.ftl")),
    ("ru", include_str!("../i18n/ru/cedinia.ftl")),
    ("sv-SE", include_str!("../i18n/sv-SE/cedinia.ftl")),
    ("tr", include_str!("../i18n/tr/cedinia.ftl")),
    ("uk", include_str!("../i18n/uk/cedinia.ftl")),
    ("vi", include_str!("../i18n/vi/cedinia.ftl")),
    ("zh-CN", include_str!("../i18n/zh-CN/cedinia.ftl")),
    ("zh-TW", include_str!("../i18n/zh-TW/cedinia.ftl")),
];

static CATALOG: RwLock<Option<Catalog>> = RwLock::new(None);

fn with_catalog<R>(work: impl FnOnce(&mut Catalog) -> R) -> Option<R> {
    let mut guard = CATALOG.write().unwrap_or_else(PoisonError::into_inner);
    if guard.is_none() {
        *guard = Catalog::new(FALLBACK_TAG, FALLBACK).ok();
    }
    guard.as_mut().map(work)
}

/// Switches the language to the one with `tag`, also of the messages of `czkawka_core` (the stages of a scan); an
/// unknown tag keeps the current one.
pub fn set_language(tag: &str) -> bool {
    if let Ok(id) = tag.parse::<LanguageIdentifier>()
        && let Err(error) = localizer_core().select(&[id])
    {
        log::warn!("czkawka_core has no texts for {tag}: {error}");
    }
    with_catalog(|catalog| {
        if tag != FALLBACK_TAG && !catalog.locales().iter().any(|known| known == tag) {
            let Some((_, source)) = TRANSLATIONS.iter().find(|(known, _)| *known == tag) else {
                return false;
            };
            if catalog.add(tag, source).is_err() {
                return false;
            }
        }
        catalog.set_locale(tag).is_ok()
    })
    .unwrap_or(false)
}

pub fn tr(id: &str) -> String {
    with_catalog(|catalog| catalog.text(id)).unwrap_or_else(|| id.to_owned())
}

pub fn tr_with(id: &str, args: &[(&str, Arg)]) -> String {
    with_catalog(|catalog| catalog.text_with(id, args)).unwrap_or_else(|| id.to_owned())
}

/// The line of a finished scan: how many items it found, or only "Stopped" after a stop.
pub fn found_text(count: usize, stopped: bool) -> String {
    if stopped {
        return tr(ids::STATUS_STOPPED);
    }
    if count == 0 {
        tr(ids::NO_RESULTS)
    } else {
        format!(
            "{} {count} {}",
            tr(ids::FOUND_ITEMS_PREFIX),
            tr(ids::FOUND_ITEMS_SUFFIX)
        )
    }
}

/// The text with a note in front when the scan was stopped before its end.
pub fn mark_stopped(text: String, stopped: bool) -> String {
    if stopped {
        format!("{}: {text}", tr(ids::STATUS_STOPPED))
    } else {
        text
    }
}

/// The names of the languages, in the order of [`LANGUAGE_LIST`].
pub fn language_names() -> Vec<String> {
    LANGUAGE_LIST
        .iter()
        .map(|language| language.long_name.to_owned())
        .collect()
}

/// The index in [`LANGUAGE_LIST`] of a tag; English for an unknown one.
pub fn language_index(tag: &str) -> usize {
    LANGUAGE_LIST
        .iter()
        .position(|language| language.short_name == tag)
        .unwrap_or(0)
}

pub fn language_tag(index: usize) -> &'static str {
    LANGUAGE_LIST
        .get(index)
        .map_or(FALLBACK_TAG, |language| language.short_name)
}

#[cfg(target_os = "android")]
fn system_locale() -> String {
    zelazo::android::locale::system_locale_tag().unwrap_or_default()
}

#[cfg(not(target_os = "android"))]
const LOCALE_VARIABLES: [&str; 4] = ["LANGUAGE", "LC_ALL", "LC_MESSAGES", "LANG"];

#[cfg(not(target_os = "android"))]
fn system_locale() -> String {
    let locale = LOCALE_VARIABLES
        .iter()
        .filter_map(|name| std::env::var(name).ok())
        .find(|value| !value.is_empty())
        .unwrap_or_default();
    locale
        .split(':')
        .next()
        .unwrap_or_default()
        .split('.')
        .next()
        .unwrap_or_default()
        .replace('_', "-")
}

/// CJK languages are never picked from the system (as in Cedinia), the fonts for them are not guaranteed.
const CJK_TAGS: [&str; 4] = ["ko", "ja", "zh-CN", "zh-TW"];

fn detected_language(locale: &str) -> &'static str {
    let tag = language_tag(czkawka_core::localizer_core::find_language_idx(locale));
    if CJK_TAGS.contains(&tag) { FALLBACK_TAG } else { tag }
}

/// The language of the system, when the application has its texts and does not need CJK fonts; English otherwise.
pub fn system_language() -> &'static str {
    detected_language(&system_locale())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_language_builds_and_translates_the_home_tools() {
        for language in LANGUAGE_LIST {
            assert!(set_language(language.short_name), "{}", language.short_name);
            assert_ne!(
                tr(ids::TOOL_DUPLICATE_FILES),
                ids::TOOL_DUPLICATE_FILES,
                "{}",
                language.short_name
            );
        }
        assert!(set_language(FALLBACK_TAG));
        assert_eq!(tr(ids::TOOL_DUPLICATE_FILES), "Duplicates");
    }

    #[test]
    fn cjk_system_languages_fall_back_to_english() {
        assert_eq!(detected_language("ja-JP"), FALLBACK_TAG);
        assert_eq!(detected_language("zh-CN"), FALLBACK_TAG);
        assert_eq!(detected_language("pl-PL"), "pl");
    }
}
