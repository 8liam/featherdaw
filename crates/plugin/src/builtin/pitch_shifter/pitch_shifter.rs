//! The pitch shifter processor.
//!
//! Each channel writes into a delay line that a `TapShifter` reads at the
//! wanted pitch ratio. The mean delay is half a window, which is the
//! reported latency; the dry path is delayed to match.
//!
//! With formants kept, the shifted signal also runs through a `FormantWarp`
//! that puts its spectral envelope back where the input had it, moved by the
//! formant shift. That adds the warp's latency, and the dry path follows.

use super::config::*;
use crate::builtin::dsp::{DelayLine, FormantWarp, SmoothedParam, TapShifter, ms_to_frames};
use crate::builtin::effect::{
    DEFAULT_SAMPLE_RATE, Effect, EffectProcessor, is_on, metered_effect_factory, ms_linear_param,
    number_param, percent_param, toggle_param,
};
use crate::builtin::factory::MeteredFactory;
use crate::config::CHANNELS;
use crate::param::{ParamCurve, ParamDescriptor, ParamUnit};
use crate::processor::TransportInfo;

/// Registry entry, with live meters for the editor.
pub(in crate::builtin) fn factory() -> MeteredFactory {
    metered_effect_factory(PITCH_SHIFTER_ID, NAME, params, |meter| {
        Box::new(EffectProcessor::metered(PitchShifter::new(), meter))
    })
}

fn semitones_param(
    id: u32,
    name: &'static str,
    range: (f64, f64),
    default: f64,
) -> ParamDescriptor {
    ParamDescriptor::continuous(
        id,
        name,
        range,
        default,
        ParamUnit::Semitones,
        ParamCurve::Linear,
    )
}

fn params() -> Vec<ParamDescriptor> {
    vec![
        semitones_param(PITCH, PITCH_NAME, PITCH_RANGE, PITCH_DEFAULT),
        number_param(FINE, FINE_NAME, FINE_RANGE, FINE_DEFAULT),
        ms_linear_param(WINDOW, WINDOW_NAME, WINDOW_RANGE, WINDOW_DEFAULT),
        percent_param(MIX, MIX_NAME, MIX_RANGE, MIX_DEFAULT),
        semitones_param(FORMANT, FORMANT_NAME, FORMANT_RANGE, FORMANT_DEFAULT),
        toggle_param(KEEP_FORMANTS, KEEP_FORMANTS_NAME, KEEP_FORMANTS_DEFAULT),
    ]
}

struct Channel {
    line: DelayLine,
}

pub(super) struct PitchShifter {
    rate: f64,
    semitones: f64,
    cents: f64,
    window_ms: f64,
    formant: f64,
    keep_formants: bool,
    taps: TapShifter,
    /// Phasor step per frame.
    speed: f64,
    /// Envelope warp of the formant stage: pitch ratio over formant ratio.
    warp: f64,
    formants: FormantWarp,
    mix: SmoothedParam,
    channels: [Channel; CHANNELS],
}

/// Frequency ratio of `semitones`.
fn ratio(semitones: f64) -> f64 {
    2.0_f64.powf(semitones / SEMITONES_PER_OCTAVE)
}

impl PitchShifter {
    pub(super) fn new() -> Self {
        let mut shifter = Self {
            rate: DEFAULT_SAMPLE_RATE,
            semitones: PITCH_DEFAULT,
            cents: FINE_DEFAULT,
            window_ms: WINDOW_DEFAULT,
            formant: FORMANT_DEFAULT,
            keep_formants: KEEP_FORMANTS_DEFAULT,
            taps: TapShifter::default(),
            speed: 0.0,
            warp: 1.0,
            formants: FormantWarp::default(),
            mix: SmoothedParam::new(MIX_DEFAULT as f32),
            channels: [(); CHANNELS].map(|()| Channel {
                line: DelayLine::default(),
            }),
        };
        shifter.update();
        shifter
    }

    fn update(&mut self) {
        self.taps
            .set_half(ms_to_frames(self.window_ms, self.rate) / 2);
        let pitch = ratio(self.semitones + self.cents / CENTS_PER_SEMITONE);
        self.speed = self.taps.speed(pitch);
        self.warp = pitch / ratio(self.formant);
    }

    /// Extra frames the formant stage adds, while it runs.
    fn formant_latency(&self) -> usize {
        if self.keep_formants {
            self.formants.latency()
        } else {
            0
        }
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

impl Effect for PitchShifter {
    fn prepare(&mut self, sample_rate: f64, _max_block_frames: usize) {
        self.rate = sample_rate;
        self.mix.set_rate(sample_rate);
        self.mix.snap();
        self.formants.allocate(sample_rate);
        let capacity = ms_to_frames(WINDOW_RANGE.1, sample_rate) + self.formants.latency() + 4;
        for channel in &mut self.channels {
            channel.line.allocate(capacity);
        }
        self.update();
        self.reset();
    }

    fn reset(&mut self) {
        for channel in &mut self.channels {
            channel.line.clear();
        }
        self.formants.reset();
        self.taps.reset();
    }

    fn set_param(&mut self, id: u32, value: f64) {
        match id {
            PITCH => self.semitones = limit(value, PITCH_RANGE, PITCH_DEFAULT),
            FINE => self.cents = limit(value, FINE_RANGE, FINE_DEFAULT),
            WINDOW => self.window_ms = limit(value, WINDOW_RANGE, WINDOW_DEFAULT),
            FORMANT => self.formant = limit(value, FORMANT_RANGE, FORMANT_DEFAULT),
            KEEP_FORMANTS => {
                let keep = is_on(value);
                if keep != self.keep_formants {
                    self.keep_formants = keep;
                    self.formants.reset();
                }
            }
            MIX => {
                self.mix.set(limit(value, MIX_RANGE, MIX_DEFAULT) as f32);
                return;
            }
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
        let [left_in, right_in] = inputs;
        let [left_out, right_out] = outputs;
        let aligned_delay = self.taps.half() + 1 + self.formant_latency();
        for frame in 0..left_in.len() {
            let taps = self.taps.taps();
            let dry = [left_in[frame], right_in[frame]];
            let mut wet = [0.0; CHANNELS];
            let mut aligned = [0.0; CHANNELS];
            for (((channel, sample), wet), aligned) in self
                .channels
                .iter_mut()
                .zip(dry)
                .zip(&mut wet)
                .zip(&mut aligned)
            {
                channel.line.push(sample);
                *wet = taps.read(&channel.line);
                *aligned = channel.line.read(aligned_delay);
            }
            if self.keep_formants {
                wet = self.formants.tick(wet, self.warp);
            }
            let mix = self.mix.peek(frame);
            left_out[frame] = aligned[0] * (1.0 - mix) + wet[0] * mix;
            right_out[frame] = aligned[1] * (1.0 - mix) + wet[1] * mix;
            self.taps.advance(self.speed);
        }
        self.mix.advance(left_in.len());
    }

    fn latency(&self) -> u32 {
        (self.taps.half() + self.formant_latency()) as u32
    }
}
