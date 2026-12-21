//! The stereo tool: polarity, width, balance, then mono bass.

use super::config::*;
use crate::builtin::dsp::{
    BUTTERWORTH_Q, Biquad, Coeffs, DelayLine, Lfo, NOTE_LABELS, SmoothedParam, db_to_lin,
    ms_to_frames, note_index, synced_rate,
};
use crate::builtin::effect::{
    DEFAULT_SAMPLE_RATE, Effect, EffectProcessor, db_param, hz_param, is_on,
    metered_effect_factory, percent_param, toggle_param,
};
use crate::builtin::factory::MeteredFactory;
use crate::config::CHANNELS;
use crate::param::{ParamCurve, ParamDescriptor, ParamUnit};
use crate::processor::TransportInfo;

/// Registry entry, with live meters for the editor.
pub(in crate::builtin) fn factory() -> MeteredFactory {
    metered_effect_factory(STEREO_ID, NAME, params, |meter| {
        Box::new(EffectProcessor::metered(Stereo::new(), meter))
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
        db_param(MID_GAIN, MID_GAIN_NAME, MS_GAIN_RANGE, MS_GAIN_DEFAULT),
        db_param(SIDE_GAIN, SIDE_GAIN_NAME, MS_GAIN_RANGE, MS_GAIN_DEFAULT),
        percent_param(
            LOW_WIDTH,
            LOW_WIDTH_NAME,
            BAND_WIDTH_RANGE,
            BAND_WIDTH_DEFAULT,
        ),
        percent_param(
            HIGH_WIDTH,
            HIGH_WIDTH_NAME,
            BAND_WIDTH_RANGE,
            BAND_WIDTH_DEFAULT,
        ),
        hz_param(
            WIDTH_SPLIT,
            WIDTH_SPLIT_NAME,
            WIDTH_SPLIT_RANGE,
            WIDTH_SPLIT_DEFAULT,
        ),
        ParamDescriptor::continuous(
            HAAS,
            HAAS_NAME,
            HAAS_RANGE,
            HAAS_DEFAULT,
            ParamUnit::Milliseconds,
            ParamCurve::Linear,
        ),
        percent_param(
            PAN_LFO_DEPTH,
            PAN_LFO_DEPTH_NAME,
            PAN_LFO_DEPTH_RANGE,
            PAN_LFO_DEPTH_DEFAULT,
        ),
        hz_param(
            PAN_LFO_RATE,
            PAN_LFO_RATE_NAME,
            PAN_LFO_RATE_RANGE,
            PAN_LFO_RATE_DEFAULT,
        ),
        ParamDescriptor::choice(
            PAN_LFO_SYNC,
            PAN_LFO_SYNC_NAME,
            &NOTE_LABELS,
            PAN_LFO_SYNC_DEFAULT,
        ),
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
    mid_gain: f32,
    side_gain: f32,
    low_width: f32,
    high_width: f32,
    split_hz: f64,
    /// Linkwitz-Riley crossovers of the mid and side signals: low-pass
    /// stages, then high-pass stages. The mid goes through both and is
    /// summed, so it stays in phase with the split side.
    crossover: [[[Biquad; 2]; 2]; 2],
    haas_ms: f64,
    /// Frames of delay and which side (0 left, 1 right) gets it.
    haas: (usize, usize),
    haas_lines: [DelayLine; CHANNELS],
    lfo_depth: f32,
    lfo_rate: f64,
    lfo_sync: usize,
    lfo: Lfo,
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
            mid_gain: 1.0,
            side_gain: 1.0,
            low_width: BAND_WIDTH_DEFAULT as f32,
            high_width: BAND_WIDTH_DEFAULT as f32,
            split_hz: WIDTH_SPLIT_DEFAULT,
            crossover: [[[Biquad::new(); 2]; 2]; 2],
            haas_ms: HAAS_DEFAULT,
            haas: (0, 0),
            haas_lines: [DelayLine::default(), DelayLine::default()],
            lfo_depth: PAN_LFO_DEPTH_DEFAULT as f32,
            lfo_rate: PAN_LFO_RATE_DEFAULT,
            lfo_sync: PAN_LFO_SYNC_DEFAULT,
            lfo: Lfo::default(),
        };
        stereo.update();
        stereo
    }

    fn update(&mut self) {
        let coeffs = Coeffs::butterworth_low_pass(self.mono_below.max(MONO_BELOW_MIN), self.rate);
        self.low.iter_mut().for_each(|filter| filter.set(coeffs));
        let low = Coeffs::butterworth_low_pass(self.split_hz, self.rate);
        let high = Coeffs::high_pass(self.split_hz, BUTTERWORTH_Q, self.rate);
        for [lows, highs] in &mut self.crossover {
            lows.iter_mut().for_each(|filter| filter.set(low));
            highs.iter_mut().for_each(|filter| filter.set(high));
        }
        let frames = ms_to_frames(self.haas_ms.abs(), self.rate)
            .min(self.haas_lines[0].capacity().saturating_sub(1));
        self.haas = (frames, usize::from(self.haas_ms > 0.0));
    }

    /// Whether the mid/side stage has anything to do.
    fn shapes_mid_side(&self) -> bool {
        self.mid_gain != 1.0
            || self.side_gain != 1.0
            || self.low_width != 1.0
            || self.high_width != 1.0
    }

    /// Mid and side gains, then separate side widths below and above the
    /// split.
    #[inline]
    fn mid_side(&mut self, l: f32, r: f32) -> (f32, f32) {
        let [mid_bands, side_bands] = &mut self.crossover;
        let (mid_low, mid_high) = split(mid_bands, (l + r) * 0.5 * self.mid_gain);
        let (side_low, side_high) = split(side_bands, (l - r) * 0.5 * self.side_gain);
        let mid = mid_low + mid_high;
        let side = side_low * self.low_width + side_high * self.high_width;
        (mid + side, mid - side)
    }
}

/// Low and high bands of `input` through one Linkwitz-Riley crossover.
#[inline]
fn split([lows, highs]: &mut [[Biquad; 2]; 2], input: f32) -> (f32, f32) {
    let low = lows.iter_mut().fold(input, |s, filter| filter.process(s));
    let high = highs.iter_mut().fold(input, |s, filter| filter.process(s));
    (low, high)
}

impl Effect for Stereo {
    fn prepare(&mut self, sample_rate: f64, _max_block_frames: usize) {
        self.output.set_rate(sample_rate);
        self.output.snap();
        self.rate = sample_rate;
        let haas = ms_to_frames(HAAS_RANGE.1, sample_rate) + 2;
        self.haas_lines
            .iter_mut()
            .for_each(|line| line.allocate(haas));
        self.update();
        self.reset();
    }

    fn reset(&mut self) {
        self.low.iter_mut().for_each(Biquad::reset);
        self.crossover
            .iter_mut()
            .flatten()
            .flatten()
            .for_each(Biquad::reset);
        self.haas_lines.iter_mut().for_each(DelayLine::clear);
        self.lfo.reset();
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
            MID_GAIN => {
                self.mid_gain = db_to_lin(value.clamp(MS_GAIN_RANGE.0, MS_GAIN_RANGE.1) as f32);
            }
            SIDE_GAIN => {
                self.side_gain = db_to_lin(value.clamp(MS_GAIN_RANGE.0, MS_GAIN_RANGE.1) as f32);
            }
            LOW_WIDTH => {
                self.low_width = value.clamp(BAND_WIDTH_RANGE.0, BAND_WIDTH_RANGE.1) as f32;
            }
            HIGH_WIDTH => {
                self.high_width = value.clamp(BAND_WIDTH_RANGE.0, BAND_WIDTH_RANGE.1) as f32;
            }
            WIDTH_SPLIT => {
                self.split_hz = value.clamp(WIDTH_SPLIT_RANGE.0, WIDTH_SPLIT_RANGE.1);
                self.update();
            }
            HAAS => {
                self.haas_ms = value.clamp(HAAS_RANGE.0, HAAS_RANGE.1);
                self.update();
            }
            PAN_LFO_DEPTH => {
                self.lfo_depth = value.clamp(PAN_LFO_DEPTH_RANGE.0, PAN_LFO_DEPTH_RANGE.1) as f32;
            }
            PAN_LFO_RATE => {
                self.lfo_rate = value.clamp(PAN_LFO_RATE_RANGE.0, PAN_LFO_RATE_RANGE.1);
            }
            PAN_LFO_SYNC => self.lfo_sync = note_index(value),
            _ => {}
        }
    }

    fn render(
        &mut self,
        inputs: [&[f32]; CHANNELS],
        outputs: [&mut [f32]; CHANNELS],
        transport: &TransportInfo,
    ) {
        let [in_left, in_right] = inputs;
        let [out_left, out_right] = outputs;
        let mut balance = [(1.0 - self.pan).min(1.0), (1.0 + self.pan).min(1.0)];
        let mono_bass = self.mono_below >= MONO_BELOW_MIN;
        let mid_side = self.shapes_mid_side();
        let (haas, haas_side) = self.haas;
        let lfo_step =
            (synced_rate(self.lfo_sync, transport.tempo, self.lfo_rate) / self.rate) as f32;
        for (frame, (left, right)) in in_left.iter().zip(in_right).enumerate() {
            let output_now = self.output.peek(frame);
            let (mut l, mut r) = (left * self.sign[0], right * self.sign[1]);
            if haas > 0 {
                let line = &mut self.haas_lines[haas_side];
                let sample = if haas_side == 0 { &mut l } else { &mut r };
                line.push(*sample);
                *sample = line.read(haas + 1);
            }
            if self.width != 1.0 {
                let mid = (l + r) * 0.5;
                let side = (l - r) * 0.5 * self.width;
                l = mid + side;
                r = mid - side;
            }
            if mid_side {
                (l, r) = self.mid_side(l, r);
            }
            if self.lfo_depth > 0.0 {
                let pan = (self.pan + self.lfo_depth * self.lfo.sine(0.0)).clamp(-1.0, 1.0);
                self.lfo.advance(lfo_step);
                balance = [(1.0 - pan).min(1.0), (1.0 + pan).min(1.0)];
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
