//! The stereo tool: polarity, width, balance, then mono bass.

use super::config::*;
use crate::builtin::dsp::{Biquad, Coeffs, SmoothedParam, db_to_lin};
use crate::builtin::effect::{
    DEFAULT_SAMPLE_RATE, Effect, EffectProcessor, db_param, effect_factory, is_on, percent_param,
    toggle_param,
};
use crate::builtin::factory::BuiltinFactory;
use crate::config::CHANNELS;
use crate::param::{ParamCurve, ParamDescriptor, ParamUnit};
use crate::processor::TransportInfo;

/// Registry entry of the stereo tool.
pub(in crate::builtin) fn factory() -> BuiltinFactory {
    effect_factory(STEREO_ID, NAME, params, || {
        Box::new(EffectProcessor::new(Stereo::new()))
    })
}

fn params() -> Vec<ParamDescriptor> {
    vec![
        percent_param(WIDTH, WIDTH_NAME, WIDTH_RANGE, WIDTH_DEFAULT),
        percent_param(PAN, PAN_NAME, PAN_RANGE, PAN_DEFAULT),
        toggle_param(INVERT_LEFT, INVERT_LEFT_NAME, false),
        toggle_param(INVERT_RIGHT, INVERT_RIGHT_NAME, false),
        ParamDescriptor::continuous(
            MONO_BELOW,
            MONO_BELOW_NAME,
            MONO_BELOW_RANGE,
            MONO_BELOW_DEFAULT,
            ParamUnit::Hertz,
            ParamCurve::Linear,
        ),
        db_param(OUTPUT, OUTPUT_NAME, OUTPUT_RANGE, OUTPUT_DEFAULT),
    ]
}

pub(super) struct Stereo {
    rate: f64,
    width: f32,
    pan: f32,
    sign: [f32; CHANNELS],
    mono_below: f64,
    output: SmoothedParam,
    low: [Biquad; CHANNELS],
}

impl Stereo {
    pub(super) fn new() -> Self {
        let mut stereo = Self {
            rate: DEFAULT_SAMPLE_RATE,
            width: WIDTH_DEFAULT as f32,
            pan: PAN_DEFAULT as f32,
            sign: [1.0; CHANNELS],
            mono_below: MONO_BELOW_DEFAULT,
            output: SmoothedParam::new(1.0),
            low: [Biquad::new(); CHANNELS],
        };
        stereo.update();
        stereo
    }

    fn update(&mut self) {
        let coeffs = Coeffs::butterworth_low_pass(self.mono_below.max(MONO_BELOW_MIN), self.rate);
        self.low.iter_mut().for_each(|filter| filter.set(coeffs));
    }
}

impl Effect for Stereo {
    fn prepare(&mut self, sample_rate: f64, _max_block_frames: usize) {
        self.output.set_rate(sample_rate);
        self.output.snap();
        self.rate = sample_rate;
        self.update();
        self.reset();
    }

    fn reset(&mut self) {
        self.low.iter_mut().for_each(Biquad::reset);
    }

    fn set_param(&mut self, id: u32, value: f64) {
        match id {
            WIDTH => self.width = value.clamp(WIDTH_RANGE.0, WIDTH_RANGE.1) as f32,
            PAN => self.pan = value.clamp(PAN_RANGE.0, PAN_RANGE.1) as f32,
            INVERT_LEFT => self.sign[0] = if is_on(value) { -1.0 } else { 1.0 },
            INVERT_RIGHT => self.sign[1] = if is_on(value) { -1.0 } else { 1.0 },
            MONO_BELOW => {
                self.mono_below = value.clamp(MONO_BELOW_RANGE.0, MONO_BELOW_RANGE.1);
                self.update();
            }
            OUTPUT => self
                .output
                .set(db_to_lin(value.clamp(OUTPUT_RANGE.0, OUTPUT_RANGE.1) as f32)),
            _ => {}
        }
    }

    fn render(
        &mut self,
        inputs: [&[f32]; CHANNELS],
        outputs: [&mut [f32]; CHANNELS],
        _transport: &TransportInfo,
    ) {
        let [in_left, in_right] = inputs;
        let [out_left, out_right] = outputs;
        let balance = [(1.0 - self.pan).min(1.0), (1.0 + self.pan).min(1.0)];
        let mono_bass = self.mono_below >= MONO_BELOW_MIN;
        for (frame, (left, right)) in in_left.iter().zip(in_right).enumerate() {
            let output_now = self.output.peek(frame);
            let (mut l, mut r) = (left * self.sign[0], right * self.sign[1]);
            if self.width != 1.0 {
                let mid = (l + r) * 0.5;
                let side = (l - r) * 0.5 * self.width;
                l = mid + side;
                r = mid - side;
            }
            l *= balance[0];
            r *= balance[1];
            if mono_bass {
                let (low_l, low_r) = (self.low[0].process(l), self.low[1].process(r));
                let mono = (low_l + low_r) * 0.5;
                l = l - low_l + mono;
                r = r - low_r + mono;
            }
            out_left[frame] = l * output_now;
            out_right[frame] = r * output_now;
        }
        self.output.advance(in_left.len());
    }
}
