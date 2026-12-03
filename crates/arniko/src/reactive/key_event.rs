//! Arniko's own keyboard event, independent of the rendering engine.
//!
//! Handlers registered with [`EventRouter::on_key`](super::EventRouter::on_key)
//! receive a [`KeyEvent`]. The field types come from the standalone
//! `keyboard-types` crate (W3C UI Events names), which every backend can
//! produce; the engine-specific event is converted at the edge.

use keyboard_types::{Code, Key, Location, Modifiers};

/// Whether a key went down or up.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum KeyState {
    Pressed,
    Released,
}

impl KeyState {
    pub fn is_pressed(self) -> bool {
        matches!(self, KeyState::Pressed)
    }
}

/// A keyboard event delivered to arniko handlers.
#[derive(Clone, Debug)]
pub struct KeyEvent {
    /// The logical key (`Key::Enter`, `Key::Character("a")`).
    pub key: Key,
    /// The physical key. `Code::Unidentified` when the backend has no code.
    pub code: Code,
    /// Modifiers held.
    pub modifiers: Modifiers,
    /// Where on the keyboard the key is.
    pub location: Location,
    /// Whether this is an auto-repeat.
    pub is_auto_repeating: bool,
    /// Whether this belongs to an IME composition.
    pub is_composing: bool,
    /// Down or up.
    pub state: KeyState,
    /// The text the key produced, if any.
    pub text: Option<String>,
}

impl From<&bliss::traits::events::BlissKeyEvent> for KeyEvent {
    fn from(e: &bliss::traits::events::BlissKeyEvent) -> Self {
        KeyEvent {
            key: e.key.clone(),
            code: e.code,
            modifiers: e.modifiers,
            location: e.location,
            is_auto_repeating: e.is_auto_repeating,
            is_composing: e.is_composing,
            state: match e.state {
                bliss::traits::events::KeyState::Pressed => KeyState::Pressed,
                bliss::traits::events::KeyState::Released => KeyState::Released,
            },
            text: e.text.as_ref().map(|t| t.to_string()),
        }
    }
}

impl From<&KeyEvent> for bliss::traits::events::BlissKeyEvent {
    fn from(e: &KeyEvent) -> Self {
        bliss::traits::events::BlissKeyEvent {
            key: e.key.clone(),
            code: e.code,
            modifiers: e.modifiers,
            location: e.location,
            is_auto_repeating: e.is_auto_repeating,
            is_composing: e.is_composing,
            state: match e.state {
                KeyState::Pressed => bliss::traits::events::KeyState::Pressed,
                KeyState::Released => bliss::traits::events::KeyState::Released,
            },
            text: e.text.as_deref().map(Into::into),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bliss_round_trip_keeps_every_field() {
        let src = bliss::traits::events::BlissKeyEvent {
            key: Key::Enter,
            code: Code::Enter,
            modifiers: Modifiers::CONTROL,
            location: Location::Standard,
            is_auto_repeating: true,
            is_composing: false,
            state: bliss::traits::events::KeyState::Pressed,
            text: Some("x".into()),
        };
        let ours = KeyEvent::from(&src);
        assert_eq!(ours.key, Key::Enter);
        assert_eq!(ours.text.as_deref(), Some("x"));
        let back = bliss::traits::events::BlissKeyEvent::from(&ours);
        assert_eq!(back.code, Code::Enter);
        assert_eq!(back.modifiers, Modifiers::CONTROL);
        assert!(back.is_auto_repeating);
        assert_eq!(back.text.as_deref(), Some("x"));
    }
}
