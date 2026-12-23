//! Krokiet's translations: its Fluent files are embedded and a text is translated by its English wording, so the
//! views keep plain English strings and still show the language chosen in the settings.

use std::{
    borrow::Cow,
    collections::HashMap,
    sync::{
        OnceLock,
        atomic::{AtomicUsize, Ordering},
    },
};

macro_rules! languages {
    ($($code:literal),+ $(,)?) => {
        /// The languages in the order of the settings combo box (the order of Krokiet's list).
        const SOURCES: &[(&str, &str)] = &[
            $(($code, include_str!(concat!("../../../krokiet/i18n/", $code, "/krokiet.ftl")))),+
        ];
    };
}

languages!(
    "en", "pl", "fr", "it", "ru", "uk", "ko", "cs", "de", "ja", "pt-PT", "pt-BR", "zh-CN", "zh-TW", "es-ES", "no",
    "sv-SE", "ar", "bg", "el", "nl", "ro", "tr", "fa", "hi", "id", "vi"
);

static CURRENT: AtomicUsize = AtomicUsize::new(0);

/// Chooses the language of every later [`tr`] by its place in the combo box.
pub fn set_language(index: usize) {
    CURRENT.store(index.min(SOURCES.len() - 1), Ordering::Relaxed);
}

/// The entries of a Fluent file that are one line: no continuation lines.
fn parse(source: &'static str) -> HashMap<&'static str, &'static str> {
    source
        .lines()
        .filter_map(|line| {
            let (key, value) = line.split_once(" = ")?;
            let plain_key = key
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_');
            (plain_key && !key.is_empty()).then_some((key, value.trim()))
        })
        .collect()
}

fn english_keys() -> &'static HashMap<&'static str, &'static str> {
    static KEYS: OnceLock<HashMap<&'static str, &'static str>> = OnceLock::new();
    KEYS.get_or_init(|| {
        let mut keys = HashMap::new();
        let mut entries: Vec<_> = SOURCES
            .first()
            .map_or_else(HashMap::new, |(_, source)| parse(source))
            .into_iter()
            .filter(|(_, value)| !value.contains('{'))
            .collect();
        entries.sort_unstable();
        for (key, value) in entries.into_iter().rev() {
            keys.insert(value, key);
        }
        keys
    })
}

fn entries(index: usize) -> Option<&'static HashMap<&'static str, &'static str>> {
    static ALL: OnceLock<Vec<OnceLock<HashMap<&'static str, &'static str>>>> = OnceLock::new();
    let all = ALL.get_or_init(|| SOURCES.iter().map(|_| OnceLock::new()).collect());
    let (_, source) = SOURCES.get(index)?;
    Some(all.get(index)?.get_or_init(|| parse(source)))
}

/// `english` in the chosen language, or as it is when Krokiet has no such text or no translation of it.
pub fn tr(english: &str) -> Cow<'_, str> {
    let index = CURRENT.load(Ordering::Relaxed);
    let translated = if index == 0 {
        None
    } else {
        english_keys()
            .get(english)
            .and_then(|key| entries(index)?.get(key))
            .copied()
    };
    match translated {
        Some(text) => without_emoji(text),
        None => without_emoji(english),
    }
}

fn is_emoji(character: char) -> bool {
    matches!(character, '\u{1F000}'..='\u{1FAFF}' | '\u{2600}'..='\u{27BF}' | '\u{FE0F}')
}

/// The text without what the bundled fonts cannot draw: a parenthesis with an emoji in it (and the space before it)
/// goes whole, a lone emoji goes alone.
fn without_emoji(text: &str) -> Cow<'_, str> {
    if text.is_ascii() || !text.chars().any(is_emoji) {
        return Cow::Borrowed(text);
    }
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some((before, from_open)) = rest.find('(').and_then(|open| rest.split_at_checked(open)) {
        let Some((group, after)) = from_open
            .find(')')
            .and_then(|close| from_open.split_at_checked(close + 1))
        else {
            break;
        };
        if group.chars().any(is_emoji) {
            out.push_str(before.trim_end_matches(' '));
        } else {
            out.push_str(before);
            out.push_str(group);
        }
        rest = after;
    }
    out.push_str(rest);
    Cow::Owned(out.chars().filter(|character| !is_emoji(*character)).collect())
}

/// The message `key` of Krokiet in the chosen language with `{ $name }` replaced by the arguments; `english` when the
/// message is missing or it has more than plain placeables (a plural, a selector).
pub fn fl(key: &str, args: &[(&str, String)], english: String) -> String {
    let index = CURRENT.load(Ordering::Relaxed);
    let Some(template) = entries(index).and_then(|entries| entries.get(key).copied()) else {
        return english;
    };
    if template.contains("->") {
        return english;
    }
    let mut out = String::with_capacity(template.len() + 16);
    let mut rest = template;
    while let Some((before, tail)) = rest.split_once('{') {
        out.push_str(before);
        let Some((placeable, after)) = tail.split_once('}') else {
            return english;
        };
        let name = placeable.trim().trim_start_matches('$');
        match args.iter().find(|(known, _)| *known == name) {
            Some((_, value)) => out.push_str(value),
            None => return english,
        }
        rest = after;
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn placeables_are_filled_and_english_is_the_fallback() {
        assert_eq!(fl("no_such_message", &[], "x".to_owned()), "x");
        set_language(1);
        let found = fl(
            "rust_found_empty_files",
            &[("items_found", "3".to_owned()), ("time", "1s".to_owned())],
            "x".to_owned(),
        );
        set_language(0);
        assert!(found.contains('3') && found.contains("1s"), "{found}");
        assert_ne!(found, "x");
    }

    #[test]
    fn english_texts_are_found_by_their_wording() {
        assert!(english_keys().len() > 300);
    }

    #[test]
    fn an_unknown_text_stays_as_it_is() {
        assert_eq!(tr("no such text anywhere"), "no such text anywhere");
    }
}

#[cfg(test)]
mod emoji_tests {
    use super::without_emoji;

    #[test]
    fn a_parenthesis_with_emoji_goes_whole() {
        assert_eq!(
            without_emoji("Finds files with emoji characters (😀, 🎉, etc.) in name and suggests removing them"),
            "Finds files with emoji characters in name and suggests removing them"
        );
    }

    #[test]
    fn plain_text_and_other_parentheses_stay() {
        assert_eq!(without_emoji("Finds (e.g., .JPG) files"), "Finds (e.g., .JPG) files");
        assert_eq!(without_emoji("Ąę (ć) ok"), "Ąę (ć) ok");
        assert_eq!(without_emoji("Cleaned 🎉 up"), "Cleaned  up");
    }
}
