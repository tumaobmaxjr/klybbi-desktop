use std::fmt;

/// Every key with its group. The names are the same as `KeyboardEvent.code` in web
/// browsers. They mean a place on the keyboard, not a letter, so they don't depend on
/// the language.
const GROUPS: [(&str, &[&str]); 10] = [
    (
        "letters",
        &[
            "KeyA", "KeyB", "KeyC", "KeyD", "KeyE", "KeyF", "KeyG", "KeyH", "KeyI", "KeyJ", "KeyK",
            "KeyL", "KeyM", "KeyN", "KeyO", "KeyP", "KeyQ", "KeyR", "KeyS", "KeyT", "KeyU", "KeyV",
            "KeyW", "KeyX", "KeyY", "KeyZ",
        ],
    ),
    (
        "numbers",
        &[
            "Digit0", "Digit1", "Digit2", "Digit3", "Digit4", "Digit5", "Digit6", "Digit7",
            "Digit8", "Digit9",
        ],
    ),
    (
        "symbols",
        &[
            "Backquote",
            "Minus",
            "Equal",
            "BracketLeft",
            "BracketRight",
            "Backslash",
            "Semicolon",
            "Quote",
            "Comma",
            "Period",
            "Slash",
            "IntlBackslash",
            "IntlRo",
            "IntlYen",
        ],
    ),
    ("editing", &["Space", "Enter", "Backspace", "Tab"]),
    (
        "modifiers",
        &[
            "ShiftLeft",
            "ShiftRight",
            "ControlLeft",
            "ControlRight",
            "AltLeft",
            "AltRight",
            "MetaLeft",
            "MetaRight",
            "CapsLock",
            "ContextMenu",
        ],
    ),
    (
        "arrows",
        &["ArrowUp", "ArrowDown", "ArrowLeft", "ArrowRight"],
    ),
    (
        "navigation",
        &["Insert", "Delete", "Home", "End", "PageUp", "PageDown"],
    ),
    (
        "function",
        &[
            "Escape",
            "F1",
            "F2",
            "F3",
            "F4",
            "F5",
            "F6",
            "F7",
            "F8",
            "F9",
            "F10",
            "F11",
            "F12",
            "F13",
            "F14",
            "F15",
            "F16",
            "F17",
            "F18",
            "F19",
            "F20",
            "F21",
            "F22",
            "F23",
            "F24",
            "PrintScreen",
            "ScrollLock",
            "Pause",
        ],
    ),
    (
        "numpad",
        &[
            "NumLock",
            "Numpad0",
            "Numpad1",
            "Numpad2",
            "Numpad3",
            "Numpad4",
            "Numpad5",
            "Numpad6",
            "Numpad7",
            "Numpad8",
            "Numpad9",
            "NumpadAdd",
            "NumpadSubtract",
            "NumpadMultiply",
            "NumpadDivide",
            "NumpadDecimal",
            "NumpadComma",
            "NumpadEqual",
            "NumpadEnter",
        ],
    ),
    (
        "media",
        &[
            "AudioVolumeUp",
            "AudioVolumeDown",
            "AudioVolumeMute",
            "MediaPlayPause",
            "MediaStop",
            "MediaTrackNext",
            "MediaTrackPrevious",
            "MediaSelect",
            "LaunchMail",
            "LaunchApp1",
            "LaunchApp2",
            "BrowserBack",
            "BrowserForward",
            "BrowserRefresh",
            "BrowserStop",
            "BrowserSearch",
            "BrowserFavorites",
            "BrowserHome",
        ],
    ),
];

/// A place on the keyboard.
///
/// Its name is private: it can't be printed, not even with `{:?}`, so it can't end up
/// in a log by accident.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Key(u8);

impl Key {
    /// Finds a key by its name, such as `KeyA` or `Space`.
    pub fn from_name(name: &str) -> Option<Self> {
        Self::all()
            .zip(names())
            .find(|(_, (_, key))| *key == name)
            .map(|(key, _)| key)
    }

    pub fn all() -> impl Iterator<Item = Self> {
        (0..).map(Self).take(names().count())
    }

    pub(crate) fn index(self) -> usize {
        usize::from(self.0)
    }

    #[cfg(any(feature = "packs", test))]
    pub(crate) fn name_and_group(self) -> (&'static str, &'static str) {
        let (group, name) = names().nth(self.index()).unwrap_or_default();
        (name, group)
    }
}

impl fmt::Debug for Key {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Key(private)")
    }
}

#[cfg(feature = "packs")]
pub(crate) fn is_group(name: &str) -> bool {
    GROUPS.iter().any(|(group, _)| *group == name)
}

/// Each key as group and name, always in the same order.
fn names() -> impl Iterator<Item = (&'static str, &'static str)> {
    GROUPS
        .iter()
        .flat_map(|(group, keys)| keys.iter().map(move |key| (*group, *key)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn every_name_is_unique_and_can_be_found() {
        let all: HashSet<_> = names().map(|(_, key)| key).collect();
        assert_eq!(all.len(), names().count());
        for key in Key::all() {
            assert_eq!(Key::from_name(key.name_and_group().0), Some(key));
        }
        assert_eq!(Key::from_name("Spacebar"), None);
    }

    #[test]
    fn a_key_never_prints_its_name() {
        let key = Key::from_name("KeyA").unwrap();
        assert_eq!(format!("{key:?}"), "Key(private)");
    }
}
