//! What the editor draws of an oscillator: every frame of its table, the
//! frame playing now with its warp, and where that sits in the stack.

use std::sync::Arc;

use super::config::*;
use super::params::*;
use super::tables::{Wavetable, tables};
use super::warp::Warp;
use crate::layout::{FrameStack, ValueOf};
use crate::param::ParamId;

/// Cycles of evenly spaced samples, first frame first.
pub(super) type Frames = Arc<[Vec<f32>]>;

/// Most frames drawn; longer tables are thinned to this many.
const STACK_FRAMES: usize = 16;
/// Samples drawn per frame of the stack, and of the frame playing.
const FRAME_POINTS: usize = 128;
const CURRENT_POINTS: usize = 256;
/// The oscillators' step in the picture: low enough that no warp is held back.
const DRAW_STEP: f64 = 1.0 / 2_048.0;
/// The band-limited copy drawn: smooth, yet every edge still shows.
const DRAW_LEVEL: usize = 2;

/// `table` thinned to at most `STACK_FRAMES` drawn cycles.
pub(super) fn overview(table: &Wavetable) -> Vec<Vec<f32>> {
    let count = table.frames().min(STACK_FRAMES);
    let last = count.saturating_sub(1).max(1) as f64;
    (0..count)
        .map(|index| {
            let (first, mix) = table.frame_position(index as f64 / last);
            let cycle = table.cycle(first, mix, DRAW_LEVEL);
            (0..FRAME_POINTS)
                .map(|point| cycle.read(point as f64 / FRAME_POINTS as f64) as f32)
                .collect()
        })
        .collect()
}

/// The sample at `phase` of the cycle `position` (0 to 1) into `frames`.
fn read(frames: &[Vec<f32>], position: f64, phase: f64) -> f64 {
    let sample = |frame: usize| {
        let Some(cycle) = frames.get(frame).filter(|cycle| !cycle.is_empty()) else {
            return 0.0;
        };
        let at = (phase - phase.floor()) * cycle.len() as f64;
        let index = at as usize % cycle.len();
        let (a, b) = (cycle[index], cycle[(index + 1) % cycle.len()]);
        f64::from(a) + f64::from(b - a) * at.fract()
    };
    let scaled = position.clamp(0.0, 1.0) * frames.len().saturating_sub(1) as f64;
    let first = scaled as usize;
    let mix = scaled.fract();
    if mix <= 0.0 {
        return sample(first);
    }
    sample(first) * (1.0 - mix) + sample(first + 1) * mix
}

/// Oscillator `O`'s stack: `imported` when it plays a file, else its
/// built-in table. An FM warp is drawn as if the other oscillator ran a
/// sine at the same pitch.
pub(super) fn frames<const O: usize>(
    value: ValueOf<'_>,
    imported: Option<&[Vec<f32>]>,
) -> FrameStack {
    let value = |id: usize| value(ParamId(id as u32));
    let plays_file = value(osc_extra(O, OSC_IMPORTED)) >= 0.5;
    let frames = match imported.filter(|_| plays_file) {
        Some(frames) => frames.to_vec(),
        None => {
            let table = (value(osc(O, OSC_TABLE)).round() as usize).min(TABLE_COUNT - 1);
            overview(&tables()[table])
        }
    };
    let position = value(osc(O, OSC_POSITION)).clamp(0.0, 1.0);
    let cycle = |phase: f64| read(&frames, position, phase);
    let warp = Warp::new(
        value(osc_extra(O, OSC_WARP_MODE)).round() as usize,
        value(osc_extra(O, OSC_WARP)),
        DRAW_STEP,
        DRAW_STEP,
        cycle,
    );
    let current = (0..=CURRENT_POINTS)
        .map(|point| {
            let phase = point as f64 / CURRENT_POINTS as f64;
            let other = (phase * std::f64::consts::TAU).sin();
            // A step of zero draws the warp without its band-limiting.
            let folded = |phase: f64| cycle(1.0 - (2.0 * phase - 1.0).abs());
            warp.sample(phase, 0.0, other, cycle, folded) as f32
        })
        .collect();
    FrameStack {
        frames,
        current,
        position: position as f32,
    }
}
