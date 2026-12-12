//! Sidechain sends, keyed effects and peak controllers.

use studio_core::{
    AutomationScale, EngineCommand, ProcessorBox, RenderAutomationTarget, RenderController,
    RenderControllerKind, RenderControllerTarget, RenderEffect, RenderSend, RenderSong,
};
use studio_plugin::{ProcessBlock, ProcessSetup, Processor};

use super::fixture::{LEVEL, Rig, TICK, note, song};
use super::processors::install;

const SETTLED: usize = 2_000;

/// Writes its sidechain input to its output, or silence without one.
struct KeyEcho {
    declares: bool,
}

impl Processor for KeyEcho {
    fn prepare(&mut self, _setup: &ProcessSetup) {}

    fn reset(&mut self) {}

    fn process(&mut self, block: &mut ProcessBlock<'_>) {
        for side in 0..2 {
            let key = block.sidechain.map(|key| key[side]);
            for (index, sample) in block.outputs[side].iter_mut().enumerate() {
                *sample = key.map_or(0.0, |key| key[index]);
            }
        }
    }

    fn set_param(&mut self, _id: studio_plugin::ParamId, _value: f64) {}

    fn sidechain_input(&self) -> bool {
        self.declares
    }
}

/// Insert 1 holds a hard-left note and sidechains into insert 2.
fn keyed_song() -> RenderSong {
    let mut keyed = song(vec![note(0, 300, 0)]);
    keyed.channels[0].pan = -1.0;
    keyed.mixer[1].sends[0] = Some(RenderSend {
        to: 2,
        level: 1.0,
        sidechain: true,
    });
    keyed
}

fn last_frame(rig: &mut Rig) -> (f32, f32) {
    let out = rig.stereo(SETTLED);
    (out[out.len() - 2], out[out.len() - 1])
}

#[test]
fn a_sidechain_send_carries_no_audio_to_its_destination() {
    let mut rig = Rig::playing(keyed_song());
    let (left, right) = last_frame(&mut rig);
    // Only the direct route reaches master; insert 2 stays silent.
    assert!((left - LEVEL).abs() < 1e-5, "{left}");
    assert_eq!(right, 0.0);
    assert_eq!(rig.renderer.mixer.level(2), 0.0);
    assert!(rig.renderer.mixer.level(1) > 0.0);
}

#[test]
fn only_effects_with_a_sidechain_input_hear_the_key() {
    for (declares, expected) in [(true, LEVEL * 2.0), (false, LEVEL)] {
        let mut keyed = keyed_song();
        keyed.mixer[2].effects[0] = Some(RenderEffect { slot: 0, mix: 1.0 });
        let mut rig = Rig::new(keyed);
        install(&mut rig, 0, ProcessorBox(Box::new(KeyEcho { declares })));
        rig.send(EngineCommand::Play);
        let (left, right) = last_frame(&mut rig);
        // The echo puts the key, the hard-left note, back on insert 2.
        assert!((left - expected).abs() < 1e-5, "{declares}: {left}");
        assert_eq!(right, 0.0);
    }
}

#[test]
fn a_peak_controller_follows_the_source_level_with_its_release() {
    let mut controlled = song(vec![note(0, 100, 0)]);
    controlled.controllers.push(RenderController {
        kind: RenderControllerKind::Peak {
            source: 1,
            base: 0.0,
            volume: 1.0,
            tension: 0.0,
            attack_ms: 0.0,
            release_ms: 50.0,
        },
        lfo: studio_core::Lfo::default(),
        targets: vec![RenderControllerTarget {
            output: 0,
            target: RenderAutomationTarget::MixerVolume(2),
            scale: AutomationScale::Linear { min: 0.0, max: 1.0 },
            min: 0.0,
            max: 1.0,
            curve: 0.0,
        }],
    });
    let mut rig = Rig::playing(controlled);
    let volume = |rig: &Rig| {
        rig.renderer
            .mixer
            .settings(2)
            .map_or(-1.0, |strip| strip.volume)
    };
    rig.stereo(50 * TICK);
    // A centered note reaches the insert at -3 dB.
    let held = volume(&rig);
    assert!(
        (held - LEVEL * std::f32::consts::FRAC_1_SQRT_2).abs() < 0.02,
        "{held}"
    );
    // The note ends at tick 100; a 50 ms release falls over a few blocks.
    rig.stereo(50 * TICK + 1_200);
    let falling = volume(&rig);
    assert!(falling > 0.01 && falling < held, "{falling} after {held}");
    rig.stereo(48_000);
    let settled = volume(&rig);
    assert!(settled < 1e-3, "{settled}");
}
