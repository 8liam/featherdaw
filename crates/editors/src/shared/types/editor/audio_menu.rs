//! The audio clip entries of the clip menu: fade curves, time stretch,
//! pitch shift, varispeed, resampling, reverse, gain and the clip's own
//! tempo.

use std::sync::Arc;

use gpui::component::menu::{PopupMenu, PopupMenuItem};
use gpui::{Context, WeakEntity, Window};
use studio_core::time::ticks_per_bar;
use studio_core::{
    AudioClipParams, Bpm, CLIP_GAIN_MILLIBELS_MAX, CLIP_GAIN_MILLIBELS_MIN, CLIP_PITCH_CENTS_MAX,
    CLIP_PITCH_CENTS_MIN, ChannelKind, Clip, ClipId, ClipSource, ClipStretch, FadeCurve,
    SECONDS_PER_MINUTE, SampleBuffer, SampleTarget, StretchMode, Tick, TimeSignature, clip_file,
    target_sample,
};
use studio_media::pitch::clip_voice;
use studio_state::{AppState, PitchSource};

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
    let tempos = editor.clone();
    let stretches = editor.clone();
    let gains = editor.clone();
    let [opened, tuned, timed, stretched, gained] = std::array::from_fn(|_| item.clone());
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
            open_in_audio_editor(&opened, cx);
        }),
    )
    .item(
        PopupMenuItem::new(EDIT_PITCH_ITEM).on_click(move |_, _, cx| {
            open_in_pitch_editor(&tuned, cx);
        }),
    )
    .submenu(
        FADE_IN_CURVE_SUBMENU,
        window,
        cx,
        curve_items(editor, item.clone(), audio.fade_in_curve, |audio| {
            &mut audio.fade_in_curve
        }),
    )
    .submenu(
        FADE_OUT_CURVE_SUBMENU,
        window,
        cx,
        curve_items(editor, item, audio.fade_out_curve, |audio| {
            &mut audio.fade_out_curve
        }),
    )
    .submenu(TEMPO_SUBMENU, window, cx, move |menu, _, _| {
        let source = audio.source_bpm();
        let current = source.map_or(UNKNOWN_TEMPO.to_owned(), |bpm| format!("{:.2} BPM", bpm.0));
        let on = |action: TempoAction| {
            let (editor, item) = (tempos.clone(), timed.clone());
            move |_: &gpui::ClickEvent, window: &mut Window, cx: &mut gpui::App| {
                let _ = editor.update(cx, |editor, cx| {
                    editor.change_tempo(&item, action, window, cx);
                });
            }
        };
        let menu = menu
            .item(PopupMenuItem::new(current).disabled(true))
            .item(
                PopupMenuItem::new(FOLLOW_TEMPO_ITEM)
                    .checked(audio.follows_tempo())
                    .on_click(on(TempoAction::Follow(!audio.follows_tempo()))),
            )
            .separator()
            .item(PopupMenuItem::new(DETECT_TEMPO_ITEM).on_click(on(TempoAction::Detect)))
            .item(PopupMenuItem::new(PROJECT_TEMPO_ITEM).on_click(on(TempoAction::Project)))
            .item(PopupMenuItem::new(TYPE_TEMPO_ITEM).on_click(on(TempoAction::Type)));
        TEMPO_FACTORS
            .into_iter()
            .fold(menu, |menu, (label, factor)| {
                menu.item(
                    PopupMenuItem::new(label)
                        .disabled(source.is_none())
                        .on_click(on(TempoAction::Scale(factor))),
                )
            })
    })
    .submenu(STRETCH_SUBMENU, window, cx, move |menu, _, _| {
        let entry = |label: &'static str, change: AudioChange| {
            let (editor, item) = (stretches.clone(), stretched.clone());
            PopupMenuItem::new(label).on_click(move |_, _, cx| {
                let _ = editor.update(cx, |editor, cx| editor.change_audio(&item, change, cx));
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
            .item(
                entry(RESAMPLE_ITEM, AudioChange::Resample)
                    .checked(audio.stretch_mode == StretchMode::Resample),
            )
            .item(entry(REVERSE_ITEM, AudioChange::Reverse).checked(audio.reverse))
    })
    .submenu(GAIN_SUBMENU, window, cx, move |menu, _, _| {
        let entry = |label: &'static str, millibels: Option<i16>| {
            let (editor, item) = (gains.clone(), gained.clone());
            PopupMenuItem::new(label).on_click(move |_, _, cx| {
                let _ = editor.update(cx, |editor, cx| {
                    editor.edit_audio(&item, GAIN, cx, |_, audio, _| {
                        set_gain(audio, millibels);
                    });
                });
            })
        };
        GAIN_STEPS
            .into_iter()
            .fold(menu, |menu, (label, step)| {
                menu.item(entry(label, Some(step)))
            })
            .item(entry(RESET_GAIN_ITEM, None))
    })
}

/// The entries of one fade curve submenu; `field` is the curve it sets.
fn curve_items(
    editor: &WeakEntity<Editor>,
    item: Item,
    current: FadeCurve,
    field: fn(&mut AudioClipParams) -> &mut FadeCurve,
) -> impl Fn(PopupMenu, &mut Window, &mut Context<PopupMenu>) -> PopupMenu + 'static {
    let editor = editor.clone();
    move |menu, _, _| {
        FADE_CURVES.into_iter().fold(menu, |menu, (curve, label)| {
            let (editor, item) = (editor.clone(), item.clone());
            menu.item(
                PopupMenuItem::new(label)
                    .checked(curve == current)
                    .on_click(move |_, _, cx| {
                        let _ = editor.update(cx, |editor, cx| {
                            editor.edit_audio(&item, FADE, cx, |_, audio, _| *field(audio) = curve);
                        });
                    }),
            )
        })
    }
}

/// One entry of the clip tempo submenu.
#[derive(Debug, Clone, Copy, PartialEq)]
enum TempoAction {
    /// Follows the project tempo, or plays at the original speed.
    Follow(bool),
    /// Reads the tempo from the audio.
    Detect,
    /// Declares the project tempo as the clip's.
    Project,
    /// Opens the properties to type a tempo.
    Type,
    /// Multiplies the declared tempo.
    Scale(f64),
}

/// Opens the file the audio clip `item` plays in the audio editor.
fn open_in_audio_editor(item: &Item, cx: &mut gpui::App) {
    let Item::Clip { clip, .. } = item else {
        return;
    };
    let app = AppState::global(cx);
    let target = SampleTarget::Clip(clip.id);
    if let Ok(path) = target_sample(app.project.read(cx).project(), target) {
        let workspace = app.workspace.clone();
        workspace.update(cx, |state, cx| {
            state.open_audio_editor(path, Some(target), cx);
        });
    }
}

/// Opens the clip in the pitch editor, which can render back into it.
fn open_in_pitch_editor(item: &Item, cx: &mut gpui::App) {
    let Item::Clip { clip, .. } = item else {
        return;
    };
    let project = AppState::global(cx).project.read(cx).project();
    if let Ok((path, _)) = clip_voice(project, clip.id) {
        let clip = Some(clip.id);
        let workspace = AppState::global(cx).workspace.clone();
        workspace.update(cx, |state, cx| {
            state.open_pitch_editor(PitchSource { path, clip }, cx);
        });
    }
}

/// The file an audio clip plays.
fn clip_path(clip: ClipId, cx: &gpui::App) -> Option<std::path::PathBuf> {
    let project = AppState::global(cx).project.read(cx).project();
    let (_, path) = clip_file(project, clip).ok()?;
    Some(path.to_path_buf())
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
    /// Toggles stretching by resampling.
    Resample,
    /// Toggles playing backwards.
    Reverse,
}

/// Adds `step` millibels to the clip gain, or resets it on `None`.
fn set_gain(audio: &mut AudioClipParams, step: Option<i16>) {
    audio.gain_millibels = step.map_or(0, |step| {
        audio
            .gain_millibels
            .saturating_add(step)
            .clamp(CLIP_GAIN_MILLIBELS_MIN, CLIP_GAIN_MILLIBELS_MAX)
    });
}

/// The tempo detected from the beat of `buffer`, when it has one.
fn beat_tempo(buffer: &SampleBuffer, tempo: Bpm, signature: TimeSignature) -> Option<Bpm> {
    let beats_per_bar = ticks_per_bar(signature).0 as f64 / f64::from(studio_core::PPQ);
    studio_analysis::loop_tempo(buffer, beats_per_bar, tempo.0 as f32).map(Bpm)
}

/// The tempo `buffer` was recorded at: detected from its beat when it has
/// one, else the tempo at which it spans a whole number of bars.
fn source_tempo(buffer: &SampleBuffer, tempo: Bpm, signature: TimeSignature) -> Option<Bpm> {
    beat_tempo(buffer, tempo, signature).or_else(|| {
        let seconds = buffer.frames as f64 / f64::from(buffer.sample_rate);
        whole_bar_tempo(seconds, tempo, signature)
    })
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
    rescaled(clip, audio, tempo, |audio| audio.set_stretch(stretch));
}

/// Applies `change` and scales the clip by the change in time ratio, so it
/// keeps the same audio.
pub(in crate::shared) fn rescaled(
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
        item: &Item,
        label: &'static str,
        cx: &mut Context<Self>,
        change: impl FnOnce(&mut Clip, &mut AudioClipParams, Bpm),
    ) {
        let Item::Clip { mut clip, row } = *item else {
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

    /// The loaded sample the audio clip `item` plays.
    fn clip_buffer(item: &Item, cx: &gpui::App) -> Option<Arc<SampleBuffer>> {
        let Item::Clip {
            clip:
                Clip {
                    source: ClipSource::Audio { channel, .. },
                    ..
                },
            ..
        } = *item
        else {
            return None;
        };
        let state = AppState::global(cx);
        match state.project.read(cx).project().channel(channel)?.kind {
            ChannelKind::AudioClip { sample } => state
                .samples
                .read(cx)
                .buffer(sample)
                .filter(|buffer| buffer.sample_rate > 0),
            _ => None,
        }
    }

    fn change_tempo(
        &mut self,
        item: &Item,
        action: TempoAction,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let known = matches!(
            *item,
            Item::Clip { clip: Clip { source: ClipSource::Audio { audio, .. }, .. }, .. }
                if audio.source_bpm().is_some()
        );
        match action {
            TempoAction::Follow(follow) if known || !follow => {
                self.edit_audio(item, CLIP_TEMPO, cx, |clip, audio, project| {
                    rescaled(clip, audio, project, |audio| {
                        audio.set_follow_tempo(follow);
                    });
                });
            }
            TempoAction::Follow(_) => self.detect_tempo(item, true, window, cx),
            TempoAction::Detect => self.detect_tempo(item, false, window, cx),
            TempoAction::Project => self.declare_tempo(item, |_, project| project, cx),
            TempoAction::Scale(factor) => {
                self.declare_tempo(item, |source, _| Bpm(source.0 * factor), cx);
            }
            TempoAction::Type => self.open_item_properties(item.clone(), window, cx),
        }
    }

    /// Declares the tempo `tempo` makes from the clip's own (the project's
    /// when unknown) and the project's.
    fn declare_tempo(
        &mut self,
        item: &Item,
        tempo: impl FnOnce(Bpm, Bpm) -> Bpm,
        cx: &mut Context<Self>,
    ) {
        self.edit_audio(item, CLIP_TEMPO, cx, |clip, audio, project| {
            let bpm = tempo(audio.source_bpm().unwrap_or(project), project);
            rescaled(clip, audio, project, |audio| audio.set_source_bpm(bpm));
        });
    }

    /// Reads the tempo of the clip's sample off the UI thread, then declares
    /// it, and follows the project tempo with `follow`. When the sample has
    /// no clear tempo the properties open to type one.
    fn detect_tempo(
        &mut self,
        item: &Item,
        follow: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(buffer) = Self::clip_buffer(item, cx) else {
            self.open_item_properties(item.clone(), window, cx);
            return;
        };
        let project = AppState::global(cx).project.read(cx).project();
        let id = item.id();
        let (tempo, signature) = (project.tempo, project.time_signature);
        let detection = cx
            .background_executor()
            .spawn(async move { beat_tempo(&buffer, tempo, signature) });
        cx.spawn_in(window, async move |editor, cx| {
            let found = detection.await;
            let _ = editor.update_in(cx, |editor, window, cx| {
                // The clip may have changed or gone while the detector ran.
                let Some(item) = editor
                    .model
                    .items
                    .iter()
                    .find(|other| other.id() == id)
                    .cloned()
                else {
                    return;
                };
                let Some(bpm) = found else {
                    editor.open_item_properties(item, window, cx);
                    return;
                };
                editor.edit_audio(&item, CLIP_TEMPO, cx, |clip, audio, project| {
                    rescaled(clip, audio, project, |audio| {
                        audio.set_source_bpm(bpm);
                        if follow {
                            audio.set_follow_tempo(true);
                        }
                    });
                });
            });
        })
        .detach();
    }

    fn change_audio(&mut self, item: &Item, change: AudioChange, cx: &mut Context<Self>) {
        let source = (change == AudioChange::FitTempo)
            .then(|| Self::clip_buffer(item, cx))
            .flatten();
        let project = AppState::global(cx).project.read(cx).project();
        let source_bpm =
            source.and_then(|buffer| source_tempo(&buffer, project.tempo, project.time_signature));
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
                if let Some(source) = source_bpm {
                    restretch(clip, audio, ClipStretch::from_source_tempo(source), tempo);
                }
            }
            AudioChange::Reset => rescaled(clip, audio, tempo, |audio| {
                audio.pitch_cents = 0;
                audio.set_stretch(ClipStretch::Off);
            }),
            AudioChange::Varispeed => rescaled(clip, audio, tempo, |audio| {
                audio.varispeed = !audio.varispeed;
            }),
            AudioChange::Resample => {
                audio.stretch_mode = match audio.stretch_mode {
                    StretchMode::KeepPitch => StretchMode::Resample,
                    StretchMode::Resample => StretchMode::KeepPitch,
                };
            }
            AudioChange::Reverse => audio.reverse = !audio.reverse,
        });
    }
}

#[cfg(test)]
mod tests {
    use gpui::TestAppContext;
    use studio_core::{PlaylistTrackId, SampleId};

    use super::super::tests::init;
    use super::*;
    use crate::shared::types::Kind;

    /// Adds a one second audio clip to the project's first track.
    fn add_clip(cx: &mut gpui::App) -> Clip {
        AppState::global(cx)
            .project
            .clone()
            .update(cx, |store, cx| {
                let track: PlaylistTrackId = store.project().playlist.tracks[0].id;
                let edits = store.audio_clip_edits(
                    SampleId(9_001),
                    std::path::Path::new("/nowhere/loop.wav"),
                    track,
                    Tick::ZERO,
                    48_000,
                    48_000,
                );
                for edit in edits {
                    store.apply(edit, cx).unwrap();
                }
                *store.project().playlist.clips.last().unwrap()
            })
    }

    #[gpui::test]
    fn a_clip_follows_the_project_tempo_and_back(cx: &mut TestAppContext) {
        let project = init(cx);
        let (editor, cx) = cx.add_window_view(|window, cx| Editor::new(Kind::Playlist, window, cx));
        let clip = cx.update(|_, cx| add_clip(cx));
        let mut run = |action: TempoAction| {
            cx.update(|window, cx| {
                let clip = *project.read(cx).project().clip(clip.id).unwrap();
                editor.update(cx, |editor, cx| {
                    editor.change_tempo(&Item::Clip { clip, row: 0 }, action, window, cx);
                });
                let clip = *project.read(cx).project().clip(clip.id).unwrap();
                let ClipSource::Audio { audio, .. } = clip.source else {
                    unreachable!("still an audio clip");
                };
                (clip.length, audio)
            })
        };
        let (length, audio) = run(TempoAction::Project);
        assert_eq!(length, clip.length, "declaring a tempo stretches nothing");
        assert!(audio.source_bpm().is_some());
        run(TempoAction::Scale(2.0));
        let (length, audio) = run(TempoAction::Follow(true));
        assert!(audio.follows_tempo());
        assert_eq!(length, Tick(clip.length.0 * 2));
        let (length, audio) = run(TempoAction::Follow(false));
        assert!(!audio.follows_tempo());
        assert_eq!(length, clip.length);
    }

    #[gpui::test]
    fn gain_drags_and_alt_slips_edit_the_clip(cx: &mut TestAppContext) {
        use gpui::{Modifiers, MouseButton, point, px};

        let project = init(cx);
        let (editor, cx) = cx.add_window_view(|window, cx| Editor::new(Kind::Playlist, window, cx));
        let clip = cx.update(|_, cx| {
            // Out of the way of the demo song's clips.
            project.update(cx, |store, cx| {
                let clips = store
                    .project()
                    .playlist
                    .clips
                    .iter()
                    .map(|clip| clip.id)
                    .collect();
                store
                    .apply(studio_core::Edit::RemoveClips { ids: clips }, cx)
                    .unwrap();
            });
            let clip = add_clip(cx);
            editor.update(cx, |editor, cx| {
                editor.viewport.scale = 1.0;
                cx.notify();
            });
            clip
        });
        cx.run_until_parked();
        let bounds = cx.update(|_, cx| {
            let editor = editor.read(cx);
            let item = &editor.model.items[0];
            editor
                .model
                .item_bounds(item, editor.layout.get(), editor.viewport)
        });
        let audio = |cx: &mut gpui::VisualTestContext| {
            cx.update(|_, cx| match project.read(cx).project().clip(clip.id) {
                Some(Clip {
                    source:
                        ClipSource::Audio {
                            audio,
                            offset_frames,
                            ..
                        },
                    ..
                }) => (*audio, *offset_frames),
                _ => unreachable!("still an audio clip"),
            })
        };
        let drag =
            |from: gpui::Point<gpui::Pixels>, by, modifiers, cx: &mut gpui::VisualTestContext| {
                cx.simulate_mouse_down(from, MouseButton::Left, modifiers);
                cx.simulate_mouse_move(from + by, MouseButton::Left, modifiers);
                cx.simulate_mouse_up(from + by, MouseButton::Left, modifiers);
            };
        let handle = point(
            bounds.center().x,
            bounds.top() + px(CAPTION_HEIGHT + GAIN_HANDLE_INSET + 1.0),
        );
        drag(handle, point(px(0.0), px(15.0)), Modifiers::default(), cx);
        assert_eq!(audio(cx).0.gain_millibels, -300);

        let body = point(bounds.center().x + px(20.0), bounds.bottom() - px(4.0));
        drag(body, point(px(-20.0), px(0.0)), Modifiers::alt(), cx);
        let (_, offset) = audio(cx);
        assert!(offset > 0, "the content slid left");
        let start = cx.update(|_, cx| project.read(cx).project().clip(clip.id).unwrap().start);
        assert_eq!(start, clip.start, "the clip stays");
    }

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

    #[test]
    fn a_beatless_loop_falls_back_to_whole_bars() {
        let buffer = SampleBuffer {
            sample_rate: 48_000,
            channels: 1,
            frames: 48_000 * 24 / 5,
            data: vec![0.0; 48_000 * 24 / 5].into(),
        };
        let source = source_tempo(&buffer, Bpm(120.0), TimeSignature::default()).unwrap();
        assert!((source.0 - 100.0).abs() < 1e-9, "{source:?}");
    }

    #[test]
    fn gain_steps_add_up_and_reset() {
        let mut audio = AudioClipParams::default();
        set_gain(&mut audio, Some(300));
        set_gain(&mut audio, Some(300));
        assert_eq!(audio.gain_millibels, 600);
        audio.gain_millibels = CLIP_GAIN_MILLIBELS_MAX;
        set_gain(&mut audio, Some(300));
        assert_eq!(audio.gain_millibels, CLIP_GAIN_MILLIBELS_MAX);
        set_gain(&mut audio, None);
        assert_eq!(audio.gain_millibels, 0);
    }
}
