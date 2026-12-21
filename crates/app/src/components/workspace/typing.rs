//! Typing keyboard to piano.

use gpui::component::WindowExt as _;
use gpui::{App, Context, KeyUpEvent, Keystroke, ModifiersChangedEvent, Window};
use studio_state::AppState;

use super::config::INPUT_CONTEXT;
use super::live_input::Source;
use super::types::Workspace;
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

impl Workspace {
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
            let typing_text = window
                .context_stack()
                .iter()
                .any(|context| context.contains(INPUT_CONTEXT));
            if typing_text || window.has_active_dialog(cx) {
                return;
            }
            cx.stop_propagation();
            let _ = workspace.update(cx, |this, cx| {
                this.live_down(Source::Typing(key), PIANO_VELOCITY, cx)
            });
        });
        self._subscriptions.push(subscription);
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
    pub(super) fn modifiers_changed(
        &mut self,
        event: &ModifiersChangedEvent,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if event.modifiers.platform {
            self.release_notes(cx);
        }
    }

    /// Ends every typed note.
    pub(super) fn release_notes(&mut self, cx: &mut Context<Self>) {
        self.release_live(|source| matches!(source, Source::Typing(_)), cx);
    }
}
