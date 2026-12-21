#![allow(clippy::panic, reason = "test")]

//! The engine on a fake device: what happens to the stream when the device,
//! its format or the renderer misbehaves.

use std::time::Duration;

use studio_core::{
    EngineCommand, EngineControl, MAX_EFFECT_SLOTS, MAX_MIXER_SENDS, ProcessorBox, RenderEffect,
    RenderMixerTrack, RenderSong, RenderStereo,
};
use studio_plugin::{ParamId, ProcessBlock, ProcessSetup, Processor};

use super::fake::{FakeBackend, OpenRecord};
use super::{AudioEngine, StreamEvent, StreamFault};
use crate::EngineError;
use crate::config::MAX_BLOCK_FRAMES;
use crate::types::EngineConfig;

const RATE: u32 = 48_000;
const BLOCK: usize = 256;

/// An effect that runs `0` in every block.
struct Misbehaves(fn());

impl Processor for Misbehaves {
    fn prepare(&mut self, _: &ProcessSetup) {}
    fn reset(&mut self) {}
    fn set_param(&mut self, _: ParamId, _: f64) {}
    fn process(&mut self, _: &mut ProcessBlock<'_>) {
        (self.0)();
    }
}

/// Puts an effect that runs `act` on the master.
fn install(engine: &mut impl EngineControl, act: fn()) {
    engine
        .send(EngineCommand::InstallProcessor {
            slot: 0,
            processor: ProcessorBox(Box::new(Misbehaves(act))),
        })
        .unwrap();
    let mut effects = [None; MAX_EFFECT_SLOTS];
    effects[0] = Some(RenderEffect::on(0, 1.0));
    let master = RenderMixerTrack {
        volume: 1.0,
        pan: 0.0,
        muted: false,
        solo: false,
        route_to: 0,
        effects,
        sends: [None; MAX_MIXER_SENDS],
        stereo: RenderStereo::NEUTRAL,
    };
    let song = RenderSong {
        mixer: vec![master],
        ..RenderSong::default()
    };
    engine
        .send(EngineCommand::SwapSong(Box::new(song)))
        .unwrap();
}

fn named(name: &str) -> EngineConfig {
    EngineConfig {
        device_name: Some(name.to_owned()),
        ..EngineConfig::default()
    }
}

#[test]
fn a_missing_device_falls_back_to_the_default() {
    let backend = FakeBackend::new(&[("Speakers", RATE)]);
    let started = AudioEngine::start_or_fall_back(&backend, &named("Interface")).unwrap();
    assert_eq!(started.engine.device_name(), Some("Speakers"));
    assert_eq!(started.missing_device.as_deref(), Some("Interface"));

    backend.plug("Interface", RATE, 2);
    let started = AudioEngine::start_or_fall_back(&backend, &named("Interface")).unwrap();
    assert_eq!(started.engine.device_name(), Some("Interface"));
    assert_eq!(started.missing_device, None);

    let nothing = FakeBackend::default();
    let result = AudioEngine::start_or_fall_back(&nothing, &named("Interface"));
    assert!(matches!(result, Err(EngineError::NoDevice)));
}

#[test]
fn stream_events_become_faults_and_the_worst_wins() {
    let backend = FakeBackend::new(&[("Speakers", RATE)]);
    let (engine, handle) = AudioEngine::start_on(&backend, &EngineConfig::default()).unwrap();
    let signals = handle.signals();
    assert_eq!(signals.take_fault(), None);

    backend.set_rate("Speakers", 44_100);
    assert_eq!(signals.take_fault(), Some(StreamFault::FormatChanged));
    assert_eq!(signals.take_fault(), None, "read once");

    backend.unplug("Speakers");
    signals.report(StreamEvent::FormatChanged);
    assert_eq!(signals.take_fault(), Some(StreamFault::DeviceLost));

    signals.report(StreamEvent::Rerouted);
    assert_eq!(signals.take_fault(), None, "a rerouted stream still runs");
    assert!(signals.take_rerouted());
    drop(engine);
    assert!(backend.playing_on().is_empty());
}

#[test]
fn a_reopened_stream_can_keep_the_rate_the_device_changed_to() {
    let backend = FakeBackend::new(&[("Speakers", RATE)]);
    backend.set_rate("Speakers", 44_100);
    let follow = EngineConfig {
        follow_device_rate: true,
        ..EngineConfig::default()
    };
    let (engine, _handle) = AudioEngine::start_on(&backend, &follow).unwrap();
    assert_eq!(engine.sample_rate(), 44_100);
    drop(engine);
    let (engine, _handle) = AudioEngine::start_on(&backend, &EngineConfig::default()).unwrap();
    assert_eq!(engine.sample_rate(), RATE);
}

#[test]
fn any_buffer_size_and_channel_count_is_filled() {
    let backend = FakeBackend::default();
    backend.plug("Surround", RATE, 6);
    let config = EngineConfig {
        buffer_frames: 64,
        ..EngineConfig::default()
    };
    let (_engine, mut handle) = AudioEngine::start_on(&backend, &config).unwrap();
    assert_eq!(
        backend.opened(),
        [OpenRecord {
            device: "Surround".into(),
            sample_rate: RATE,
            buffer_frames: 64
        }]
    );
    // The size changes under a running stream, past every internal block.
    for frames in [64, 1, 4_096, 0, 333, 20_000, MAX_BLOCK_FRAMES] {
        let out = backend.pump(frames);
        assert_eq!(out.len(), frames * 6);
        assert!(out.iter().all(|sample| *sample == 0.0), "{frames} frames");
    }
    assert_eq!(handle.signals().take_fault(), None);
    assert!(handle.latest_state().callbacks > 0);
}

#[test]
fn a_panic_while_rendering_is_caught_and_the_stream_goes_silent() {
    let backend = FakeBackend::new(&[("Speakers", RATE)]);
    let (engine, mut handle) = AudioEngine::start_on(&backend, &EngineConfig::default()).unwrap();
    backend.pump(BLOCK);
    install(&mut handle, || panic!("filter blew up"));
    let out = backend.pump(BLOCK);
    assert!(out.iter().all(|sample| *sample == 0.0));
    let signals = handle.signals();
    assert_eq!(signals.take_fault(), Some(StreamFault::Panicked));
    assert_eq!(signals.take_panic().as_deref(), Some("filter blew up"));

    // The broken renderer is never called again.
    let callbacks = handle.latest_state().callbacks;
    assert!(backend.pump(BLOCK).iter().all(|sample| *sample == 0.0));
    assert_eq!(handle.latest_state().callbacks, callbacks);
    assert_eq!(signals.take_fault(), None);
    drop(engine);
}

#[test]
fn a_slow_callback_counts_one_xrun() {
    /// Longer than the 5.3 ms a block of 256 frames lasts.
    const SLOW: Duration = Duration::from_millis(30);
    let backend = FakeBackend::new(&[("Speakers", RATE)]);
    let (_engine, mut handle) = AudioEngine::start_on(&backend, &EngineConfig::default()).unwrap();
    install(&mut handle, || std::thread::sleep(SLOW));
    backend.pump(BLOCK);
    assert_eq!(handle.latest_state().xruns, 1);
    // The next callback is late only because the last one was slow.
    install(&mut handle, || {});
    // A long buffer, so a busy test machine does not add an underrun.
    backend.pump(RATE as usize);
    assert_eq!(handle.latest_state().xruns, 1);
}

#[test]
fn underruns_the_device_reports_are_counted() {
    let backend = FakeBackend::new(&[("Speakers", RATE)]);
    let (_engine, mut handle) = AudioEngine::start_on(&backend, &EngineConfig::default()).unwrap();
    for _ in 0..3 {
        backend.report("Speakers", StreamEvent::Xrun);
    }
    backend.pump(RATE as usize);
    assert_eq!(handle.latest_state().xruns, 3);
    assert_eq!(handle.signals().take_fault(), None);
}
