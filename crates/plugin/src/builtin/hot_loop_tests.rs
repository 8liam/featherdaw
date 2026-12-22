//! Render cost of the instruments and reverbs whose inner loops dominate a
//! dense project, in nanoseconds per frame. Timing only, so ignored: run
//! with `cargo test -p studio-plugin --release --lib hot_loop -- --ignored
//! --nocapture --test-threads=1`.

use super::probe::{instance, on, render_ns_per_frame};
use super::test_support::{Rig, noise};
use crate::Event;
use crate::registry::ProcessorFactory;

const SECONDS: usize = 10;
const FRAMES: usize = SECONDS * 48_000;
const RUNS: usize = 7;
/// A chord across five octaves, struck at the start.
const CHORD: [u8; 10] = [36, 43, 48, 52, 55, 60, 64, 67, 71, 74];
/// Frames between restrikes of the chord, for the instruments that decay.
const RESTRIKE: usize = 24_000;

fn chord(every: Option<usize>) -> Vec<Event> {
    let starts = every.map_or(vec![0], |every| (0..FRAMES).step_by(every).collect());
    starts
        .into_iter()
        .flat_map(|start| CHORD.map(|key| on(key, start)))
        .collect()
}

fn instrument_cost(id: &str, events: &[Event]) {
    let mut instrument = instance(id);
    let ns = render_ns_per_frame(instrument.processor.as_mut(), FRAMES, events, RUNS);
    println!("{id}: {ns:.1} ns per frame");
}

fn effect_cost(name: &str, factory: &dyn ProcessorFactory) {
    effect_cost_with(name, factory, &[]);
}

/// `effect_cost` with saved parameter values.
fn effect_cost_with(name: &str, factory: &dyn ProcessorFactory, params: &[(u32, f64)]) {
    let left = noise(0.5, FRAMES, 3);
    let right = noise(0.5, FRAMES, 5);
    let ns = (0..RUNS)
        .map(|_| {
            let mut rig = Rig::with_state(factory, params);
            let start = std::time::Instant::now();
            std::hint::black_box(rig.run(&left, &right));
            start.elapsed().as_nanos() as f64 / FRAMES as f64
        })
        .fold(f64::MAX, f64::min);
    println!("{name}: {ns:.1} ns per frame");
}

#[test]
#[ignore = "timing, run by hand in release"]
fn hot_loop_drawbar() {
    instrument_cost(super::DRAWBAR_ID, &chord(None));
}

#[test]
#[ignore = "timing, run by hand in release"]
fn hot_loop_tines() {
    instrument_cost(super::TINES_ID, &chord(Some(RESTRIKE)));
}

#[test]
#[ignore = "timing, run by hand in release"]
fn hot_loop_fm() {
    instrument_cost(super::FM_ID, &chord(None));
}

#[test]
#[ignore = "timing, run by hand in release"]
fn hot_loop_plate() {
    effect_cost("plate", &super::plate::factory());
}

#[test]
#[ignore = "timing, run by hand in release"]
fn hot_loop_reverb() {
    effect_cost("reverb", &super::reverb::factory());
}

#[test]
#[ignore = "timing, run by hand in release"]
fn hot_loop_multiband() {
    let factory = super::multiband::factory();
    effect_cost("multiband", &factory);
    // Five bands, Sidechain on External, and Upward at 75% on each band.
    let mut busy = vec![(1, 5.0), (12, 1.0)];
    busy.extend((0..5).map(|band| (201 + band * 10, 0.75)));
    effect_cost_with("multiband, all on", &factory, &busy);
}

#[test]
#[ignore = "timing, run by hand in release"]
fn hot_loop_maximizer() {
    effect_cost("maximizer", &super::maximizer::factory());
}

#[test]
#[ignore = "timing, run by hand in release"]
fn hot_loop_tideline() {
    let factory = super::tideline::factory();
    // Eight bands with 6 dB of gain, dynamics above -80 dB and 24 dB of
    // downward range, so every filter is redesigned all the time.
    let mut busy: Vec<(u32, f64)> = (0..8)
        .map(|band| 100 + band * 20)
        .flat_map(|band| {
            [
                (band + 3, 6.0),
                (band + 7, 1.0),
                (band + 8, -80.0),
                (band + 12, -24.0),
            ]
        })
        .collect();
    effect_cost_with("tideline, zero latency", &factory, &busy);
    busy.push((1, 1.0));
    effect_cost_with("tideline, linear phase", &factory, &busy);
}
