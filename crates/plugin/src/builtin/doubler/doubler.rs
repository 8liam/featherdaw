//! The doubler. The input, summed to mono, feeds one delay line. Each
//! voice reads it at its own share of Delay, swung by a slow drift and a
//! faster wobble whose depth Variation sets; the moving read bends the
//! pitch a few cents and loosens the timing. Voices are panned left and
//! right by Width with a constant-power law, summed, high-passed by Low
//! cut and mixed with the dry signal. The dry path is not delayed, so
//! there is no latency.

use super::config::*;
use crate::builtin::dsp::{Biquad, Coeffs, DelayLine, Lfo, ms_to_frames, time_coef};
use crate::builtin::effect::{
    DEFAULT_SAMPLE_RATE, Effect, EffectProcessor, hz_param, metered_effect_factory, ms_param,
    percent_param, stepped_param,
};
use crate::builtin::factory::MeteredFactory;
use crate::config::CHANNELS;
use crate::param::ParamDescriptor;
use crate::processor::TransportInfo;

/// Registry entry, with live meters for the editor.
pub(in crate::builtin) fn factory() -> MeteredFactory {
    metered_effect_factory(DOUBLER_ID, NAME, params, |meter| {
        Box::new(EffectProcessor::metered(Doubler::new(), meter))
    })
}

fn params() -> Vec<ParamDescriptor> {
    vec![
        stepped_param(VOICES, VOICES_NAME, VOICES_RANGE, VOICES_DEFAULT),
        ms_param(DELAY, DELAY_NAME, DELAY_RANGE, DELAY_DEFAULT),
        percent_param(
            VARIATION,
            VARIATION_NAME,
            VARIATION_RANGE,
            VARIATION_DEFAULT,
        ),
        percent_param(WIDTH, WIDTH_NAME, WIDTH_RANGE, WIDTH_DEFAULT),
        percent_param(MIX, MIX_NAME, MIX_RANGE, MIX_DEFAULT),
        hz_param(LOW_CUT, LOW_CUT_NAME, LOW_CUT_RANGE, LOW_CUT_DEFAULT),
    ]
}

/// Left and right gains for `pan` -1 to 1, constant power.
fn pan_gains(pan: f32) -> [f32; CHANNELS] {
    let angle = (pan.clamp(-1.0, 1.0) + 1.0) * std::f32::consts::FRAC_PI_4;
    [angle.cos(), angle.sin()]
}

#[derive(Clone, Copy, Default)]
struct Voice {
    drift: Lfo,
    wobble: Lfo,
    gains: [f32; CHANNELS],
}

pub(super) struct Doubler {
    rate: f64,
    voices: usize,
    delay_ms: f64,
    /// Delay in frames as it glides towards `delay_ms`.
    delay_frames: f64,
    glide: f64,
    variation: f64,
    width: f32,
    mix: f32,
    low_cut: f64,
    line: DelayLine,
    voice: [Voice; MAX_VOICES],
    filters: [Biquad; CHANNELS],
}

impl Doubler {
    pub(super) fn new() -> Self {
        let mut doubler = Self {
            rate: DEFAULT_SAMPLE_RATE,
            voices: VOICES_DEFAULT as usize,
            delay_ms: DELAY_DEFAULT,
            delay_frames: 0.0,
            glide: 0.0,
            variation: VARIATION_DEFAULT,
            width: WIDTH_DEFAULT as f32,
            mix: MIX_DEFAULT as f32,
            low_cut: LOW_CUT_DEFAULT,
            line: DelayLine::default(),
            voice: [Voice::default(); MAX_VOICES],
            filters: [Biquad::new(); CHANNELS],
        };
        doubler.update_pans();
        doubler.update_filters();
        doubler.snap_delay();
        doubler
    }

    fn frames_per_ms(&self) -> f64 {
        self.rate / MS_PER_SECOND
    }

    fn snap_delay(&mut self) {
        self.delay_frames = self.delay_ms * self.frames_per_ms();
        self.glide = f64::from(time_coef(GLIDE_MS, self.rate));
    }

    fn update_pans(&mut self) {
        // Fewer voices share the level, so the doubles stay as loud.
        let level = (self.voices as f32).sqrt().recip() * std::f32::consts::SQRT_2;
        for (voice, pan) in self.voice.iter_mut().zip(PANS) {
            voice.gains = pan_gains(pan * self.width).map(|gain| gain * level);
        }
    }

    fn update_filters(&mut self) {
        let coeffs = Coeffs::high_pass(self.low_cut, LOW_CUT_Q, self.rate);
        self.filters
            .iter_mut()
            .for_each(|filter| filter.set(coeffs));
    }

    fn reset_voices(&mut self) {
        for (voice, phase) in self.voice.iter_mut().zip(DRIFT_PHASES) {
            voice.drift.reset();
            voice.drift.advance(phase);
            voice.wobble.reset();
            voice.wobble.advance(phase);
        }
    }
}

impl Effect for Doubler {
    fn prepare(&mut self, sample_rate: f64, _max_block_frames: usize) {
        self.rate = sample_rate;
        let longest = DELAY_RANGE.1 * DELAY_SPREAD.iter().copied().fold(0.0, f64::max);
        let frames = ms_to_frames(longest + DRIFT_MS + WOBBLE_MS, sample_rate);
        self.line.allocate(frames + 2);
        self.update_filters();
        self.snap_delay();
        self.reset();
    }

    fn reset(&mut self) {
        self.line.clear();
        self.filters.iter_mut().for_each(Biquad::reset);
        self.reset_voices();
        self.delay_frames = self.delay_ms * self.frames_per_ms();
    }

    fn set_param(&mut self, id: u32, value: f64) {
        if value.is_nan() {
            return;
        }
        let clamp = |range: (f64, f64)| value.clamp(range.0, range.1);
        match id {
            VOICES => {
                self.voices = clamp(VOICES_RANGE).round() as usize;
                self.update_pans();
            }
            DELAY => self.delay_ms = clamp(DELAY_RANGE),
            VARIATION => self.variation = clamp(VARIATION_RANGE),
            WIDTH => {
                self.width = clamp(WIDTH_RANGE) as f32;
                self.update_pans();
            }
            MIX => self.mix = clamp(MIX_RANGE) as f32,
            LOW_CUT => {
                self.low_cut = clamp(LOW_CUT_RANGE);
                self.update_filters();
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
        let [in_left, in_right] = inputs;
        let [out_left, out_right] = outputs;
        let per_ms = self.frames_per_ms();
        let target = self.delay_ms * per_ms;
        let drift = (DRIFT_MS * self.variation * per_ms) as f32;
        let wobble = (WOBBLE_MS * self.variation * per_ms) as f32;
        let rate = self.rate as f32;
        let dry = 1.0 - self.mix;
        for (frame, (left, right)) in in_left.iter().zip(in_right).enumerate() {
            self.delay_frames = target + (self.delay_frames - target) * self.glide;
            let base = self.delay_frames as f32;
            let mut wet = [0.0_f32; CHANNELS];
            for (index, voice) in self.voice.iter_mut().take(self.voices).enumerate() {
                let delay = base * DELAY_SPREAD[index] as f32
                    + drift * (1.0 + voice.drift.sine(0.0))
                    + wobble * (1.0 + voice.wobble.sine(0.0));
                let sample = self.line.read_frac(delay);
                voice.drift.advance(DRIFT_HZ[index] / rate);
                voice.wobble.advance(WOBBLE_HZ[index] / rate);
                wet[0] += sample * voice.gains[0];
                wet[1] += sample * voice.gains[1];
            }
            self.line.push(0.5 * (left + right));
            let wet_left = self.filters[0].process(wet[0]);
            let wet_right = self.filters[1].process(wet[1]);
            out_left[frame] = left * dry + wet_left * self.mix;
            out_right[frame] = right * dry + wet_right * self.mix;
        }
    }
}
