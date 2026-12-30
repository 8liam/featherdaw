//! Typing keyboard to piano.

use std::fmt::Write as _;

use gpui::component::WindowExt as _;
use gpui::{App, Context, KeyUpEvent, Keystroke, ModifiersChangedEvent, Window};
use studio_host_common::TypedKey;
use studio_state::AppState;

use super::config::INPUT_CONTEXT;
use super::live_input::Source;
use super::types::{PanelId, Workspace};
use crate::keymap::{PIANO_BASE_KEY, PIANO_KEYS, PIANO_VELOCITY};

/// The MIDI key a plain keystroke plays.
fn piano_key(keystroke: &Keystroke) -> Option<u8> {
    let modifiers = keystroke.modifiers;
    if modifiers.control || modifiers.alt || modifiers.shift || modifiers.platform {
        return None;
    }
    PIANO_KEYS
        .iter()
        .find(|(key, _)| *key == keystroke.key)
        .map(|(_, offset)| PIANO_BASE_KEY + offset)
}

/// The MIDI key of a character.
fn key_of(character: char) -> Option<u8> {
    let mut utf8 = [0; 4];
    let name: &str = character.encode_utf8(&mut utf8);
    PIANO_KEYS
        .iter()
        .find(|(key, _)| *key == name)
        .map(|(_, offset)| PIANO_BASE_KEY + offset)
}

/// Tells the windows of third-party plugins which keys play.
pub(super) fn share_piano_keys(on: bool) {
    let mut keys = String::new();
    if on {
        for (key, _) in PIANO_KEYS {
            let _ = keys.write_str(key);
        }
    }
    studio_host_common::set_piano_keys(&keys);
}

/// Whether a text or number field has the keyboard.
fn in_text_field(window: &Window) -> bool {
    window
        .context_stack()
        .iter()
        .any(|context| context.contains(INPUT_CONTEXT))
}

impl Workspace {
    /// A press next to a text field in a plugin panel ends typing in it, so
    /// the keys play again. A press on the field gives it the focus back.
    pub(super) fn leave_plugin_text(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if in_text_field(window)
            && let Some(id @ PanelId::Plugin(_)) = self.focused_panel(window, cx)
        {
            self.focus_panel(id, window, cx);
        }
    }

    /// Takes piano keys before any key binding sees them.
    pub(super) fn intercept_typing(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let workspace = cx.weak_entity();
        let target = window.window_handle();
        let subscription = App::intercept_keystrokes(cx, move |event, window, cx| {
            if window.window_handle() != target
                || !AppState::global(cx).workspace.read(cx).typing_piano
            {
                return;
            }
            let Some(key) = piano_key(&event.keystroke) else {
                return;
            };
            if in_text_field(window) || window.has_active_dialog(cx) {
                return;
            }
            cx.stop_propagation();
            let _ = workspace.update(cx, |this, cx| {
                this.live_down(Source::Typing(key), PIANO_VELOCITY, cx)
            });
        });
        self._subscriptions.push(subscription);
    }

    /// Plays the piano keys typed in the windows of third-party plugins. Call
    /// it once: those windows have one listener in the whole process.
    pub(crate) fn hear_plugin_windows(&mut self, cx: &mut Context<Self>) {
        let (keys, queue) = async_channel::unbounded();
        studio_host_common::listen_to_typing(move |key| {
            let _ = keys.try_send(key);
        });
        self.live._typed = Some(cx.spawn(async move |this, cx| {
            while let Ok(key) = queue.recv().await {
                if this.update(cx, |this, cx| this.typed(key, cx)).is_err() {
                    break;
                }
            }
        }));
    }

    pub(super) fn typed(&mut self, key: TypedKey, cx: &mut Context<Self>) {
        match key {
            TypedKey::Down(character) => {
                // It may have been on its way when typing went off.
                if AppState::global(cx).workspace.read(cx).typing_piano
                    && let Some(key) = key_of(character)
                {
                    self.live_down(Source::Typing(key), PIANO_VELOCITY, cx);
                }
            }
            TypedKey::Up(character) => {
                if let Some(key) = key_of(character) {
                    self.live_up(Source::Typing(key), cx);
                }
            }
            TypedKey::ReleaseAll => self.release_notes(cx),
        }
    }

    pub(super) fn key_up(&mut self, event: &KeyUpEvent, _: &mut Window, cx: &mut Context<Self>) {
        if let Some((_, offset)) = PIANO_KEYS
            .iter()
            .find(|(key, _)| *key == event.keystroke.key)
        {
            self.live_up(Source::Typing(PIANO_BASE_KEY + offset), cx);
        }
    }

    /// macOS sends no key up for a key released while Command is down, so
    /// a typed note held into a Command chord ends when Command goes down.
    /// Shift turns a held 2 into another key, whose key up would not match.
    pub(super) fn modifiers_changed(
        &mut self,
        event: &ModifiersChangedEvent,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if event.modifiers.platform || event.modifiers.shift {
            self.release_notes(cx);
        }
    }

    /// Ends every typed note.
    pub(super) fn release_notes(&mut self, cx: &mut Context<Self>) {
        self.release_live(|source| matches!(source, Source::Typing(_)), cx);
    }
}
