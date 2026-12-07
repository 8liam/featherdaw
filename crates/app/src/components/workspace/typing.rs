//! Typing keyboard to piano.

use gpui::component::WindowExt as _;
use gpui::{App, Context, KeyUpEvent, Keystroke, Window};
use studio_core::EngineCommand;
use studio_state::AppState;

use super::config::INPUT_CONTEXT;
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
            let name = event.keystroke.key.clone();
            let _ = workspace.update(cx, |this, cx| this.press_note(name, key, cx));
        });
        self._subscriptions.push(subscription);
    }

    fn press_note(&mut self, name: String, key: u8, cx: &mut Context<Self>) {
        // Key repeat sends more presses of a held key.
        if self.held.contains_key(&name) {
            return;
        }
        let app = AppState::global(cx);
        let Some(channel) = app
            .workspace
            .read(cx)
            .selected_channels
            .first()
            .and_then(|id| app.project.read(cx).project().channel_index(*id))
        else {
            return;
        };
        let channel = channel as u32;
        self.held.insert(name, (channel, key));
        self.send(
            EngineCommand::NoteOn {
                channel,
                key,
                velocity: PIANO_VELOCITY,
            },
            cx,
        );
    }

    pub(super) fn key_up(&mut self, event: &KeyUpEvent, _: &mut Window, cx: &mut Context<Self>) {
        if let Some((channel, key)) = self.held.remove(&event.keystroke.key) {
            self.send(EngineCommand::NoteOff { channel, key }, cx);
        }
    }

    /// Ends every typed note.
    pub(super) fn release_notes(&mut self, cx: &mut Context<Self>) {
        let held: Vec<_> = self.held.drain().map(|(_, note)| note).collect();
        for (channel, key) in held {
            self.send(EngineCommand::NoteOff { channel, key }, cx);
        }
    }
}
