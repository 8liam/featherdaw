//! Plugin delay compensation across inserts, buses and sends.

use studio_core::{EngineCommand, ProcessorBox, RenderEffect, RenderSend, RenderSong};
use studio_plugin::{EventKind, ParamId, ProcessBlock, ProcessSetup, Processor};

use super::fixture::{LEVEL, Rig, channel, note, song, track};
use super::processors::install;

/// Longest delay a `Latent` can be set to.
const LATENT_MAX: usize = 256;

/// An effect that plays its input `delay` frames late and reports it.
/// Parameter 0 sets the delay.
struct Latent {
    history: Vec<[f32; 2]>,
    delay: usize,
    at: usize,
}

impl Latent {
    fn boxed(delay: usize) -> ProcessorBox {
        ProcessorBox(Box::new(Latent {
            history: vec![[0.0; 2]; LATENT_MAX],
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
            let output = self.history[(self.at + LATENT_MAX - self.delay) % LATENT_MAX];
            block.outputs[0][index] = output[0];
            block.outputs[1][index] = output[1];
            self.at = (self.at + 1) % LATENT_MAX;
        }
    }

    fn set_param(&mut self, id: ParamId, value: f64) {
        if id == ParamId(0) {
            self.delay = (value as usize).min(LATENT_MAX - 1);
        }
    }

    fn latency(&self) -> u32 {
        self.delay as u32
    }
}

fn effect(slot: u32) -> Option<RenderEffect> {
    Some(RenderEffect { slot, mix: 1.0 })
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
    latent.mixer[5].sends[0] = Some(RenderSend { to: 4, level: 1.0 });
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
    rig.left(1_024);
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
