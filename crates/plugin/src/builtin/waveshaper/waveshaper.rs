//! The waveshaper processor.
//!
//! Signal path per channel: drive, transfer curve (optionally at 2x or 4x
//! the sample rate), DC filter, output gain, mix. The curve is a preset or
//! drawn through `POINTS` points, and is baked into a table whenever it
//! changes, in place, so `set_param` never allocates.

use std::f64::consts::PI;

use super::config::*;
use crate::builtin::dsp::{Biquad, Coeffs, DcBlocker, SmoothedParam, db_to_lin};
use crate::builtin::effect::{
    DEFAULT_SAMPLE_RATE, Effect, EffectProcessor, db_param, is_on, metered_effect_factory,
    number_param, percent_param, toggle_param,
};
use crate::builtin::factory::MeteredFactory;
use crate::config::CHANNELS;
use crate::param::ParamDescriptor;
use crate::processor::TransportInfo;

/// Registry entry, with live meters for the editor.
pub(in crate::builtin) fn factory() -> MeteredFactory {
    metered_effect_factory(WAVESHAPER_ID, NAME, params, |meter| {
        Box::new(EffectProcessor::metered(Waveshaper::new(), meter))
    })
}

fn params() -> Vec<ParamDescriptor> {
    let mut params = vec![
        ParamDescriptor::choice(CURVE, CURVE_NAME, &CURVE_LABELS, CURVE_DEFAULT),
        db_param(DRIVE, DRIVE_NAME, DRIVE_RANGE, DRIVE_DEFAULT),
        ParamDescriptor::choice(
            OVERSAMPLE,
            OVERSAMPLE_NAME,
            &OVERSAMPLE_LABELS,
            OVERSAMPLE_DEFAULT,
        ),
        toggle_param(DC_FILTER, DC_FILTER_NAME, true),
        db_param(OUTPUT, OUTPUT_NAME, OUTPUT_RANGE, OUTPUT_DEFAULT),
        percent_param(MIX, MIX_NAME, MIX_RANGE, MIX_DEFAULT),
    ];
    params.extend(
        POINT_NAMES
            .iter()
            .enumerate()
            .map(|(index, name)| number_param(point_id(index), name, POINT_RANGE, point_x(index))),
    );
    params
}

pub(super) fn point_id(index: usize) -> u32 {
    FIRST_POINT + index as u32
}

/// Input level of point `index`, which is also its default output.
fn point_x(index: usize) -> f64 {
    -1.0 + 2.0 * index as f64 / (POINTS - 1) as f64
}

/// The preset curve `kind` at `x` in -1..1.
pub(super) fn preset(kind: u32, x: f64) -> f64 {
    match kind {
        VELVET => (VELVET_KNEE * x).tanh() / VELVET_KNEE.tanh(),
        BITE => x.signum() * (1.0 - (1.0 - x.abs()).powi(BITE_POWER)),
        FOLD => (FOLD_TURNS * PI * x).sin(),
        STAIRS => {
            let omega = 2.0 * PI * STAIRS_STEPS;
            x - (omega * x).sin() / omega
        }
        // Different halves add even harmonics.
        LEAN if x >= 0.0 => x,
        LEAN => LEAN_FLOOR * (LEAN_KNEE * x).tanh() / LEAN_KNEE.tanh(),
        MIRROR => 2.0 * x.abs() - 1.0,
        _ => x,
    }
}

/// A Catmull-Rom curve through `points` at `x` in -1..1.
pub(super) fn drawn(points: &[f64; POINTS], x: f64) -> f64 {
    let segments = (POINTS - 1) as f64;
    let position = ((x + 1.0) / 2.0 * segments).clamp(0.0, segments);
    let index = (position as usize).min(POINTS - 2);
    let t = position - index as f64;
    // Past either end, the curve continues in a straight line, so evenly
    // spaced points on a line draw that line exactly.
    let at = |offset: isize| match index as isize + offset {
        -1 => 2.0 * points[0] - points[1],
        i if i >= POINTS as isize => 2.0 * points[POINTS - 1] - points[POINTS - 2],
        i => points[i as usize],
    };
    let (p0, p1, p2, p3) = (at(-1), at(0), at(1), at(2));
    let t2 = t * t;
    let t3 = t2 * t;
    0.5 * (2.0 * p1
        + (p2 - p0) * t
        + (2.0 * p0 - 5.0 * p1 + 4.0 * p2 - p3) * t2
        + (3.0 * p1 - p0 - 3.0 * p2 + p3) * t3)
}

/// Two sections of a 4th-order low-pass.
#[derive(Clone, Copy)]
struct Anti {
    sections: [Biquad; 2],
}

impl Anti {
    const fn new() -> Self {
        Self {
            sections: [Biquad::new(); 2],
        }
    }

    fn set(&mut self, base_rate: f64, factor: usize) {
        let rate = base_rate * factor as f64;
        for (section, q) in self.sections.iter_mut().zip(OVERSAMPLE_Q) {
            section.set(Coeffs::low_pass(
                base_rate * OVERSAMPLE_CUTOFF_RATIO,
                q,
                rate,
            ));
        }
    }

    fn reset(&mut self) {
        self.sections.iter_mut().for_each(Biquad::reset);
    }

    #[inline]
    fn process(&mut self, sample: f32) -> f32 {
        self.sections
            .iter_mut()
            .fold(sample, |sample, section| section.process(sample))
    }
}

#[derive(Clone, Copy)]
struct Channel {
    up: Anti,
    down: Anti,
    dc: DcBlocker,
}

impl Channel {
    const fn new() -> Self {
        Self {
            up: Anti::new(),
            down: Anti::new(),
            dc: DcBlocker::new(),
        }
    }
}

pub(super) struct Waveshaper {
    rate: f64,
    curve: u32,
    points: [f64; POINTS],
    table: [f32; TABLE_SIZE],
    factor: usize,
    dc_filter: bool,
    drive: SmoothedParam,
    output: SmoothedParam,
    mix: SmoothedParam,
    channels: [Channel; CHANNELS],
}

impl Waveshaper {
    pub(super) fn new() -> Self {
        let mut shaper = Self {
            rate: DEFAULT_SAMPLE_RATE,
            curve: CURVE_DEFAULT as u32,
            points: std::array::from_fn(point_x),
            table: [0.0; TABLE_SIZE],
            factor: OVERSAMPLE_FACTORS[OVERSAMPLE_DEFAULT],
            dc_filter: true,
            drive: SmoothedParam::new(db_to_lin(DRIVE_DEFAULT as f32)),
            output: SmoothedParam::new(1.0),
            mix: SmoothedParam::new(MIX_DEFAULT as f32),
            channels: [Channel::new(); CHANNELS],
        };
        shaper.bake();
        shaper.update_filters();
        shaper
    }

    /// Writes the current curve into the table.
    fn bake(&mut self) {
        let last = (TABLE_SIZE - 1) as f64;
        for (index, entry) in self.table.iter_mut().enumerate() {
            let x = -1.0 + 2.0 * index as f64 / last;
            let y = match self.curve {
                LINE => x,
                DRAWN => drawn(&self.points, x),
                kind => preset(kind, x),
            };
            *entry = y.clamp(-1.0, 1.0) as f32;
        }
    }

    fn update_filters(&mut self) {
        for channel in &mut self.channels {
            channel.up.set(self.rate, self.factor);
            channel.down.set(self.rate, self.factor);
            channel.dc.set_rate(self.rate);
        }
    }

    #[inline]
    fn shape(table: &[f32; TABLE_SIZE], x: f32) -> f32 {
        let last = (TABLE_SIZE - 1) as f32;
        let position = ((x.clamp(-1.0, 1.0) + 1.0) * 0.5 * last).clamp(0.0, last);
        let index = (position as usize).min(TABLE_SIZE - 2);
        let fraction = position - index as f32;
        let near = table[index];
        near + (table[index + 1] - near) * fraction
    }
}

/// `value` inside `range`, or `fallback` for NaN.
fn limit(value: f64, range: (f64, f64), fallback: f64) -> f64 {
    if value.is_nan() {
        fallback
    } else {
        value.clamp(range.0, range.1)
    }
}

impl Effect for Waveshaper {
    fn prepare(&mut self, sample_rate: f64, _max_block_frames: usize) {
        for param in [&mut self.drive, &mut self.output, &mut self.mix] {
            param.set_rate(sample_rate);
            param.snap();
        }
        self.rate = sample_rate;
        self.update_filters();
        self.reset();
    }

    fn reset(&mut self) {
        for channel in &mut self.channels {
            channel.up.reset();
            channel.down.reset();
            channel.dc.reset();
        }
    }

    fn set_param(&mut self, id: u32, value: f64) {
        match id {
            CURVE => {
                let last = f64::from(DRAWN);
                let curve = limit(value, (0.0, last), CURVE_DEFAULT as f64).round() as u32;
                // Automation moves a choice through values that round to the
                // same curve; baking the table again would change nothing.
                if curve != self.curve {
                    self.curve = curve;
                    self.bake();
                }
            }
            DRIVE => self
                .drive
                .set(db_to_lin(limit(value, DRIVE_RANGE, DRIVE_DEFAULT) as f32)),
            OVERSAMPLE => {
                let last = (OVERSAMPLE_FACTORS.len() - 1) as f64;
                let choice = limit(value, (0.0, last), OVERSAMPLE_DEFAULT as f64).round();
                self.factor = OVERSAMPLE_FACTORS[choice as usize];
                self.update_filters();
            }
            DC_FILTER => self.dc_filter = is_on(value),
            OUTPUT => self
                .output
                .set(db_to_lin(limit(value, OUTPUT_RANGE, OUTPUT_DEFAULT) as f32)),
            MIX => self.mix.set(limit(value, MIX_RANGE, MIX_DEFAULT) as f32),
            id if (FIRST_POINT..FIRST_POINT + POINTS as u32).contains(&id) => {
                let index = (id - FIRST_POINT) as usize;
                let point = limit(value, POINT_RANGE, point_x(index));
                if point != self.points[index] {
                    self.points[index] = point;
                    if self.curve == DRAWN {
                        self.bake();
                    }
                }
            }
            _ => {}
        }
    }

    fn render(
        &mut self,
        inputs: [&[f32]; CHANNELS],
        outputs: [&mut [f32]; CHANNELS],
        _transport: &TransportInfo,
    ) {
        let factor = self.factor.clamp(1, MAX_FACTOR);
        let gain = factor as f32;
        for (channel, (input, output)) in inputs.into_iter().zip(outputs).enumerate() {
            let state = &mut self.channels[channel];
            for (frame, (dry, out)) in input.iter().zip(output.iter_mut()).enumerate() {
                let driven = dry * self.drive.peek(frame);
                let mut wet = if factor == 1 {
                    Self::shape(&self.table, driven)
                } else {
                    let mut last = 0.0;
                    for step in 0..factor {
                        let stuffed = if step == 0 { driven * gain } else { 0.0 };
                        let shaped = Self::shape(&self.table, state.up.process(stuffed));
                        last = state.down.process(shaped);
                    }
                    last
                };
                if self.dc_filter {
                    wet = state.dc.process(wet);
                }
                let mix = self.mix.peek(frame);
                *out = dry * (1.0 - mix) + wet * self.output.peek(frame) * mix;
            }
        }
        let frames = inputs[0].len();
        for param in [&mut self.drive, &mut self.output, &mut self.mix] {
            param.advance(frames);
        }
    }
}
