//! Checks every built-in effect against the same rules.

use std::collections::HashSet;

use super::factories;
use super::test_support::*;
use crate::config::BUILTIN_PREFIX;
use crate::param::ParamKind;
use crate::registry::{ProcessorFactory, ProcessorKind};
use crate::state::ProcessorState;

const FRAMES: usize = 24_000;
/// Nothing may pass this, even with every gain at its maximum (five EQ bands
/// at +18 dB add up to about 90 dB, 40 000 times).
const SANE_PEAK: f32 = 1.0e6;

fn effects() -> Vec<std::sync::Arc<dyn ProcessorFactory>> {
    factories()
        .into_iter()
        .filter(|factory| factory.info().kind == ProcessorKind::Effect)
        .collect()
}

fn signals() -> Vec<Vec<f32>> {
    vec![
        sweep(20.0, 20_000.0, 0.8, FRAMES),
        noise(1.0, FRAMES, 99),
        impulse(0, FRAMES),
        vec![0.0; FRAMES],
        sine(55.0, 1.0, FRAMES),
    ]
}

fn run_all(rig: &mut Rig) {
    for signal in signals() {
        let [left, right] = rig.run(&signal, &signal);
        assert_finite(&left);
        assert_finite(&right);
        let loudest = peak(&left).max(peak(&right));
        assert!(loudest < SANE_PEAK, "peak {loudest}");
    }
}

#[test]
fn ids_are_unique_and_namespaced() {
    let mut seen = HashSet::new();
    for factory in factories() {
        let id = factory.info().id.as_str().to_string();
        assert!(id.starts_with(BUILTIN_PREFIX), "{id}");
        assert!(seen.insert(id.clone()), "{id} listed twice");
    }
    for id in [
        "eq",
        "reverb",
        "compressor",
        "limiter",
        "filter",
        "distortion",
        "chorus",
        "flanger",
        "phaser",
        "stereo",
        "gate",
        "delay",
    ] {
        assert!(
            seen.contains(&format!("{BUILTIN_PREFIX}{id}")),
            "{id} missing"
        );
    }
}

#[test]
fn descriptors_are_sound() {
    for factory in effects() {
        let instance = factory.create(&ProcessorState::default()).expect("creates");
        let params = instance.controller.params();
        let mut ids = HashSet::new();
        for param in params {
            let name = &param.name;
            assert!(ids.insert(param.id), "{name}: duplicate id");
            assert!(
                param.min <= param.default && param.default <= param.max,
                "{name}"
            );
            assert!(param.min < param.max, "{name}: empty range");
            if let ParamKind::Choice { labels } = &param.kind {
                assert_eq!(labels.len() as f64, param.max + 1.0, "{name}");
            }
            let text = param.format(param.default);
            assert!(!text.is_empty(), "{name}");
        }
    }
}

#[test]
fn defaults_stay_finite_on_every_test_signal() {
    for factory in effects() {
        run_all(&mut Rig::new(factory.as_ref()));
    }
}

#[test]
fn every_parameter_at_its_limits_stays_finite() {
    for factory in effects() {
        let params = factory
            .create(&ProcessorState::default())
            .expect("creates")
            .controller
            .params()
            .to_vec();
        for at_max in [false, true] {
            let mut rig = Rig::new(factory.as_ref());
            for param in &params {
                rig.set(param.id.0, if at_max { param.max } else { param.min });
            }
            run_all(&mut rig);
        }
        // One parameter at a time against the defaults.
        for param in &params {
            for value in [param.min, param.max] {
                let mut rig = Rig::new(factory.as_ref());
                rig.set(param.id.0, value);
                run_all(&mut rig);
            }
        }
    }
}

#[test]
fn out_of_range_values_are_clamped() {
    for factory in effects() {
        let params = factory
            .create(&ProcessorState::default())
            .expect("creates")
            .controller
            .params()
            .to_vec();
        let mut rig = Rig::new(factory.as_ref());
        for param in &params {
            rig.set(param.id.0, f64::MAX);
            rig.set(param.id.0, f64::MIN);
            rig.set(param.id.0, f64::NAN);
            rig.set(param.id.0, param.default);
        }
        run_all(&mut rig);
    }
}

#[test]
fn reset_and_unknown_params_are_harmless() {
    for factory in effects() {
        let mut rig = Rig::new(factory.as_ref());
        rig.set(9_999, 1.0);
        rig.run(&noise(1.0, 2_000, 4), &noise(1.0, 2_000, 5));
        rig.reset();
        run_all(&mut rig);
    }
}

#[test]
fn an_unprepared_effect_passes_audio_through() {
    use crate::processor::ProcessBlock;
    for factory in effects() {
        let mut instance = factory.create(&ProcessorState::default()).expect("creates");
        let input = noise(0.5, 256, 1);
        let (mut left, mut right) = (vec![0.0; 256], vec![0.0; 256]);
        let mut block = ProcessBlock {
            frames: 256,
            inputs: [&input, &input],
            outputs: [&mut left, &mut right],
            sidechain: None,
            events: &[],
            transport: Default::default(),
        };
        instance.processor.process(&mut block);
        assert_eq!(left, input, "{}", factory.info().name);
    }
}

/// A burst then silence: every tail must reach exact zero or stay normal,
/// never denormal, so the mix stays fast and renders hold no subnormals.
#[test]
fn tails_after_a_burst_never_go_denormal() {
    const BURST: usize = SAMPLE_RATE as usize / 4;
    const SILENCE: usize = SAMPLE_RATE as usize * 4;
    let mut signal = sine(220.0, 0.4, BURST);
    signal.resize(BURST + SILENCE, 0.0);
    let mut failed = Vec::new();
    for factory in effects() {
        let mut rig = Rig::new(factory.as_ref());
        let [left, right] = rig.run(&signal, &signal);
        let denormal = left
            .iter()
            .chain(&right)
            .filter(|sample| **sample != 0.0 && sample.abs() < f32::MIN_POSITIVE)
            .count();
        if denormal > 0 {
            failed.push(format!("{} ({denormal})", factory.info().id));
        }
    }
    assert!(failed.is_empty(), "denormal samples from {failed:?}");
}
