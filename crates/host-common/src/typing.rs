//! The typing keyboard in third-party plugin windows.
//!
//! The app says which characters are piano keys. Editor windows offer every
//! plain key press here before the plugin sees it, and the taken ones go to
//! the listener: the app itself, or the helper process that passes them on.

use std::sync::{Mutex, MutexGuard, PoisonError};

use serde::{Deserialize, Serialize};

/// What the typing keyboard did in a plugin window.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TypedKey {
    /// The key with this character went down.
    Down(char),
    /// It came up.
    Up(char),
    /// Every key held in a plugin window ends: the window lost the keyboard
    /// or closed.
    ReleaseAll,
}

type Listener = Box<dyn Fn(TypedKey) + Send>;

/// The keys that play, and those held down.
#[derive(Default)]
struct Keyboard {
    piano: String,
    /// Key codes with the character each had when it went down. A modifier
    /// pressed since can change the character, but not the code.
    held: Vec<(u16, char)>,
}

impl Keyboard {
    /// A key went down. Returns whether it is a piano key, and what to tell
    /// the listener.
    fn press(&mut self, code: u16, character: char, repeat: bool) -> (bool, Option<TypedKey>) {
        if !self.piano.contains(character) {
            return (false, None);
        }
        if repeat || self.held.iter().any(|(held, _)| *held == code) {
            return (true, None);
        }
        self.held.push((code, character));
        (true, Some(TypedKey::Down(character)))
    }

    fn lift(&mut self, code: u16) -> Option<TypedKey> {
        let index = self.held.iter().position(|(held, _)| *held == code)?;
        Some(TypedKey::Up(self.held.swap_remove(index).1))
    }

    fn release(&mut self) -> Option<TypedKey> {
        let any = !self.held.is_empty();
        self.held.clear();
        any.then_some(TypedKey::ReleaseAll)
    }
}

static KEYBOARD: Mutex<Keyboard> = Mutex::new(Keyboard {
    piano: String::new(),
    held: Vec::new(),
});
static LISTENER: Mutex<Option<Listener>> = Mutex::new(None);

fn keyboard() -> MutexGuard<'static, Keyboard> {
    KEYBOARD.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Sets who hears the piano keys of plugin windows in this process. It is
/// called on the thread the key arrives on and must not block.
pub fn listen_to_typing(listener: impl Fn(TypedKey) + Send + 'static) {
    *LISTENER.lock().unwrap_or_else(PoisonError::into_inner) = Some(Box::new(listener));
}

/// Tells the listener about a key, also one a helper process took.
pub fn report_typed(key: TypedKey) {
    let listener = LISTENER.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(listener) = listener.as_ref() {
        listener(key);
    }
}

/// Sets the lower case characters that play notes. An empty text turns the
/// typing keyboard off and ends held keys.
pub fn set_piano_keys(keys: &str) {
    let mut keyboard = keyboard();
    if keyboard.piano == keys {
        return;
    }
    keys.clone_into(&mut keyboard.piano);
    let released = keyboard.release();
    drop(keyboard);
    released.into_iter().for_each(report_typed);
}

/// The characters that play notes, empty while typing to piano is off.
pub fn piano_keys() -> String {
    keyboard().piano.clone()
}

/// Offers a key press without modifiers. True when it was a piano key and
/// the plugin must not see it.
pub fn press_key(code: u16, character: char, repeat: bool) -> bool {
    let (taken, event) = keyboard().press(code, character, repeat);
    event.into_iter().for_each(report_typed);
    taken
}

/// A key came up. True when its press was taken.
pub fn lift_key(code: u16) -> bool {
    let event = keyboard().lift(code);
    event.into_iter().for_each(report_typed);
    event.is_some()
}

/// Ends every key held in a plugin window of this process.
pub fn release_keys() {
    let event = keyboard().release();
    event.into_iter().for_each(report_typed);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn takes_piano_keys_once_and_leaves_the_rest() {
        let mut keyboard = Keyboard {
            piano: "zx2".into(),
            held: Vec::new(),
        };
        assert_eq!(keyboard.press(1, 'p', false), (false, None));
        assert_eq!(keyboard.lift(1), None);
        let down = Some(TypedKey::Down('z'));
        assert_eq!(keyboard.press(6, 'z', false), (true, down));
        assert_eq!(keyboard.press(6, 'z', true), (true, None), "a repeat");
        assert_eq!(keyboard.lift(6), Some(TypedKey::Up('z')));
        assert_eq!(keyboard.lift(6), None);
        assert_eq!(
            keyboard.press(6, 'z', true),
            (true, None),
            "a repeat of a key held since before the window was in front"
        );
    }

    #[test]
    fn releases_only_what_is_held() {
        let mut keyboard = Keyboard {
            piano: "zx2".into(),
            held: Vec::new(),
        };
        assert_eq!(keyboard.release(), None);
        keyboard.press(6, 'z', false);
        keyboard.press(7, 'x', false);
        assert_eq!(keyboard.release(), Some(TypedKey::ReleaseAll));
        assert_eq!(keyboard.lift(6), None);
    }
}
