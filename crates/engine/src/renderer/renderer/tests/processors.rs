use std::sync::{Arc, Mutex};
use std::time::Instant;

use studio_core::{
    Bpm, ChannelId, CurveKey, CurvePoint, EngineCommand, EngineControl, ExpressionKind, NoteCurves,
    NoteId, PatternId, ProcessorBox, RenderCurve, RenderEffect, RenderNote, RenderSong,
    SampleBuffer, Tick,
};
use studio_plugin::{EventKind, ParamId, ProcessBlock, ProcessSetup, Processor};

use crate::config::MAX_BLOCK_FRAMES;

use super::fixture::{BAR, LEVEL, RATE, Rig, TICK, first_sound, note, song};

/// Events a probe saw, with the song frame they landed on.
pub(super) type Log = Arc<Mutex<Vec<(u64, EventKind)>>>;

/// Outputs `gain` while a note is held (instrument), or `input * gain + add`
/// (effect). Parameter 0 sets the gain.
pub(super) struct Probe {
    log: Log,
    effect: bool,
    gain: f32,
    add: f32,
    held: u32,
    frame: u64,
    /// Reported by `accepts_notes`.
    notes: bool,
}

impl Probe {
    pub(super) fn boxed(log: &Log, effect: bool, gain: f32, add: f32) -> ProcessorBox {
        ProcessorBox(Box::new(Probe {
            log: Arc::clone(log),
            effect,
            gain,
            add,
            held: 0,
            frame: 0,
            notes: false,
        }))
    }

    /// A pass-through effect that reads forwarded notes.
    pub(super) fn listener(log: &Log) -> ProcessorBox {
        ProcessorBox(Box::new(Probe {
            log: Arc::clone(log),
            effect: true,
            gain: 1.0,
            add: 0.0,
            held: 0,
            frame: 0,
            notes: true,
        }))
    }
}

impl Processor for Probe {
    fn prepare(&mut self, _setup: &ProcessSetup) {}

    fn reset(&mut self) {}

    fn process(&mut self, block: &mut ProcessBlock<'_>) {
        let mut events = block.events.iter().peekable();
        for index in 0..block.frames {
            while let Some(event) = events.next_if(|event| event.offset as usize <= index) {
                self.log
                    .lock()
                    .unwrap()
                    .push((self.frame + u64::from(event.offset), event.kind));
                match event.kind {
                    EventKind::NoteOn(_) => self.held += 1,
                    EventKind::NoteOff(_) => self.held = self.held.saturating_sub(1),
                    EventKind::AllNotesOff => self.held = 0,
                    EventKind::Param { id, value } => self.set_param(id, value),
                    EventKind::PitchBend { .. } | EventKind::NoteExpression(_) => {}
                }
            }
            for side in 0..2 {
                block.outputs[side][index] = if self.effect {
                    block.inputs[side][index] * self.gain + self.add
                } else if self.held > 0 {
                    self.gain
                } else {
                    0.0
                };
            }
        }
        self.frame += block.frames as u64;
    }

    fn set_param(&mut self, id: ParamId, value: f64) {
        if id == ParamId(0) {
            self.gain = value as f32;
        }
    }

    fn accepts_notes(&self) -> bool {
        self.notes
    }
}

pub(super) fn install(rig: &mut Rig, slot: u32, processor: ProcessorBox) {
    rig.send(EngineCommand::InstallProcessor { slot, processor });
}

/// The fixture song with channel 0 played by the instrument in slot 0.
pub(super) fn instrument_song(notes: Vec<studio_core::RenderNote>) -> RenderSong {
    let mut song = song(notes);
    song.channels[0].sample = None;
    song.channels[0].instrument = Some(0);
    song
}

pub(super) fn kinds(log: &Log) -> Vec<(u64, &'static str)> {
    log.lock()
        .unwrap()
        .iter()
        .map(|(frame, kind)| {
            let name = match kind {
                EventKind::NoteOn(_) => "on",
                EventKind::NoteOff(_) => "off",
                EventKind::AllNotesOff => "all off",
                EventKind::Param { .. } => "param",
                EventKind::PitchBend { .. } => "bend",
                EventKind::NoteExpression(_) => "expression",
            };
            (*frame, name)
        })
        .collect()
}

#[test]
fn scheduled_notes_reach_the_instrument_on_their_frame() {
    let log = Log::default();
    let mut rig = Rig::new(instrument_song(vec![note(4, 8, 0), note(20, 1, 0)]));
    install(&mut rig, 0, Probe::boxed(&log, false, 1.0, 0.0));
    rig.send(EngineCommand::Play);
    let out = rig.left(RATE as usize / 4);
    assert_eq!(
        kinds(&log),
        [
            (4 * TICK as u64, "on"),
            (12 * TICK as u64, "off"),
            (20 * TICK as u64, "on"),
            (21 * TICK as u64, "off"),
        ]
    );
    assert_eq!(first_sound(&out), Some(4 * TICK));
    assert!(out[12 * TICK..20 * TICK].iter().all(|s| *s == 0.0));
}

#[test]
fn live_notes_and_params_reach_an_idle_instrument() {
    let log = Log::default();
    let mut rig = Rig::new(instrument_song(Vec::new()));
    install(&mut rig, 0, Probe::boxed(&log, false, 1.0, 0.0));
    rig.send(EngineCommand::NoteOn {
        channel: 0,
        key: 60,
        velocity: 1.0,
    });
    let loud = rig.left(512)[511];
    rig.send(EngineCommand::SetProcessorParam {
        slot: 0,
        param: ParamId(0),
        value: 0.5,
    });
    let soft = rig.left(512)[511];
    assert!((soft / loud - 0.5).abs() < 1e-6, "{loud} {soft}");
    rig.send(EngineCommand::NoteOff {
        channel: 0,
        key: 60,
    });
    assert_eq!(rig.left(512)[511], 0.0);
    assert_eq!(kinds(&log), [(0, "on"), (512, "param"), (1024, "off")]);
}

/// Each expression event the probe saw: frame, key, kind and value.
fn expressions(log: &Log) -> Vec<(u64, u8, ExpressionKind, f32)> {
    log.lock()
        .unwrap()
        .iter()
        .filter_map(|(frame, kind)| match kind {
            EventKind::NoteExpression(event) => Some((*frame, event.key, event.kind, event.value)),
            _ => None,
        })
        .collect()
}

#[test]
fn live_expression_reaches_only_the_held_key() {
    let log = Log::default();
    let mut rig = Rig::new(instrument_song(Vec::new()));
    install(&mut rig, 0, Probe::boxed(&log, false, 1.0, 0.0));
    let bend = |key| EngineCommand::NoteExpression {
        channel: 0,
        key,
        kind: ExpressionKind::Bend,
        value: 1.5,
    };
    // Nothing holds the key yet.
    rig.send(bend(60));
    for key in [60, 64] {
        rig.send(EngineCommand::NoteOn {
            channel: 0,
            key,
            velocity: 1.0,
        });
    }
    rig.send(bend(64));
    rig.left(512);
    assert_eq!(expressions(&log), [(0, 64, ExpressionKind::Bend, 1.5)]);
}

#[test]
fn scheduled_curves_bend_each_note_on_its_own() {
    let curve = |id: u64, to: f32| RenderCurve {
        key: CurveKey {
            pattern: PatternId(1),
            channel: ChannelId(1),
            note: NoteId(id),
        },
        curves: Arc::new(NoteCurves {
            bend: [(0, 0.0), (16, to)]
                .map(|(at, value)| CurvePoint {
                    at: Tick(at),
                    value,
                })
                .to_vec(),
            ..NoteCurves::default()
        }),
    };
    let voice = |key, curve| RenderNote {
        key,
        curve,
        ..note(0, 32, 0)
    };
    let mut song = instrument_song(vec![
        voice(60, Some(0)),
        voice(64, Some(1)),
        voice(67, None),
    ]);
    song.curves = vec![curve(1, 2.0), curve(2, -4.0)];
    let log = Log::default();
    let mut rig = Rig::new(song);
    install(&mut rig, 0, Probe::boxed(&log, false, 1.0, 0.0));
    rig.send(EngineCommand::Play);
    rig.left(40 * TICK);
    let seen = expressions(&log);
    for (key, to) in [(60, 2.0_f32), (64, -4.0)] {
        let bends: Vec<_> = seen.iter().filter(|(_, k, ..)| *k == key).collect();
        assert!(bends.len() > 10, "{key} has {} steps", bends.len());
        for (frame, _, kind, value) in &bends {
            assert_eq!(*kind, ExpressionKind::Bend);
            let expected = to * (*frame as f32 / (16 * TICK) as f32).min(1.0);
            assert!((value - expected).abs() < 1e-3, "{value} vs {expected}");
        }
        let (_, _, _, last) = bends[bends.len() - 1];
        assert!((last - to).abs() < 0.01, "{key} ends at {last}");
    }
    assert!(seen.iter().all(|(_, key, ..)| *key != 67));
}

#[test]
fn stop_and_panic_end_instrument_notes() {
    let log = Log::default();
    let mut rig = Rig::new(instrument_song(vec![note(0, 300, 0)]));
    install(&mut rig, 0, Probe::boxed(&log, false, 1.0, 0.0));
    rig.send(EngineCommand::Play);
    rig.left(512);
    rig.send(EngineCommand::Stop);
    rig.left(512);
    rig.send(EngineCommand::Panic);
    rig.left(512);
    // Panic also recentres the pitch bend before silencing notes.
    assert_eq!(
        kinds(&log),
        [(0, "on"), (512, "off"), (1024, "bend"), (1024, "all off")]
    );
}

#[test]
fn stop_and_pause_end_live_notes() {
    for halt in [EngineCommand::Stop, EngineCommand::Pause] {
        let log = Log::default();
        let mut rig = Rig::new(instrument_song(Vec::new()));
        install(&mut rig, 0, Probe::boxed(&log, false, 1.0, 0.0));
        rig.send(EngineCommand::Play);
        rig.send(EngineCommand::NoteOn {
            channel: 0,
            key: 60,
            velocity: 1.0,
        });
        rig.left(512);
        rig.send(halt);
        assert_eq!(rig.left(512)[511], 0.0);
        // The key's own note off, arriving late, sends nothing more.
        rig.send(EngineCommand::NoteOff {
            channel: 0,
            key: 60,
        });
        rig.left(512);
        assert_eq!(kinds(&log), [(0, "on"), (512, "off")]);
    }
}

#[test]
fn stop_ends_live_sampler_notes() {
    let mut rig = Rig::new(song(Vec::new()));
    rig.send(EngineCommand::NoteOn {
        channel: 0,
        key: 60,
        velocity: 1.0,
    });
    assert!(rig.left(512)[511] > 0.0);
    rig.send(EngineCommand::Stop);
    let out = rig.left(RATE as usize / 2);
    assert_eq!(out[out.len() - 1], 0.0);
}

#[test]
fn a_swap_that_reroutes_a_live_note_ends_it() {
    let log = Log::default();
    let other = Log::default();
    let mut rig = Rig::new(instrument_song(Vec::new()));
    install(&mut rig, 0, Probe::boxed(&log, false, 1.0, 0.0));
    install(&mut rig, 1, Probe::boxed(&other, false, 1.0, 0.0));
    rig.send(EngineCommand::NoteOn {
        channel: 0,
        key: 60,
        velocity: 1.0,
    });
    rig.left(512);
    // An edit that keeps channel 0 on slot 0 leaves the note alone.
    rig.send(EngineCommand::SwapSong(Box::new(instrument_song(
        Vec::new(),
    ))));
    rig.left(512);
    assert_eq!(kinds(&log), [(0, "on")]);
    // The channels swap places: a note off for channel 0 now reaches slot 1,
    // and slot 0 plays on as channel 1.
    let mut moved = instrument_song(Vec::new());
    let mut second = moved.channels[0].clone();
    moved.channels[0].instrument = Some(1);
    second.instrument = Some(0);
    moved.channels.push(second);
    rig.send(EngineCommand::SwapSong(Box::new(moved)));
    rig.left(512);
    assert_eq!(kinds(&log), [(0, "on"), (1024, "off")]);
    assert!(kinds(&other).is_empty());
}

/// A Step Bass with its sequencer on, built the way the app builds it.
fn step_bass() -> ProcessorBox {
    let factory = studio_plugin::builtin::factories()
        .into_iter()
        .find(|factory| factory.info().id.0 == studio_plugin::builtin::STEPBASS_ID)
        .unwrap();
    let setup = ProcessSetup {
        sample_rate: RATE,
        max_block_frames: crate::config::MAX_BLOCK_FRAMES,
    };
    let mut instance = factory
        .create_prepared(&Default::default(), &setup)
        .unwrap();
    let sequencer = instance
        .controller
        .params()
        .iter()
        .find(|param| param.name == "Sequencer")
        .unwrap()
        .id;
    instance.processor.set_param(sequencer, 1.0);
    ProcessorBox(instance.processor)
}

#[test]
fn a_held_step_bass_key_falls_silent_after_stop() {
    let mut rig = Rig::new(instrument_song(Vec::new()));
    install(&mut rig, 0, step_bass());
    rig.send(EngineCommand::Play);
    rig.send(EngineCommand::NoteOn {
        channel: 0,
        key: 36,
        velocity: 1.0,
    });
    let playing = rig.left(RATE as usize);
    assert!(playing.iter().any(|sample| sample.abs() > 0.01));
    // The key's note off never arrives.
    rig.send(EngineCommand::Stop);
    let stopped = rig.left(RATE as usize * 10);
    let tail = RATE as usize / 5;
    assert!(stopped[tail..].iter().all(|sample| *sample == 0.0));
}

#[test]
fn effects_run_in_chain_order_before_the_fader() {
    let log = Log::default();
    let mut plain = song(vec![note(0, 300, 0)]);
    let dry = Rig::playing(plain.clone()).left(2_000)[1_999];
    assert!((dry - LEVEL * std::f32::consts::FRAC_1_SQRT_2).abs() < 1e-4);

    plain.mixer[1].volume = 0.5;
    plain.mixer[1].effects[0] = Some(RenderEffect::on(3, 1.0));
    plain.mixer[1].effects[1] = Some(RenderEffect::on(4, 1.0));
    // An empty slot passes audio through.
    plain.mixer[1].effects[2] = Some(RenderEffect::on(5, 1.0));
    let mut rig = Rig::new(plain);
    install(&mut rig, 3, Probe::boxed(&log, true, 2.0, 0.0));
    install(&mut rig, 4, Probe::boxed(&log, true, 1.0, 0.1));
    rig.send(EngineCommand::Play);
    let wet = rig.left(2_000)[1_999];
    // Doubled, then 0.1 added, then the fader halves it.
    let expected = (dry * 2.0 + 0.1) * 0.5;
    assert!((wet - expected).abs() < 1e-4, "{wet} vs {expected}");
}

#[test]
fn effect_mix_blends_with_the_dry_signal() {
    let log = Log::default();
    let mut half = song(vec![note(0, 300, 0)]);
    let dry = Rig::playing(half.clone()).left(2_000)[1_999];
    half.mixer[1].effects[0] = Some(RenderEffect::on(0, 0.5));
    let mut rig = Rig::new(half);
    install(&mut rig, 0, Probe::boxed(&log, true, 0.0, 0.0));
    rig.send(EngineCommand::Play);
    let wet = rig.left(2_000)[1_999];
    assert!((wet - dry * 0.5).abs() < 1e-5, "{wet} vs {dry}");
}

#[test]
fn replaced_and_removed_processors_come_back_as_garbage() {
    let log = Log::default();
    let mut rig = Rig::new(instrument_song(Vec::new()));
    install(&mut rig, 0, Probe::boxed(&log, false, 1.0, 0.0));
    install(&mut rig, 0, Probe::boxed(&log, false, 1.0, 0.0));
    rig.send(EngineCommand::RemoveProcessor { slot: 0 });
    rig.left(64);
    // The first song, plus two processors.
    assert_eq!(rig.handle.collect_garbage(), 3);
}

#[test]
fn scheduled_note_off_preserves_a_live_synth_note_of_the_same_pitch() {
    use studio_plugin::{ProcessSetup, ProcessorConfig, ProcessorId, Registry, builtin};

    let setup = ProcessSetup {
        sample_rate: RATE,
        max_block_frames: 512,
    };
    let config = ProcessorConfig::new(ProcessorId::new(builtin::SYNTH_ID));
    let synth = Registry::with_builtins()
        .instantiate(&config, &setup)
        .unwrap();
    let mut rig = Rig::new(instrument_song(vec![note(4, 8, 0)]));
    install(&mut rig, 0, ProcessorBox(synth.processor));
    rig.send(EngineCommand::NoteOn {
        channel: 0,
        key: 60,
        velocity: 1.0,
    });
    rig.send(EngineCommand::SetPlayMode(studio_core::PlayMode::Song));
    rig.send(EngineCommand::Play);
    rig.left(12 * TICK + RATE as usize);
    assert!(first_sound(&rig.left(512)).is_some());

    rig.send(EngineCommand::NoteOff {
        channel: 0,
        key: 60,
    });
    rig.left(RATE as usize);
    assert!(first_sound(&rig.left(512)).is_none());
}

#[test]
fn a_saturated_instrument_still_receives_its_note_off() {
    use studio_plugin::config::MAX_EVENTS_PER_BLOCK;

    let log = Log::default();
    let mut rig = Rig::new(instrument_song(vec![note(0, 1, 0)]));
    install(&mut rig, 0, Probe::boxed(&log, false, 1.0, 0.0));
    rig.send(EngineCommand::Play);
    assert!(first_sound(&rig.left(128)).is_some());
    for _ in 0..MAX_EVENTS_PER_BLOCK {
        rig.send(EngineCommand::SetProcessorParam {
            slot: 0,
            param: ParamId(0),
            value: 1.0,
        });
    }
    assert_eq!(rig.left(512)[511], 0.0);
    assert!(kinds(&log).contains(&(TICK as u64, "off")));
}

#[test]
fn non_finite_effect_output_preserves_the_dry_signal() {
    let log = Log::default();
    let plain = song(vec![note(0, 300, 0)]);
    let dry = Rig::playing(plain.clone()).left(512);
    for broken in [f32::NAN, f32::INFINITY] {
        for mix in [0.0, 0.5, 1.0] {
            let mut effected = plain.clone();
            effected.mixer[1].effects[0] = Some(RenderEffect::on(0, mix));
            let mut rig = Rig::new(effected);
            install(&mut rig, 0, Probe::boxed(&log, true, 1.0, broken));
            rig.send(EngineCommand::Play);
            let out = rig.left(512);
            assert!(
                out.iter()
                    .zip(&dry)
                    .all(|(out, dry)| *out == dry * (1.0 - mix))
            );
        }
    }
}

#[test]
fn pitch_bend_reaches_the_instrument_and_bends_sampler_voices() {
    let log = Log::default();
    let mut rig = Rig::new(instrument_song(Vec::new()));
    install(&mut rig, 0, Probe::boxed(&log, false, 1.0, 0.0));
    rig.send(EngineCommand::PitchBend {
        channel: 0,
        value: 0.5,
    });
    rig.left(64);
    let sent: Vec<_> = log.lock().unwrap().clone();
    assert_eq!(
        sent,
        [(
            0,
            EventKind::PitchBend {
                channel: 0,
                value: 0.5
            }
        )]
    );

    // A 480 Hz sine on a sampler channel, bent a full two semitones up.
    let wave: Vec<f32> = (0..RATE as usize)
        .map(|frame| (frame as f32 * std::f32::consts::TAU * 480.0 / RATE as f32).sin())
        .collect();
    let mut sampled = super::fixture::song(Vec::new());
    sampled.channels[0].sample = Some(std::sync::Arc::new(studio_core::SampleBuffer {
        sample_rate: RATE,
        channels: 1,
        frames: wave.len(),
        data: wave.into_boxed_slice(),
    }));
    let crossings = |bend: f32| {
        let mut rig = Rig::new(sampled.clone());
        rig.send(EngineCommand::PitchBend {
            channel: 0,
            value: bend,
        });
        rig.send(EngineCommand::NoteOn {
            channel: 0,
            key: 60,
            velocity: 1.0,
        });
        let out = rig.left(RATE as usize / 2);
        out.windows(2)
            .filter(|pair| pair[0] < 0.0 && pair[1] >= 0.0)
            .count() as f64
    };
    let ratio = crossings(1.0) / crossings(0.0);
    assert!((ratio - 2.0_f64.powf(2.0 / 12.0)).abs() < 0.01, "{ratio}");
}

/// A Porta note tells the instrument where to glide from (the channel's
/// previous key) and for how long (the channel's slide time); a Slide note
/// says to bend instead of starting a voice.
#[test]
fn porta_and_slide_notes_reach_the_instrument_with_their_glide() {
    use studio_core::Glide;
    use studio_plugin::NoteGlide;

    let log = Log::default();
    let first = note(4, 4, 0);
    let porta = studio_core::RenderNote {
        key: 67,
        glide: Glide::Portamento,
        ..note(12, 4, 0)
    };
    let slide = studio_core::RenderNote {
        key: 72,
        glide: Glide::Slide,
        ..note(14, 1, 0)
    };
    let mut rig = Rig::new(instrument_song(vec![first, porta, slide]));
    install(&mut rig, 0, Probe::boxed(&log, false, 1.0, 0.0));
    rig.send(EngineCommand::Play);
    rig.left(RATE as usize / 4);
    let frames = (studio_core::DEFAULT_SLIDE_MS * RATE as f32 / 1000.0).round() as u32;
    let glides: Vec<(u8, NoteGlide)> = log
        .lock()
        .unwrap()
        .iter()
        .filter_map(|(_, kind)| match kind {
            EventKind::NoteOn(note) => Some((note.key, note.glide)),
            _ => None,
        })
        .collect();
    assert_eq!(
        glides,
        [
            (60, NoteGlide::Off),
            (67, NoteGlide::Portamento { from: 60, frames }),
            (72, NoteGlide::Slide { frames }),
        ]
    );
}

/// A note's fine pitch reaches the instrument on its note on only.
#[test]
fn fine_pitch_reaches_the_instrument_on_the_note_on() {
    let log = Log::default();
    let detuned = studio_core::RenderNote {
        fine_pitch: 50.0,
        ..note(4, 4, 0)
    };
    let plain = note(12, 4, 0);
    let mut rig = Rig::new(instrument_song(vec![detuned, plain]));
    install(&mut rig, 0, Probe::boxed(&log, false, 1.0, 0.0));
    rig.send(EngineCommand::Play);
    rig.left(RATE as usize / 4);
    let pitches: Vec<(&str, f32)> = log
        .lock()
        .unwrap()
        .iter()
        .filter_map(|(_, kind)| match kind {
            EventKind::NoteOn(note) => Some(("on", note.fine_pitch)),
            EventKind::NoteOff(note) => Some(("off", note.fine_pitch)),
            _ => None,
        })
        .collect();
    assert_eq!(
        pitches,
        [("on", 50.0), ("off", 0.0), ("on", 0.0), ("off", 0.0)]
    );
}

/// Always too late. Keeps the deadlines it got.
struct Late(Arc<Mutex<Vec<Instant>>>);

impl Processor for Late {
    fn prepare(&mut self, _: &ProcessSetup) {}
    fn reset(&mut self) {}
    fn process(&mut self, _: &mut ProcessBlock<'_>) {}
    fn set_param(&mut self, _: ParamId, _: f64) {}

    fn set_deadline(&mut self, deadline: Instant) {
        self.0.lock().unwrap().push(deadline);
    }

    fn missed_deadline(&self) -> bool {
        true
    }
}

#[test]
fn late_processors_share_a_deadline_and_count_one_xrun_per_callback() {
    let deadlines = Arc::default();
    let mut song = instrument_song(Vec::new());
    let mut second = song.channels[0].clone();
    second.instrument = Some(1);
    song.channels.push(second);
    let mut rig = Rig::new(song);
    for slot in [0, 1] {
        let late = Late(Arc::clone(&deadlines));
        install(&mut rig, slot, ProcessorBox(Box::new(late)));
    }
    let before = rig.state().xruns;
    let started = Instant::now();
    rig.left(MAX_BLOCK_FRAMES);
    rig.left(MAX_BLOCK_FRAMES);
    let deadlines = deadlines.lock().unwrap().clone();
    assert_eq!(deadlines.len(), 4);
    assert_eq!(deadlines[0], deadlines[1]);
    assert_eq!(deadlines[2], deadlines[3]);
    assert!(deadlines[0] > started && deadlines[2] > deadlines[0]);
    assert_eq!(rig.state().xruns - before, 2);
}

/// First frames of blocks and their song positions in beats.
pub(super) type Positions = Arc<Mutex<Vec<(u64, f64)>>>;

/// An effect that logs the song position each block starts at.
pub(super) struct PositionProbe {
    blocks: Positions,
    frame: u64,
}

impl PositionProbe {
    pub(super) fn boxed(blocks: &Positions) -> ProcessorBox {
        ProcessorBox(Box::new(PositionProbe {
            blocks: Arc::clone(blocks),
            frame: 0,
        }))
    }
}

impl Processor for PositionProbe {
    fn prepare(&mut self, _: &ProcessSetup) {}
    fn reset(&mut self) {}
    fn process(&mut self, block: &mut ProcessBlock<'_>) {
        self.blocks
            .lock()
            .unwrap()
            .push((self.frame, block.transport.position_beats));
        self.frame += block.frames as u64;
    }
    fn set_param(&mut self, _: ParamId, _: f64) {}
}

#[test]
fn processors_get_the_position_between_ticks() {
    // 97 BPM: no block starts on a whole tick except by chance.
    let tempo = 97.0;
    let mut looped = song(Vec::new());
    looped.tempo = Bpm(tempo);
    looped.mixer[1].effects[0] = Some(RenderEffect::on(0, 1.0));
    let blocks = Positions::default();
    let mut rig = Rig::new(looped);
    install(&mut rig, 0, PositionProbe::boxed(&blocks));
    rig.send(EngineCommand::Play);
    // Past the loop point, so the wrap is covered.
    rig.left(RATE as usize * 4);
    let blocks = blocks.lock().unwrap();
    assert!(blocks.len() > 10);
    for &(frame, position) in blocks.iter() {
        let beats = frame as f64 * tempo / 60.0 / f64::from(RATE);
        let expected = beats % 4.0;
        assert!(
            (position - expected).abs() < 1e-6,
            "frame {frame}: {position} instead of {expected}"
        );
    }
}

#[test]
fn a_synced_half_time_curve_plays_without_jumps() {
    const HZ: f32 = 1_000.0;
    let factory = studio_plugin::builtin::factories()
        .into_iter()
        .find(|factory| factory.info().id.0 == studio_plugin::builtin::SLACKLINE_ID)
        .unwrap();
    let setup = ProcessSetup {
        sample_rate: RATE,
        max_block_frames: MAX_BLOCK_FRAMES,
    };
    let mut instance = factory
        .create_prepared(&Default::default(), &setup)
        .unwrap();
    let slot = instance
        .controller
        .params()
        .iter()
        .find(|param| param.name == "Time slot")
        .unwrap()
        .id;
    // The second factory slot is Half-time.
    instance.processor.set_param(slot, 1.0);

    let mut tone = song(vec![note(0, BAR, 0)]);
    tone.tempo = Bpm(133.0);
    let frames = RATE as usize * 4;
    tone.channels[0].sample = Some(Arc::new(SampleBuffer {
        sample_rate: RATE,
        channels: 1,
        frames,
        data: (0..frames)
            .map(|n| (std::f32::consts::TAU * HZ * n as f32 / RATE as f32).sin() * LEVEL)
            .collect(),
    }));
    tone.mixer[1].effects[0] = Some(RenderEffect::on(0, 1.0));
    let mut rig = Rig::new(tone);
    install(&mut rig, 0, ProcessorBox(instance.processor));
    rig.send(EngineCommand::Play);
    let out = rig.left(RATE as usize * 3 / 2);
    // Half speed halves the pitch, and with it the steepest step of a sine.
    let body = &out[RATE as usize / 4..];
    let level = body
        .iter()
        .fold(0.0f32, |peak, sample| peak.max(sample.abs()));
    let steepest = level * std::f32::consts::TAU * HZ / 2.0 / RATE as f32;
    let step = body
        .windows(2)
        .fold(0.0f32, |step, pair| step.max((pair[1] - pair[0]).abs()));
    assert!(level > 0.1);
    assert!(
        step < steepest * 1.05,
        "step {step}, a clean tone's is {steepest}"
    );
}
