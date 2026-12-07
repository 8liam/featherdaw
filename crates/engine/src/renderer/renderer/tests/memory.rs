//! Nothing the audio thread lets go of is dropped there.

use std::sync::Arc;

use studio_core::{EngineCommand, EngineControl, MAX_VOICES, PreviewRequest};

use super::fixture::{RATE, Rig, dc, note, song};
use crate::config::GARBAGE_QUEUE_CAPACITY;

#[test]
fn a_finished_voice_returns_its_buffer() {
    let source = song(vec![note(0, 24, 0)]);
    let sample = source.channels[0].sample.clone().unwrap();
    let mut rig = Rig::playing(source);
    rig.left(1_000);
    // Test, song and voice.
    assert_eq!(Arc::strong_count(&sample), 3);
    rig.left(24 * 250);
    assert_eq!(Arc::strong_count(&sample), 3, "waiting in the garbage ring");
    // The default song from the first swap, then the voice.
    assert_eq!(rig.handle.collect_garbage(), 2);
    assert_eq!(Arc::strong_count(&sample), 2);
}

#[test]
fn a_full_garbage_ring_delays_swaps_and_loses_nothing() {
    let mut rig = Rig::new(song(Vec::new()));
    let swaps = GARBAGE_QUEUE_CAPACITY + 20;
    for _ in 0..swaps {
        rig.send(EngineCommand::SwapSong(Box::new(song(Vec::new()))));
    }
    rig.left(64);
    rig.left(64);
    let mut collected = 0;
    // Every drain makes room for the commands that were left queued.
    for _ in 0..4 {
        collected += rig.handle.collect_garbage();
        rig.left(64);
    }
    collected += rig.handle.collect_garbage();
    assert_eq!(collected, swaps + 1);
}

#[test]
fn voices_are_stolen_when_the_pool_is_full() {
    let notes = (0..MAX_VOICES + 10).map(|_| note(0, 300, 0)).collect();
    let mut rig = Rig::playing(song(notes));
    rig.left(64);
    assert_eq!(rig.renderer.voices.active(), MAX_VOICES);
    assert_eq!(rig.handle.collect_garbage(), 11);
}

#[test]
fn replacing_previews_returns_every_buffer() {
    let buffer = dc(RATE as usize);
    let mut rig = Rig::new(song(Vec::new()));
    for _ in 0..8 {
        rig.send(EngineCommand::Preview(PreviewRequest {
            buffer: buffer.clone(),
            max_frames: None,
        }));
        rig.left(16);
    }
    rig.send(EngineCommand::StopPreview);
    rig.left(1_000);
    rig.handle.collect_garbage();
    assert_eq!(Arc::strong_count(&buffer), 1);
}
