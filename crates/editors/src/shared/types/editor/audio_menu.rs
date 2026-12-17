//! The audio clip entries of the clip menu: fade curves, time stretch,
//! pitch shift, varispeed and reverse.

use gpui::component::menu::{PopupMenu, PopupMenuItem};
use gpui::{Context, WeakEntity, Window};
use studio_core::time::ticks_per_bar;
use studio_core::{
    AudioClipParams, Bpm, CLIP_PITCH_CENTS_MAX, CLIP_PITCH_CENTS_MIN, ChannelKind, Clip,
    ClipSource, ClipStretch, FadeCurve, SECONDS_PER_MINUTE, Tick, TimeSignature,
};
use studio_state::AppState;

use super::Editor;
use crate::playlist::config::*;
use crate::shared::types::{Change, Item};

/// Adds the fade curve and stretch submenus for the audio clip `item`.
pub(super) fn submenus(
    menu: PopupMenu,
    editor: &WeakEntity<Editor>,
    item: Item,
    window: &mut Window,
    cx: &mut Context<PopupMenu>,
) -> PopupMenu {
    let curves = editor.clone();
    let stretches = editor.clone();
    let audio = match item {
        Item::Clip {
            clip:
                Clip {
                    source: ClipSource::Audio { audio, .. },
                    ..
                },
            ..
        } => audio,
        _ => AudioClipParams::default(),
    };
    menu.item(
        PopupMenuItem::new(EDIT_AUDIO_ITEM).on_click(move |_, _, cx| {
            open_in_audio_editor(item, cx);
        }),
    )
    .submenu(FADE_CURVE_SUBMENU, window, cx, move |menu, _, _| {
        FADE_CURVES.into_iter().fold(menu, |menu, (curve, label)| {
            let editor = curves.clone();
            menu.item(PopupMenuItem::new(label).on_click(move |_, _, cx| {
                let _ = editor.update(cx, |editor, cx| {
                    editor.edit_audio(item, FADE, cx, |_, audio, _| set_curve(audio, curve));
                });
            }))
        })
    })
    .submenu(STRETCH_SUBMENU, window, cx, move |menu, _, _| {
        let entry = |label: &'static str, change: AudioChange| {
            let editor = stretches.clone();
            PopupMenuItem::new(label).on_click(move |_, _, cx| {
                let _ = editor.update(cx, |editor, cx| editor.change_audio(item, change, cx));
            })
        };
        let menu = STRETCH_STEPS
            .into_iter()
            .fold(menu, |menu, (label, factor)| {
                menu.item(entry(label, AudioChange::Stretch(factor)))
            });
        let menu = PITCH_STEPS.into_iter().fold(menu, |menu, (label, cents)| {
            menu.item(entry(label, AudioChange::Pitch(cents)))
        });
        menu.item(entry(FIT_TO_TEMPO_ITEM, AudioChange::FitTempo))
            .item(entry(RESET_STRETCH_ITEM, AudioChange::Reset))
            .separator()
            .item(entry(VARISPEED_ITEM, AudioChange::Varispeed).checked(audio.varispeed))
            .item(entry(REVERSE_ITEM, AudioChange::Reverse).checked(audio.reverse))
    })
}

/// Opens the file the audio clip `item` plays in the audio editor.
fn open_in_audio_editor(item: Item, cx: &mut gpui::App) {
    let Item::Clip { clip, .. } = item else {
        return;
    };
    let ClipSource::Audio { channel, .. } = clip.source else {
        return;
    };
    let app = AppState::global(cx);
    let project = app.project.read(cx).project();
    let path = project
        .channel(channel)
        .and_then(|channel| match channel.kind {
            ChannelKind::AudioClip { sample } => project.sample(sample),
            _ => None,
        })
        .map(|sample| sample.path.clone());
    if let Some(path) = path {
        let workspace = app.workspace.clone();
        workspace.update(cx, |state, cx| state.open_audio_editor(path, cx));
    }
}

/// One clip menu stretch or pitch entry.
#[derive(Debug, Clone, Copy, PartialEq)]
enum AudioChange {
    /// Multiplies the time ratio.
    Stretch(f64),
    /// Adds cents.
    Pitch(i16),
    /// Fits the sample to whole bars and follows the tempo.
    FitTempo,
    /// Original speed and pitch.
    Reset,
    /// Toggles tape-style pitch that also changes the speed.
    Varispeed,
    /// Toggles playing backwards.
    Reverse,
}

fn set_curve(audio: &mut AudioClipParams, curve: FadeCurve) {
    audio.fade_in_curve = curve;
    audio.fade_out_curve = curve;
}

/// The tempo a sample of `seconds` was recorded at if it spans a whole
/// number of bars: the nearest such count, at least one.
fn whole_bar_tempo(seconds: f64, tempo: Bpm, signature: TimeSignature) -> Option<Bpm> {
    if seconds <= 0.0 {
        return None;
    }
    let beats_per_bar = ticks_per_bar(signature).0 as f64 / f64::from(studio_core::PPQ);
    let bars = (seconds * tempo.0 / SECONDS_PER_MINUTE / beats_per_bar)
        .round()
        .max(1.0);
    Some(Bpm(bars * beats_per_bar * SECONDS_PER_MINUTE / seconds))
}

/// Sets the stretch and scales the clip so it keeps the same audio.
fn restretch(clip: &mut Clip, audio: &mut AudioClipParams, stretch: ClipStretch, tempo: Bpm) {
    rescaled(clip, audio, tempo, |audio| audio.stretch = stretch);
}

/// Applies `change` and scales the clip by the change in time ratio, so it
/// keeps the same audio.
fn rescaled(
    clip: &mut Clip,
    audio: &mut AudioClipParams,
    tempo: Bpm,
    change: impl FnOnce(&mut AudioClipParams),
) {
    let before = audio.time_ratio(tempo);
    change(audio);
    let after = audio.time_ratio(tempo);
    clip.length = Tick(((clip.length.0 as f64 * after / before).round() as u64).max(1));
    audio.fade_in = audio.fade_in.min(clip.length);
    audio.fade_out = audio.fade_out.min(clip.length);
}

impl Editor {
    /// Changes the audio settings of the clip `item` as one undo step.
    fn edit_audio(
        &mut self,
        item: Item,
        label: &'static str,
        cx: &mut Context<Self>,
        change: impl FnOnce(&mut Clip, &mut AudioClipParams, Bpm),
    ) {
        let Item::Clip { mut clip, row } = item else {
            return;
        };
        let tempo = AppState::global(cx).project.read(cx).project().tempo;
        let ClipSource::Audio { mut audio, .. } = clip.source else {
            return;
        };
        change(&mut clip, &mut audio, tempo);
        if let ClipSource::Audio { audio: target, .. } = &mut clip.source {
            *target = audio;
        }
        self.apply_items(
            label,
            vec![(Change::Replace, vec![Item::Clip { clip, row }])],
            cx,
        );
    }

    fn change_audio(&mut self, item: Item, change: AudioChange, cx: &mut Context<Self>) {
        let source_seconds = match item {
            Item::Clip {
                clip:
                    Clip {
                        source: ClipSource::Audio { channel, .. },
                        ..
                    },
                ..
            } => {
                let state = AppState::global(cx);
                let project = state.project.read(cx).project();
                match project.channel(channel).map(|channel| &channel.kind) {
                    Some(&ChannelKind::AudioClip { sample }) => state
                        .samples
                        .read(cx)
                        .buffer(sample)
                        .filter(|buffer| buffer.sample_rate > 0)
                        .map(|buffer| buffer.frames as f64 / f64::from(buffer.sample_rate)),
                    _ => None,
                }
            }
            _ => None,
        };
        let signature = AppState::global(cx)
            .project
            .read(cx)
            .project()
            .time_signature;
        self.edit_audio(item, STRETCH, cx, |clip, audio, tempo| match change {
            AudioChange::Stretch(factor) => {
                let stretch = ClipStretch::from_ratio(audio.stretch_ratio(tempo) * factor);
                restretch(clip, audio, stretch, tempo);
            }
            AudioChange::Pitch(cents) => rescaled(clip, audio, tempo, |audio| {
                audio.pitch_cents = audio
                    .pitch_cents
                    .saturating_add(cents)
                    .clamp(CLIP_PITCH_CENTS_MIN, CLIP_PITCH_CENTS_MAX);
            }),
            AudioChange::FitTempo => {
                if let Some(source) =
                    source_seconds.and_then(|seconds| whole_bar_tempo(seconds, tempo, signature))
                {
                    restretch(clip, audio, ClipStretch::from_source_tempo(source), tempo);
                }
            }
            AudioChange::Reset => rescaled(clip, audio, tempo, |audio| {
                audio.pitch_cents = 0;
                audio.stretch = ClipStretch::Off;
            }),
            AudioChange::Varispeed => rescaled(clip, audio, tempo, |audio| {
                audio.varispeed = !audio.varispeed;
            }),
            AudioChange::Reverse => audio.reverse = !audio.reverse,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_loop_fits_the_nearest_whole_number_of_bars() {
        let signature = TimeSignature::default();
        // Two bars of 4/4 at 100 BPM last 4.8 s; at 120 BPM they fit 2 bars.
        let source = whole_bar_tempo(4.8, Bpm(120.0), signature).unwrap();
        assert!((source.0 - 100.0).abs() < 1e-9, "{source:?}");
        // Very short audio still fits one bar.
        let short = whole_bar_tempo(0.5, Bpm(120.0), signature).unwrap();
        assert!((short.0 - 480.0).abs() < 1e-9, "{short:?}");
        assert!(whole_bar_tempo(0.0, Bpm(120.0), signature).is_none());
    }
}
