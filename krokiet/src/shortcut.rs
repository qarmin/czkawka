use std::fmt;

use slint::{
    ComponentHandle,
    platform::WindowEvent as SlintEvent,
    winit_030::{
        EventResult, WinitWindowAccessor,
        winit::{
            event::{KeyEvent, WindowEvent},
            keyboard::{Key, KeyCode, ModifiersState, NamedKey, PhysicalKey},
            platform::modifier_supplement::KeyEventExtModifierSupplement,
        },
    },
};

use crate::{GuiState, MainWindow, ShortcutLabel};

// Num Lock and Caps Lock have no text in Slint, so they need one to be delivered to the focused element. It is the
// code of Num Lock in the list that Slint uses for special keys, but it leaves it out.
const KEY_WITHOUT_TEXT: &str = "\u{F739}";

/// A key with modifiers, stored as text like `Ctrl+Shift+F5`.
///
/// Digits are the keys of the number row or of the numeric keypad, whatever they type with the current layout and
/// modifiers.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Shortcut {
    pub meta: bool,
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub key: String,
}

impl fmt::Display for Shortcut {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (pressed, name) in [
            (self.meta, "Meta+"),
            (self.ctrl, "Ctrl+"),
            (self.alt, "Alt+"),
            (self.shift, "Shift+"),
        ] {
            if pressed {
                f.write_str(name)?;
            }
        }
        f.write_str(&self.key)
    }
}

impl Shortcut {
    pub(crate) fn parse(text: &str) -> Option<Self> {
        let mut key = text;
        let mut take = |name: &str| {
            let rest = key.strip_prefix(name);
            key = rest.unwrap_or(key);
            rest.is_some()
        };
        let (meta, ctrl, alt, shift) = (take("Meta+"), take("Ctrl+"), take("Alt+"), take("Shift+"));
        (!key.is_empty()).then(|| Self {
            meta,
            ctrl,
            alt,
            shift,
            key: key.to_string(),
        })
    }

    fn from_event(event: &KeyEvent, modifiers: ModifiersState) -> Option<Self> {
        let key = key_name(event.physical_key, &event.logical_key, &event.key_without_modifiers())?;
        // The same swap as in Slint, so Ctrl is Cmd
        let (ctrl, meta) = if cfg!(target_os = "macos") {
            (modifiers.super_key(), modifiers.control_key())
        } else {
            (modifiers.control_key(), modifiers.super_key())
        };
        Some(Self {
            meta,
            ctrl,
            alt: modifiers.alt_key(),
            shift: modifiers.shift_key(),
            key,
        })
    }

    pub(crate) fn label(&self) -> ShortcutLabel {
        let (meta, ctrl, alt) = if cfg!(target_os = "macos") {
            ("Ctrl+", "Cmd+", "Option+")
        } else if cfg!(windows) {
            ("Win+", "Ctrl+", "Alt+")
        } else {
            ("Super+", "Ctrl+", "Alt+")
        };
        let modifiers = [(self.meta, meta), (self.ctrl, ctrl), (self.alt, alt)]
            .into_iter()
            .filter_map(|(pressed, name)| pressed.then_some(name))
            .collect::<String>();
        let (key, second_row) = key_rows(&self.key);
        let shift = if self.shift { "Shift+" } else { "" };
        ShortcutLabel {
            text: format!("{modifiers}{shift}{key} {second_row}").trim_end().into(),
            modifiers: modifiers.into(),
            shift: self.shift,
            key: key.into(),
            key_second_row: second_row.into(),
        }
    }
}

// Long names are split like on keyboards
fn key_rows(key: &str) -> (String, String) {
    let short = match key {
        "ArrowUp" => "Up",
        "ArrowDown" => "Down",
        "ArrowLeft" => "Left",
        "ArrowRight" => "Right",
        "Delete" => "Del",
        "Insert" => "Ins",
        "Escape" => "Esc",
        "Backspace" => return ("Back".to_string(), "space".to_string()),
        _ => key,
    };
    let mut words: Vec<String> = Vec::new();
    for c in short.chars() {
        match words.last_mut() {
            Some(word) if !c.is_uppercase() => word.push(c),
            _ => words.push(c.to_string()),
        }
    }
    if words.is_empty() {
        return Default::default();
    }
    let first = words.remove(0);
    (first, words.join(" "))
}

fn key_name(physical: PhysicalKey, logical: &Key, without_modifiers: &Key) -> Option<String> {
    // Also keys of the numeric keypad when Num Lock is off
    if let Key::Named(named) = logical {
        return (!is_modifier(*named)).then(|| format!("{named:?}"));
    }
    let name_on_us_layout = match physical {
        PhysicalKey::Code(code) => us_name(code),
        PhysicalKey::Unidentified(_) => None,
    };
    if name_on_us_layout
        .as_ref()
        .is_some_and(|name| name.starts_with(|c: char| c.is_ascii_digit()))
    {
        return name_on_us_layout;
    }
    match without_modifiers {
        Key::Character(text) if text.chars().all(|c| c.is_ascii_graphic()) => Some(text.to_uppercase()),
        // The same shortcut has to work after switching for example to a Cyrillic layout
        Key::Character(text) => name_on_us_layout.or_else(|| Some(text.to_uppercase())),
        _ => name_on_us_layout,
    }
}

fn is_modifier(key: NamedKey) -> bool {
    matches!(
        key,
        NamedKey::Alt
            | NamedKey::AltGraph
            | NamedKey::Control
            | NamedKey::Fn
            | NamedKey::FnLock
            | NamedKey::Hyper
            | NamedKey::Meta
            | NamedKey::Shift
            | NamedKey::Super
            | NamedKey::Symbol
            | NamedKey::SymbolLock
    )
}

fn us_name(code: KeyCode) -> Option<String> {
    let symbol = match code {
        KeyCode::Backquote => "`",
        KeyCode::Backslash => "\\",
        KeyCode::BracketLeft => "[",
        KeyCode::BracketRight => "]",
        KeyCode::Comma => ",",
        KeyCode::Equal => "=",
        KeyCode::Minus => "-",
        KeyCode::Period => ".",
        KeyCode::Quote => "'",
        KeyCode::Semicolon => ";",
        KeyCode::Slash => "/",
        _ => {
            let name = format!("{code:?}");
            return ["Key", "Digit", "Numpad"]
                .iter()
                .filter_map(|group| name.strip_prefix(group))
                .find(|name| name.len() == 1)
                .map(str::to_string);
        }
    };
    Some(symbol.to_string())
}

/// Remembers every pressed key just before Slint delivers it to the focused element.
///
/// Slint gives only the text that a key types, which for digits depends on the layout and modifiers.
pub(crate) fn connect_pressed_shortcut(app: &MainWindow) {
    let a = app.as_weak();
    let mut modifiers = ModifiersState::empty();
    app.window().on_winit_window_event(move |window, event| {
        match event {
            WindowEvent::ModifiersChanged(new) => modifiers = new.state(),
            WindowEvent::KeyboardInput {
                event,
                is_synthetic: false,
                ..
            } if event.state.is_pressed() && !event.repeat => {
                let shortcut = Shortcut::from_event(event, modifiers);
                let text = shortcut.map_or_default(|shortcut| shortcut.to_string());
                if let Some(app) = a.upgrade() {
                    app.global::<GuiState>().set_pressed_shortcut(text.into());
                }
                if matches!(event.logical_key, Key::Named(NamedKey::NumLock | NamedKey::CapsLock)) {
                    let text = KEY_WITHOUT_TEXT;
                    window.dispatch_event(SlintEvent::KeyPressed { text: text.into() });
                    window.dispatch_event(SlintEvent::KeyReleased { text: text.into() });
                }
            }
            _ => {}
        }
        EventResult::Propagate
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn character(text: &str) -> Key {
        Key::Character(text.into())
    }

    #[test]
    fn shortcuts_are_the_same_after_saving() {
        for text in ["1", "Ctrl+Alt+Shift+0", "Alt++", "+", "Meta+F13", "Shift+NumLock"] {
            assert_eq!(Shortcut::parse(text).unwrap().to_string(), text);
        }
        assert_eq!(Shortcut::parse(""), None);
        assert_eq!(Shortcut::parse("Ctrl+"), None);
    }

    #[test]
    fn long_key_names_have_two_rows() {
        for (key, first, second) in [
            ("NumLock", "Num", "Lock"),
            ("PageDown", "Page", "Down"),
            ("Backspace", "Back", "space"),
            ("AudioVolumeUp", "Audio", "Volume Up"),
            ("Delete", "Del", ""),
            ("F12", "F12", ""),
            ("A", "A", ""),
            ("0", "0", ""),
        ] {
            assert_eq!(key_rows(key), (first.to_string(), second.to_string()), "{key}");
        }
    }

    #[test]
    fn label_has_separate_shift() {
        let label = Shortcut::parse("Ctrl+Shift+NumLock").unwrap().label();
        assert!(label.shift);
        assert_eq!((label.key.as_str(), label.key_second_row.as_str()), ("Num", "Lock"));
        assert!(!label.modifiers.contains("Shift"));
        assert!(label.text.ends_with("+Shift+Num Lock"));
    }

    #[test]
    fn digits_do_not_depend_on_layout_and_modifiers() {
        let digit = PhysicalKey::Code(KeyCode::Digit1);
        for (logical, without_modifiers) in [("1", "1"), ("!", "1"), ("&", "&"), ("\u{b9}", "1")] {
            let name = key_name(digit, &character(logical), &character(without_modifiers));
            assert_eq!(name.as_deref(), Some("1"), "{logical}");
        }
        let numpad = PhysicalKey::Code(KeyCode::Numpad1);
        assert_eq!(key_name(numpad, &character("1"), &character("1")).as_deref(), Some("1"));
        let end = Key::Named(NamedKey::End);
        assert_eq!(key_name(numpad, &end, &end).as_deref(), Some("End"));
    }

    #[test]
    fn letters_follow_the_layout_when_it_has_them() {
        let key = PhysicalKey::Code(KeyCode::KeyQ);
        for (typed, name) in [("q", "Q"), ("a", "A"), ("\u{439}", "Q")] {
            assert_eq!(
                key_name(key, &character(typed), &character(typed)).as_deref(),
                Some(name)
            );
        }
        let bracket = PhysicalKey::Code(KeyCode::BracketLeft);
        assert_eq!(
            key_name(bracket, &character("{"), &character("[")).as_deref(),
            Some("[")
        );
    }

    #[test]
    fn modifier_alone_is_not_a_shortcut() {
        let shift = Key::Named(NamedKey::Shift);
        assert_eq!(key_name(PhysicalKey::Code(KeyCode::ShiftLeft), &shift, &shift), None);
    }
}
