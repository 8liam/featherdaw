//! The Grit processor.
//!
//! A stereo-linked fast and slow follower of the input level measure how
//! far a hit stands out. That gap, scaled by Sensitivity, adds Punch dB to
//! the drive for the length of the hit. The driven signal is clipped at the
//! ceiling, DC from the Warm curve is removed, Tone low-passes the result,
//! and it is mixed with the dry input.

use std::sync::Arc;

use super::config::*;
use crate::builtin::dsp::{
    BUTTERWORTH_Q, Biquad, Coeffs, DcBlocker, Follower, GainTap, SmoothedParam, db_to_lin,
    lin_to_db,
};
use crate::builtin::effect::{
    DEFAULT_SAMPLE_RATE, Effect, EffectProcessor, db_param, hz_param, percent_param,
};
use crate::builtin::metered::{MeteredFactory, metered_factory};
use crate::config::CHANNELS;
use crate::param::ParamDescriptor;
use crate::processor::TransportInfo;

/// Registry entry of Grit.
pub(in crate::builtin) fn factory() -> MeteredFactory {
    metered_factory(GRIT_ID, NAME, params, METER_LABELS, |tap, meter| {
        Box::new(EffectProcessor::metered(Grit::new(tap), meter))
    })
}

fn params() -> Vec<ParamDescriptor> {
    vec![
        db_param(DRIVE, DRIVE_NAME, DRIVE_RANGE, DRIVE_DEFAULT),
        db_param(PUNCH, PUNCH_NAME, PUNCH_RANGE, PUNCH_DEFAULT),
        percent_param(
            SENSITIVITY,
            SENSITIVITY_NAME,
            SENSITIVITY_RANGE,
            SENSITIVITY_DEFAULT,
        ),
        ParamDescriptor::choice(SHAPE, SHAPE_NAME, SHAPE_LABELS, SHAPE_SOFT),
        db_param(CEILING, CEILING_NAME, CEILING_RANGE, CEILING_DEFAULT),
        hz_param(TONE, TONE_NAME, TONE_RANGE, TONE_DEFAULT),
        percent_param(MIX, MIX_NAME, MIX_RANGE, MIX_DEFAULT),
        db_param(OUTPUT, OUTPUT_NAME, OUTPUT_RANGE, OUTPUT_DEFAULT),
    ]
}

/// `driven` clipped at `ceiling` (linear) by `shape`. Slope 1 at zero.
#[inline]
pub(super) fn clip(shape: usize, driven: f32, ceiling: f32) -> f32 {
    let soft = |value: f32, limit: f32| limit * (value / limit).tanh();
    match shape {
        SHAPE_HARD => driven.clamp(-ceiling, ceiling),
        SHAPE_WARM if driven < 0.0 => soft(driven, ceiling * WARM_NEGATIVE),
        _ => soft(driven, ceiling),
    }
}

#[derive(Clone)]
struct Channel {
    dc: DcBlocker,
    tone: Biquad,
}

pub(super) struct Grit {
    rate: f64,
    drive: SmoothedParam,
    punch: f32,
    sensitivity: f32,
    shape: usize,
    ceiling: SmoothedParam,
    tone: f64,
    mix: SmoothedParam,
    output: SmoothedParam,
    fast: Follower,
    slow: Follower,
    channels: [Channel; CHANNELS],
    tap: Arc<GainTap>,
}

impl Grit {
    pub(super) fn new(tap: Arc<GainTap>) -> Self {
        let channel = Channel {
            dc: DcBlocker::new(),
            tone: Biquad::new(),
        };
        let mut grit = Self {
            rate: DEFAULT_SAMPLE_RATE,
            drive: SmoothedParam::new(DRIVE_DEFAULT as f32),
            punch: PUNCH_DEFAULT as f32,
            sensitivity: SENSITIVITY_DEFAULT as f32,
            shape: SHAPE_SOFT,
            ceiling: SmoothedParam::new(db_to_lin(CEILING_DEFAULT as f32)),
            tone: TONE_DEFAULT,
            mix: SmoothedParam::new(MIX_DEFAULT as f32),
            output: SmoothedParam::new(db_to_lin(OUTPUT_DEFAULT as f32)),
            fast: Follower::default(),
            slow: Follower::default(),
            channels: [channel.clone(), channel],
            tap,
        };
        grit.update();
        grit
    }

    fn update(&mut self) {
        self.fast.set(FAST_ATTACK_MS, FAST_RELEASE_MS, self.rate);
        self.slow.set(SLOW_ATTACK_MS, SLOW_RELEASE_MS, self.rate);
        // Fully open, Tone leaves the signal alone.
        let tone = if self.tone >= TONE_RANGE.1 {
            Coeffs::IDENTITY
        } else {
            Coeffs::low_pass(self.tone, BUTTERWORTH_Q, self.rate)
        };
        for channel in &mut self.channels {
            channel.tone.set(tone);
        }
    }

    fn smoothed(&mut self) -> [&mut SmoothedParam; 4] {
        [
            &mut self.drive,
            &mut self.ceiling,
            &mut self.mix,
            &mut self.output,
        ]
    }

    /// Share of a full transient at the newest level, 0 to 1.
    #[inline]
    fn transient(&mut self, level: f32) -> f32 {
        let fast = self.fast.follow(level);
        let slow = self.slow.follow(level);
        if fast <= QUIET {
            return 0.0;
        }
        let gap = (lin_to_db(fast) - lin_to_db(slow) - TRANSIENT_FLOOR_DB).max(0.0);
        (gap * self.sensitivity / TRANSIENT_SPAN_DB).clamp(0.0, 1.0)
    }
}

impl Effect for Grit {
    fn prepare(&mut self, sample_rate: f64, _max_block_frames: usize) {
        self.rate = sample_rate;
        for param in self.smoothed() {
            param.set_rate(sample_rate);
            param.snap();
        }
        for channel in &mut self.channels {
            channel.dc.set_rate(sample_rate);
        }
        self.update();
        self.reset();
    }

    fn reset(&mut self) {
        self.fast.reset();
        self.slow.reset();
        for channel in &mut self.channels {
            channel.dc.reset();
            channel.tone.reset();
        }
        self.tap.set_meter(METER_CLIP, 0.0);
        self.tap.set_meter(METER_PUNCH, 0.0);
    }

    fn set_param(&mut self, id: u32, value: f64) {
        let clamp = |range: (f64, f64)| value.clamp(range.0, range.1);
        match id {
            DRIVE => self.drive.set(clamp(DRIVE_RANGE) as f32),
            PUNCH => self.punch = clamp(PUNCH_RANGE) as f32,
            SENSITIVITY => self.sensitivity = clamp(SENSITIVITY_RANGE) as f32,
            SHAPE => {
                self.shape = value.round().clamp(0.0, (SHAPE_LABELS.len() - 1) as f64) as usize;
            }
            CEILING => self.ceiling.set(db_to_lin(clamp(CEILING_RANGE) as f32)),
            TONE => self.tone = clamp(TONE_RANGE),
            MIX => self.mix.set(clamp(MIX_RANGE) as f32),
            OUTPUT => self.output.set(db_to_lin(clamp(OUTPUT_RANGE) as f32)),
            _ => return,
        }
        self.update();
    }

    fn render(
        &mut self,
        inputs: [&[f32]; CHANNELS],
        outputs: [&mut [f32]; CHANNELS],
        _transport: &TransportInfo,
    ) {
        let [in_left, in_right] = inputs;
        let [out_left, out_right] = outputs;
        let (mut clip_low, mut punch_most) = (1.0_f32, 0.0_f32);
        for (frame, (left, right)) in in_left.iter().zip(in_right).enumerate() {
            let punch = self.punch * self.transient(left.abs().max(right.abs()));
            if punch.abs() > punch_most.abs() {
                punch_most = punch;
            }
            let gain = db_to_lin(self.drive.peek(frame) + punch);
            let ceiling = self.ceiling.peek(frame);
            let mix = self.mix.peek(frame);
            let output = self.output.peek(frame);
            let shape = self.shape;
            let mut run = |channel: &mut Channel, input: f32| {
                let driven = input * gain;
                let clipped = clip(shape, driven, ceiling);
                if driven.abs() > QUIET {
                    clip_low = clip_low.min(clipped.abs() / driven.abs());
                }
                // Only the uneven Warm curve makes DC; the others keep their exact ceiling.
                let centred = if shape == SHAPE_WARM {
                    channel.dc.process(clipped)
                } else {
                    clipped
                };
                let wet = channel.tone.process(centred);
                (input + (wet - input) * mix) * output
            };
            let [left_channel, right_channel] = &mut self.channels;
            out_left[frame] = run(left_channel, *left);
            out_right[frame] = run(right_channel, *right);
        }
        for param in self.smoothed() {
            param.advance(in_left.len());
        }
        for channel in &mut self.channels {
            channel.tone.flush(FILTER_FLOOR);
        }
        self.tap.set_meter(METER_CLIP, lin_to_db(clip_low));
        self.tap.set_meter(METER_PUNCH, punch_most);
    }

    fn take_reduction_db(&mut self) -> f32 {
        -self.tap.meter(METER_CLIP)
    }
}
