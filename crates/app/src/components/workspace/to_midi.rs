//! The Convert to MIDI dialog of an audio clip.

use gpui::component::WindowExt as _;
use gpui::component::button::{Button, ButtonVariants as _};
use gpui::component::checkbox::Checkbox;
use gpui::component::dialog::DialogFooter;
use gpui::component::notification::Notification;
use gpui::{App, AppContext as _, Context, Entity, ParentElement as _, Styled as _, Window, div};
use studio_control::{
    AudioSourceSpec, AudioToMidiSpec, DrumTargetSpec, MidiModeSpec, MidiPartView, Response,
    drum_channels,
};
use studio_core::{ChannelId, ClipId, PatternId, Project};
use studio_state::AppState;

use super::config::*;
use super::export::{choices, row};
use super::files::notify_error;
use super::types::{MidiChoice, MidiPlayOn, Workspace};
use crate::audio_to_midi::convert;

impl MidiChoice {
    /// The request for `clip`, with only the options its mode shows.
    pub(super) fn spec(
        &self,
        clip: ClipId,
        project: &Project,
        pattern: PatternId,
        selected: Option<ChannelId>,
    ) -> AudioToMidiSpec {
        let drums = self.mode == MidiModeSpec::Drums;
        let pitched = !drums;
        let mut spec = AudioToMidiSpec::new(AudioSourceSpec::Clip { clip }, self.mode);
        spec.grid = self.grid;
        spec.pattern = self.current_pattern.then_some(pattern);
        spec.min_note_ms = self.min_note_ms.filter(|_| pitched);
        spec.scale = self.scale.filter(|_| pitched);
        spec.root = spec.scale.map(|_| self.root);
        spec.bends = self.bends && self.mode == MidiModeSpec::Melodic;
        spec.voices = self.voices.filter(|_| self.mode == MidiModeSpec::Chords);
        spec.sensitivity = self
            .sensitivity
            .filter(|_| self.mode != MidiModeSpec::Melodic);
        match self.play_on {
            MidiPlayOn::Selected => spec.channel = selected,
            MidiPlayOn::Rack if drums => {
                let target = |channel: Option<ChannelId>| {
                    channel.map(|channel| DrumTargetSpec {
                        channel: Some(channel),
                        key: None,
                    })
                };
                [spec.kick, spec.snare, spec.hat] = drum_channels(project).map(target);
            }
            MidiPlayOn::Rack | MidiPlayOn::New => {}
        }
        spec
    }
}

impl Workspace {
    /// Opens the conversion options for the audio clip `clip`.
    pub(super) fn convert_to_midi(
        &mut self,
        clip: ClipId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let draft: Entity<MidiChoice> = cx.new(|_| MidiChoice::default());
        let workspace = cx.weak_entity();
        window.open_dialog(cx, move |dialog, _, cx| {
            let choice = *draft.read(cx);
            let toggle = |change: fn(&mut MidiChoice, bool)| {
                let draft = draft.clone();
                move |checked: &bool, window: &mut Window, cx: &mut App| {
                    draft.update(cx, |choice, _| change(choice, *checked));
                    window.refresh();
                }
            };
            let melodic = choice.mode == MidiModeSpec::Melodic;
            let chords = choice.mode == MidiModeSpec::Chords;
            let drums = choice.mode == MidiModeSpec::Drums;
            let modes = choices("midi-mode", &MIDI_MODES, choice.mode, &draft, |c, v| {
                c.mode = v;
            });
            let grids = choices("midi-grid", &MIDI_GRIDS, choice.grid, &draft, |c, v| {
                c.grid = v;
            });
            let lengths = choices(
                "midi-min-note",
                &MIDI_MIN_NOTES,
                choice.min_note_ms,
                &draft,
                |c, v| c.min_note_ms = v,
            );
            let voices = choices(
                "midi-voices",
                &MIDI_VOICES,
                choice.voices,
                &draft,
                |c, v| c.voices = v,
            );
            let sensitivities = choices(
                "midi-sensitivity",
                &MIDI_SENSITIVITIES,
                choice.sensitivity,
                &draft,
                |c, v| c.sensitivity = v,
            );
            let scales = choices("midi-scale", &MIDI_SCALES, choice.scale, &draft, |c, v| {
                c.scale = v;
            });
            let roots = choices("midi-root", &MIDI_ROOTS, choice.root, &draft, |c, v| {
                c.root = v;
            });
            let targets: &'static [_] = if drums {
                &MIDI_DRUM_TARGETS
            } else {
                &MIDI_TARGETS
            };
            let play_on = choices(
                "midi-play-on",
                targets,
                choice.play_on.shown(choice.mode),
                &draft,
                |c, v| c.play_on = v,
            );
            let start = workspace.clone();
            dialog
                .title(MIDI_TITLE)
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_3()
                        .child(row(MIDI_MODE, modes))
                        .child(row(MIDI_GRID, grids))
                        .children((!drums).then(|| row(MIDI_MIN_NOTE, lengths)))
                        .children(chords.then(|| row(MIDI_VOICE_COUNT, voices)))
                        .children((!melodic).then(|| row(MIDI_SENSITIVITY, sensitivities)))
                        .children((!drums).then(|| row(MIDI_SCALE, scales)))
                        .children((!drums && choice.scale.is_some()).then(|| row(MIDI_ROOT, roots)))
                        .child(row(MIDI_PLAY_ON, play_on))
                        .children(melodic.then(|| {
                            Checkbox::new("midi-bends")
                                .label(MIDI_BENDS)
                                .checked(choice.bends)
                                .on_click(toggle(|choice, on| choice.bends = on))
                        }))
                        .child(
                            Checkbox::new("midi-current-pattern")
                                .label(MIDI_CURRENT_PATTERN)
                                .checked(choice.current_pattern)
                                .on_click(toggle(|choice, on| choice.current_pattern = on)),
                        ),
                )
                .footer(
                    DialogFooter::new()
                        .child(
                            Button::new("midi-cancel")
                                .label(EXPORT_CANCEL)
                                .on_click(|_, window, cx| window.close_dialog(cx)),
                        )
                        .child(
                            Button::new("midi-start")
                                .primary()
                                .label(MIDI_START)
                                .on_click(move |_, window, cx| {
                                    window.close_dialog(cx);
                                    let _ = start.update(cx, |this, cx| {
                                        this.start_midi_conversion(clip, choice, window, cx);
                                    });
                                }),
                        ),
                )
        });
    }

    /// Converts in the background, then shows the pattern it wrote.
    pub(super) fn start_midi_conversion(
        &mut self,
        clip: ClipId,
        choice: MidiChoice,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let app = AppState::global(cx);
        let state = app.workspace.read(cx);
        let spec = choice.spec(
            clip,
            app.project.read(cx).project(),
            state.current_pattern,
            state.selected_channels.first().copied(),
        );
        let task = convert(spec, cx);
        cx.spawn_in(window, async move |this, cx| {
            let result = task.await;
            let _ = this.update_in(cx, |_, window, cx| match result {
                Ok(Response::AudioToMidi { pattern, parts }) => {
                    show_notes(choice.mode, pattern, &parts, window, cx);
                }
                Ok(_) => {}
                Err(error) => notify_error(format!("{MIDI_FAILED}: {error}"), window, cx),
            });
        })
        .detach();
    }
}

/// Selects the pattern, with a melody or chords in the piano roll, and says
/// how many notes it got.
fn show_notes(
    mode: MidiModeSpec,
    pattern: PatternId,
    parts: &[MidiPartView],
    window: &mut Window,
    cx: &mut App,
) {
    let workspace = AppState::global(cx).workspace.clone();
    workspace.update(cx, |state, cx| match parts.first() {
        Some(part) if mode != MidiModeSpec::Drums => {
            state.open_piano_roll(Some(pattern), part.channel, cx);
        }
        _ => state.set_current_pattern(pattern, cx),
    });
    let notes: usize = parts.iter().map(|part| part.notes).sum();
    let notice = format!("{MIDI_DONE}: {notes}");
    window.push_notification(Notification::success(notice), cx);
}
