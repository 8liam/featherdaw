//! Plugin delay compensation across inserts, buses and sends.

use crate::config::MAX_BLOCK_FRAMES;
use studio_core::{EngineCommand, ProcessorBox, RenderEffect, RenderSend, RenderSong};
use studio_plugin::builtin::{COMPRESSOR_ID, WEAVE_ID};
use studio_plugin::chain::{CableEnds, Chain, NodeId};
use studio_plugin::{
    EventKind, ParamId, ProcessBlock, ProcessSetup, Processor, ProcessorConfig, ProcessorId,
    Registry,
};

use super::fixture::{LEVEL, RATE, Rig, channel, note, song, track};
use super::processors::{PositionProbe, Positions, install};

/// Longest delay a `Latent` can be set to.
const LATENT_MAX: usize = 256;

/// An effect that plays its input `delay` frames late and reports it.
/// Parameter 0 sets the delay.
pub(super) struct Latent {
    history: Vec<[f32; 2]>,
    delay: usize,
    at: usize,
}

impl Latent {
    pub(super) fn boxed(delay: usize) -> ProcessorBox {
        Self::with_room(delay, LATENT_MAX)
    }

    /// A `Latent` that can be set up to `room - 1` frames late.
    fn with_room(delay: usize, room: usize) -> ProcessorBox {
        ProcessorBox(Box::new(Latent {
            history: vec![[0.0; 2]; room],
            delay,
            at: 0,
        }))
    }
}

impl Processor for Latent {
    fn prepare(&mut self, _setup: &ProcessSetup) {}

    fn reset(&mut self) {}

    fn process(&mut self, block: &mut ProcessBlock<'_>) {
        // Parameter changes apply to the whole block; the test sends them
        // while stopped.
        for event in block.events {
            if let EventKind::Param { id, value } = event.kind {
                self.set_param(id, value);
            }
        }
        for index in 0..block.frames {
            self.history[self.at] = [block.inputs[0][index], block.inputs[1][index]];
            let room = self.history.len();
            let output = self.history[(self.at + room - self.delay) % room];
            block.outputs[0][index] = output[0];
            block.outputs[1][index] = output[1];
            self.at = (self.at + 1) % room;
        }
    }

    fn set_param(&mut self, id: ParamId, value: f64) {
        if id == ParamId(0) {
            self.delay = (value as usize).min(self.history.len() - 1);
        }
    }

    fn latency(&self) -> u32 {
        self.delay as u32
    }
}

pub(super) fn effect(slot: u32) -> Option<RenderEffect> {
    Some(RenderEffect::on(slot, 1.0))
}

/// One sampler channel per insert, every note starting together:
/// - insert 1 goes straight to master;
/// - insert 2 has 100 frames of latency;
/// - insert 3 has 30 and feeds bus 4, which has 50 and its own channel;
/// - insert 5 goes to master and sends to bus 4.
fn latent_song() -> RenderSong {
    let mut latent = song((0..5).map(|channel| note(0, 300, channel)).collect());
    latent.channels = (1..=5).map(channel).collect();
    latent.mixer = vec![track(0), track(0), track(0), track(4), track(0), track(0)];
    latent.mixer[2].effects[0] = effect(10);
    latent.mixer[3].effects[0] = effect(11);
    latent.mixer[4].effects[0] = effect(12);
    latent.mixer[5].sends[0] = Some(RenderSend {
        to: 4,
        level: 1.0,
        sidechain: false,
    });
    latent
}

#[test]
fn every_path_lines_up_at_master_behind_the_longest_latency() {
    let mut rig = Rig::new(latent_song());
    install(&mut rig, 10, Latent::boxed(100));
    install(&mut rig, 11, Latent::boxed(30));
    install(&mut rig, 12, Latent::boxed(50));
    rig.send(EngineCommand::Play);
    let out = rig.left(2_000);
    // Six copies of the note (insert 5 reaches master twice) start on the
    // same frame: insert 2's 100, which beats bus 4's 30 + 50.
    let note = LEVEL * std::f32::consts::FRAC_1_SQRT_2;
    assert!(out[..100].iter().all(|sample| *sample == 0.0), "{out:?}");
    for (frame, sample) in out.iter().enumerate().take(2_000).skip(100) {
        assert!((sample - 6.0 * note).abs() < 1e-5, "{frame}: {sample}");
    }
}

#[test]
fn an_effect_follows_the_position_of_the_audio_it_gets() {
    // Insert 2 has a probe on each side of its latency. The bus on insert 4
    // waits for insert 3, and the master for the slowest path.
    let mut source = latent_song();
    source.mixer[2].effects = Default::default();
    source.mixer[2].effects[0] = effect(20);
    source.mixer[2].effects[1] = effect(10);
    source.mixer[2].effects[2] = effect(21);
    source.mixer[4].effects = Default::default();
    source.mixer[4].effects[0] = effect(22);
    source.mixer[0].effects[0] = effect(23);
    let logs: [Positions; 4] = Default::default();
    let mut rig = Rig::new(source);
    install(&mut rig, 10, Latent::boxed(100));
    install(&mut rig, 11, Latent::boxed(30));
    for (slot, log) in (20..).zip(&logs) {
        install(&mut rig, slot, PositionProbe::boxed(log));
    }
    rig.send(EngineCommand::Play);
    rig.left(4_000);
    // 120 BPM at 48 kHz.
    let frames_per_beat = 24_000.0;
    for (log, late) in logs.iter().zip([0.0, 100.0, 30.0, 100.0]) {
        let log = log.lock().unwrap();
        assert!(!log.is_empty());
        for &(frame, position) in log.iter() {
            let expected = (frame as f64 - late) / frames_per_beat;
            assert!(
                (position - expected).abs() < 1e-9,
                "{late} late, frame {frame}: {position} instead of {expected}"
            );
        }
    }
}

#[test]
fn removing_a_latent_effect_shortens_the_compensation() {
    let mut rig = Rig::new(latent_song());
    install(&mut rig, 10, Latent::boxed(100));
    rig.send(EngineCommand::RemoveProcessor { slot: 10 });
    install(&mut rig, 11, Latent::boxed(30));
    install(&mut rig, 12, Latent::boxed(50));
    rig.send(EngineCommand::Play);
    let out = rig.left(1_000);
    // Bus 4's chain is now the longest path.
    let note = LEVEL * std::f32::consts::FRAC_1_SQRT_2;
    assert!(out[..80].iter().all(|sample| *sample == 0.0));
    assert!((out[80] - 6.0 * note).abs() < 1e-5, "{}", out[80]);
}

#[test]
fn a_latency_change_from_a_parameter_moves_the_compensation() {
    let mut rig = Rig::new(latent_song());
    install(&mut rig, 10, Latent::boxed(100));
    install(&mut rig, 11, Latent::boxed(30));
    install(&mut rig, 12, Latent::boxed(50));
    // Like a lookahead knob: insert 2 drops to 20 frames, so bus 4's 80 lead.
    rig.send(EngineCommand::SetProcessorParam {
        slot: 10,
        param: ParamId(0),
        value: 20.0,
    });
    // Long enough for the change to crossfade in.
    rig.left(2_048);
    rig.send(EngineCommand::Play);
    let out = rig.left(1_000);
    let note = LEVEL * std::f32::consts::FRAC_1_SQRT_2;
    assert!(out[..80].iter().all(|sample| *sample == 0.0));
    assert!((out[80] - 6.0 * note).abs() < 1e-5, "{}", out[80]);
}

#[test]
fn the_metronome_waits_for_the_master_latency() {
    const DELAY: usize = 100;
    let clicks = |latency: Option<usize>| {
        let mut source = song(vec![note(0, 300, 0)]);
        source.mixer[0].effects[0] = effect(10);
        let mut rig = Rig::new(source);
        if let Some(latency) = latency {
            install(&mut rig, 10, Latent::boxed(latency));
        }
        rig.send(EngineCommand::SetMetronome(true));
        rig.send(EngineCommand::Play);
        rig.left(4_000)
    };
    let plain = clicks(None);
    let late = clicks(Some(DELAY));
    // The note and the click both arrive `DELAY` frames late, together.
    assert!(late[..DELAY].iter().all(|sample| *sample == 0.0));
    assert_eq!(late[DELAY..], plain[..plain.len() - DELAY]);
}

/// Longer than the delay lines every renderer starts with.
const LONG: usize = crate::config::DEFAULT_DELAY_FRAMES * 2 + 100;

/// Insert 1 plays straight to master, insert 2 through slot 10.
fn two_inserts() -> RenderSong {
    let mut source = song(vec![note(0, 300, 0), note(0, 300, 1)]);
    source.channels = vec![channel(1), channel(2)];
    source.mixer[2].effects[0] = effect(10);
    source
}

#[test]
fn a_long_latency_waits_for_bigger_lines_from_the_ui_thread() {
    use studio_core::EngineControl;
    let mut rig = Rig::new(two_inserts());
    install(&mut rig, 10, Latent::with_room(LONG, LONG + 1));
    rig.left(512);
    // The audio thread asked for longer lines; this allocates them.
    rig.handle.collect_garbage();
    rig.send(EngineCommand::Play);
    let out = rig.left(LONG + 1_000);
    let note = LEVEL * std::f32::consts::FRAC_1_SQRT_2;
    assert!(out[..LONG].iter().all(|sample| *sample == 0.0));
    assert!((out[LONG] - 2.0 * note).abs() < 1e-5, "{}", out[LONG]);
}

#[test]
fn an_export_sizes_long_delay_lines_before_it_starts() {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("long.wav");
    let options = crate::types::ExportOptions {
        bit_depth: crate::types::BitDepth::TwentyFour,
        ..Default::default()
    };
    let processor = Latent::with_room(LONG, LONG + 1);
    let setup = vec![EngineCommand::InstallProcessor {
        slot: 10,
        processor,
    }];
    crate::export::export_wav(&two_inserts(), setup, RATE, &options, &path).expect("export");
    let samples: Vec<i32> = hound::WavReader::open(&path)
        .expect("open")
        .samples()
        .collect::<Result<_, _>>()
        .expect("samples");
    // Both inserts are aligned and the latency is trimmed: the first frame
    // already holds both notes.
    let note = LEVEL * std::f32::consts::FRAC_1_SQRT_2 * crate::config::FULL_SCALE_24_BIT;
    let first = samples[0] as f32;
    assert!((first - 2.0 * note).abs() < 2.0, "{first}");
    assert_eq!(samples[0], samples[2 * 1_000]);
}

/// The fixture song with `Latent` slot 10 on the master.
fn latent_master() -> RenderSong {
    let mut source = song(vec![note(0, 300, 0), note(192, 24, 0)]);
    source.mixer[0].effects[0] = effect(10);
    source
}

fn export(setup: Vec<EngineCommand>) -> (u64, Vec<i32>) {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("latent.wav");
    let options = crate::types::ExportOptions {
        bit_depth: crate::types::BitDepth::TwentyFour,
        ..Default::default()
    };
    let report =
        crate::export::export_wav(&latent_master(), setup, RATE, &options, &path).expect("export");
    let samples = hound::WavReader::open(&path)
        .expect("open")
        .samples()
        .collect::<Result<_, _>>()
        .expect("samples");
    (report.frames, samples)
}

#[test]
fn an_export_drops_the_latency_so_the_file_starts_with_the_song() {
    let (plain_frames, plain) = export(Vec::new());
    let processor = Latent::boxed(LATENT_MAX - 1);
    let (late_frames, late) = export(vec![EngineCommand::InstallProcessor {
        slot: 10,
        processor,
    }]);
    assert_eq!(late_frames, plain_frames);
    assert!(plain[0] != 0, "the song starts on the first frame");
    assert!(late == plain, "the latent export is shifted");
}

#[test]
fn recording_starts_when_the_first_frame_is_heard() {
    const DELAY: usize = 120;
    let mut rig = Rig::new(latent_master());
    install(&mut rig, 10, Latent::boxed(DELAY));
    rig.send(EngineCommand::StartRecording {
        count_in_bars: 0,
        loop_song: false,
    });
    let start = std::time::Instant::now();
    let mut block = [0.0; 256];
    rig.renderer.render_at(&mut block, start);
    let started_at = rig.state().recording.and_then(|take| take.started_at);
    let expected = start + std::time::Duration::from_secs_f64(DELAY as f64 / f64::from(RATE));
    let error = started_at.map(|at| at.max(expected) - at.min(expected));
    assert!(
        error.is_some_and(|error| error.as_nanos() < 1_000),
        "{error:?}"
    );
}

/// Insert 1 plays a sine to master; insert 2 is silent behind slot 10.
fn sine_beside_latent() -> RenderSong {
    let frames = RATE as usize;
    let sine: Vec<f32> = (0..frames)
        .map(|frame| LEVEL * (frame as f32 * 220.0 * std::f32::consts::TAU / RATE as f32).sin())
        .collect();
    let mut source = two_inserts();
    source.patterns[0].notes = vec![note(0, 300, 0)];
    source.channels[0].sample = Some(std::sync::Arc::new(studio_core::SampleBuffer {
        sample_rate: RATE,
        channels: 1,
        frames,
        data: sine.into_boxed_slice(),
    }));
    source
}

/// The largest step between neighbouring frames after a latency change.
fn largest_step_across_a_change(from: usize, to: usize) -> f32 {
    let mut rig = Rig::new(sine_beside_latent());
    install(&mut rig, 10, Latent::boxed(from));
    rig.send(EngineCommand::Play);
    let mut out = rig.left(4_096);
    rig.send(EngineCommand::SetProcessorParam {
        slot: 10,
        param: ParamId(0),
        value: to as f64,
    });
    out.extend(rig.left(4_096));
    out.windows(2)
        .map(|pair| (pair[1] - pair[0]).abs())
        .fold(0.0, f32::max)
}

#[test]
fn a_shorter_compensation_crossfades_instead_of_jumping() {
    // A 220 Hz sine moves at most about 0.01 per frame here.
    let step = largest_step_across_a_change(100, 20);
    assert!(step < 0.02, "{step}");
}

#[test]
fn a_new_compensation_crossfades_in_once_the_line_has_history() {
    let step = largest_step_across_a_change(0, 100);
    assert!(step < 0.02, "{step}");
}

/// An instrument that sounds `delay` frames after a note starts and reports
/// that as its latency, like a synth with lookahead.
struct LateSynth {
    delay: usize,
    /// Frames until the sound starts, once a note arrived.
    countdown: Option<usize>,
}

impl Processor for LateSynth {
    fn prepare(&mut self, _setup: &ProcessSetup) {}

    fn reset(&mut self) {}

    fn process(&mut self, block: &mut ProcessBlock<'_>) {
        for index in 0..block.frames {
            for event in block.events {
                if event.offset as usize == index && matches!(event.kind, EventKind::NoteOn(_)) {
                    self.countdown.get_or_insert(self.delay);
                }
            }
            let sounding = self.countdown == Some(0);
            if let Some(left) = &mut self.countdown {
                *left = left.saturating_sub(1);
            }
            let value = if sounding { LEVEL } else { 0.0 };
            block.outputs[0][index] = value;
            block.outputs[1][index] = value;
        }
    }

    fn set_param(&mut self, _id: ParamId, _value: f64) {}

    fn latency(&self) -> u32 {
        self.delay as u32
    }
}

#[test]
fn a_latent_instrument_lines_up_with_sampler_channels() {
    const DELAY: usize = 150;
    let mut source = two_inserts();
    source.channels[1].sample = None;
    source.channels[1].instrument = Some(20);
    // A second sampler shares the instrument's bus, so the bus input and the
    // instrument need different delays.
    source.channels.push(channel(2));
    source.patterns[0].notes.push(note(0, 300, 2));
    let mut rig = Rig::new(source);
    install(
        &mut rig,
        20,
        ProcessorBox(Box::new(LateSynth {
            delay: DELAY,
            countdown: None,
        })),
    );
    rig.send(EngineCommand::Play);
    let out = rig.left(1_000);
    assert_eq!(super::fixture::first_sound(&out), Some(DELAY));
    // Everything started together: the level is steady from there on.
    assert!(
        out[DELAY..]
            .iter()
            .all(|sample| (sample - out[DELAY]).abs() < 1e-5)
    );
}

#[test]
fn the_dry_half_of_a_latent_effect_waits_for_the_wet_half() {
    const DELAY: usize = 90;
    let mut source = two_inserts();
    source.mixer[2].effects[0] = Some(RenderEffect::on(10, 0.5));
    let mut rig = Rig::new(source);
    install(&mut rig, 10, Latent::boxed(DELAY));
    rig.send(EngineCommand::Play);
    let out = rig.left(1_000);
    // Dry and wet halves of insert 2 and the plain insert 1 all start on
    // the same frame, at full level.
    let note = LEVEL * std::f32::consts::FRAC_1_SQRT_2;
    assert!(out[..DELAY].iter().all(|sample| *sample == 0.0), "{out:?}");
    for (frame, sample) in out.iter().enumerate().skip(DELAY) {
        assert!((sample - 2.0 * note).abs() < 1e-5, "{frame}: {sample}");
    }
}

#[test]
fn a_chain_rewired_live_moves_the_compensation() {
    let compressor = |lookahead_ms: f64| {
        let mut config = ProcessorConfig::new(ProcessorId::new(COMPRESSOR_ID));
        // Threshold 0 dB, ratio 1: it only delays.
        for (id, value) in [(0, 0.0), (1, 1.0), (6, lookahead_ms)] {
            config.state.set_param(ParamId(id), Some(value));
        }
        config
    };
    let mut chain = Chain::through();
    let mut config = ProcessorConfig::new(ProcessorId::new(WEAVE_ID));
    let registry = Registry::with_builtins();
    let setup = ProcessSetup {
        sample_rate: RATE,
        max_block_frames: MAX_BLOCK_FRAMES,
    };
    let mut made = registry.instantiate(&config, &setup).unwrap();
    let mut rig = Rig::new(latent_song());
    install(&mut rig, 10, ProcessorBox(made.processor));
    rig.left(256);
    // The dry path is joined by one that is 2 ms late.
    let late = chain.add_plugin(compressor(2.0), [0.0; 2]).unwrap();
    for (from, to) in [(NodeId::INPUT, late), (late, NodeId::OUTPUT)] {
        chain.connect(CableEnds::audio(from, to), 0.0).unwrap();
    }
    config.state.chain = Some(Box::new(chain));
    let controller = made.controller.chain_mut().unwrap();
    assert!(controller.update(&registry, &config.state));
    rig.left(2_048);
    rig.send(EngineCommand::Play);
    let out = rig.left(1_000);
    let wait = RATE as usize / 500;
    let note = LEVEL * std::f32::consts::FRAC_1_SQRT_2;
    assert!(out[..wait].iter().all(|sample| *sample == 0.0));
    // Insert 2 plays twice as loud, the four other paths as they were.
    assert!((out[wait] - 7.0 * note).abs() < 1e-4, "{}", out[wait]);
}
