//! The pitch corrector processor.
//!
//! A YIN detector follows the pitch of the mono sum. Each analysis picks the
//! nearest note the key and scale allow (with a little hysteresis) and sets
//! the shift that lands on it. Humanize keeps part of the input's own
//! movement around a slow average, so vibrato survives. The shift glides to
//! its target over the speed time and drives a delay-line shifter. With
//! formants kept, a formant warp undoes the envelope move the shift causes.
//! Unpitched input relaxes the shift back to zero.

use super::config::*;
use crate::builtin::dsp::{
    DelayLine, FormantWarp, MS_PER_SECOND, NOTE_NAMES, PitchDetector, REFERENCE_KEY,
    SEMITONES_PER_OCTAVE, SmoothedParam, TapShifter, ms_to_frames,
};
use crate::builtin::effect::{
    DEFAULT_SAMPLE_RATE, Effect, EffectProcessor, effect_factory, is_on, ms_linear_param,
    percent_param, toggle_param,
};
use crate::builtin::factory::BuiltinFactory;
use crate::config::CHANNELS;
use crate::param::{ParamCurve, ParamDescriptor, ParamUnit};
use crate::processor::TransportInfo;

/// Registry entry of the pitch corrector.
pub(in crate::builtin) fn factory() -> BuiltinFactory {
    effect_factory(PITCH_CORRECTOR_ID, NAME, params, || {
        Box::new(EffectProcessor::new(PitchCorrector::new()))
    })
}

fn params() -> Vec<ParamDescriptor> {
    let scales: Vec<&'static str> = SCALES.iter().map(|scale| scale.label).collect();
    vec![
        ParamDescriptor::choice(KEY, KEY_NAME, &NOTE_NAMES, KEY_DEFAULT),
        ParamDescriptor::choice(SCALE, SCALE_NAME, &scales, SCALE_DEFAULT),
        ms_linear_param(SPEED, SPEED_NAME, SPEED_RANGE, SPEED_DEFAULT),
        percent_param(HUMANIZE, HUMANIZE_NAME, HUMANIZE_RANGE, HUMANIZE_DEFAULT),
        toggle_param(KEEP_FORMANTS, KEEP_FORMANTS_NAME, KEEP_FORMANTS_DEFAULT),
        percent_param(MIX, MIX_NAME, MIX_RANGE, MIX_DEFAULT),
        ParamDescriptor::continuous(
            REFERENCE,
            REFERENCE_NAME,
            REFERENCE_RANGE,
            REFERENCE_DEFAULT,
            ParamUnit::Hertz,
            ParamCurve::Linear,
        ),
    ]
}

/// `value` inside `range`, or `fallback` for NaN.
fn limit(value: f64, range: (f64, f64), fallback: f64) -> f64 {
    if value.is_nan() {
        fallback
    } else {
        value.clamp(range.0, range.1)
    }
}

/// A choice value as an index below `count`.
fn index(value: f64, count: usize, fallback: usize) -> usize {
    if value.is_nan() {
        fallback
    } else {
        (value.round().max(0.0) as usize).min(count - 1)
    }
}

/// One-pole coefficient that reaches 63% of a step in `ms` at `frames_per_second`.
fn glide_coef(ms: f64, frames_per_second: f64) -> f64 {
    let frames = ms / MS_PER_SECOND * frames_per_second;
    if frames <= 0.0 {
        0.0
    } else {
        (-1.0 / frames).exp()
    }
}

pub(super) struct PitchCorrector {
    rate: f64,
    key: usize,
    scale: usize,
    speed_ms: f64,
    humanize: f64,
    keep_formants: bool,
    reference: f64,
    detector: PitchDetector,
    taps: TapShifter,
    formants: FormantWarp,
    lines: [DelayLine; CHANNELS],
    mix: SmoothedParam,
    /// Note the input is pulled to, as a MIDI key.
    note: Option<i32>,
    /// Slow average of the input pitch, in MIDI keys, for humanize.
    slow: f64,
    /// Shift the glide is heading for, in semitones.
    target: f64,
    /// Current shift, in semitones.
    shift: f64,
    /// Per-frame glide coefficient.
    glide: f64,
    /// Per-analysis coefficient of the slow pitch.
    settle: f64,
}

impl PitchCorrector {
    pub(super) fn new() -> Self {
        let mut corrector = Self {
            rate: DEFAULT_SAMPLE_RATE,
            key: KEY_DEFAULT,
            scale: SCALE_DEFAULT,
            speed_ms: SPEED_DEFAULT,
            humanize: HUMANIZE_DEFAULT,
            keep_formants: KEEP_FORMANTS_DEFAULT,
            reference: REFERENCE_DEFAULT,
            detector: PitchDetector::default(),
            taps: TapShifter::default(),
            formants: FormantWarp::default(),
            lines: [(); CHANNELS].map(|()| DelayLine::default()),
            mix: SmoothedParam::new(MIX_DEFAULT as f32),
            note: None,
            slow: 0.0,
            target: 0.0,
            shift: 0.0,
            glide: 0.0,
            settle: 0.0,
        };
        corrector.update();
        corrector
    }

    fn update(&mut self) {
        self.glide = glide_coef(self.speed_ms, self.rate);
        self.settle = glide_coef(HUMANIZE_SMOOTHING_MS, self.rate / DETECT_HOP as f64);
    }

    fn formant_latency(&self) -> usize {
        if self.keep_formants {
            self.formants.latency()
        } else {
            0
        }
    }

    /// Whether the scale allows `note`.
    fn allowed(&self, note: i32) -> bool {
        let step = (note - self.key as i32).rem_euclid(SEMITONES_PER_OCTAVE as i32);
        SCALES[self.scale]
            .steps
            .iter()
            .any(|allowed| i32::from(*allowed) == step)
    }

    /// The allowed note nearest `pitch` (in MIDI keys), keeping the current
    /// one unless another is clearly nearer.
    fn nearest(&self, pitch: f64) -> i32 {
        let center = pitch.round() as i32;
        let best = (center - NOTE_SEARCH..=center + NOTE_SEARCH)
            .filter(|note| self.allowed(*note))
            .min_by(|a, b| {
                (f64::from(*a) - pitch)
                    .abs()
                    .total_cmp(&(f64::from(*b) - pitch).abs())
            })
            .unwrap_or(center);
        match self.note {
            Some(current)
                if self.allowed(current)
                    && (f64::from(current) - pitch).abs()
                        <= (f64::from(best) - pitch).abs() + NOTE_HYSTERESIS =>
            {
                current
            }
            _ => best,
        }
    }

    /// Picks a new target shift from the latest analysis.
    fn retarget(&mut self) {
        let Some(found) = self.detector.latest() else {
            self.note = None;
            self.target = 0.0;
            return;
        };
        let pitch =
            REFERENCE_KEY + SEMITONES_PER_OCTAVE * (found.frequency / self.reference).log2();
        let note = self.nearest(pitch);
        if self.note == Some(note) {
            self.slow = pitch + (self.slow - pitch) * self.settle;
        } else {
            self.slow = pitch;
        }
        self.note = Some(note);
        self.target = f64::from(note) + self.humanize * (pitch - self.slow) - pitch;
    }
}

impl Effect for PitchCorrector {
    fn prepare(&mut self, sample_rate: f64, _max_block_frames: usize) {
        self.rate = sample_rate;
        self.mix.set_rate(sample_rate);
        self.mix.snap();
        self.detector.allocate(sample_rate, DETECT_HOP);
        self.formants.allocate(sample_rate);
        self.taps
            .set_half(ms_to_frames(SHIFT_WINDOW_MS, sample_rate) / 2);
        let capacity = ms_to_frames(SHIFT_WINDOW_MS, sample_rate) + self.formants.latency() + 4;
        for line in &mut self.lines {
            line.allocate(capacity);
        }
        self.update();
        self.reset();
    }

    fn reset(&mut self) {
        for line in &mut self.lines {
            line.clear();
        }
        self.detector.clear();
        self.formants.reset();
        self.taps.reset();
        self.note = None;
        self.target = 0.0;
        self.shift = 0.0;
    }

    fn set_param(&mut self, id: u32, value: f64) {
        match id {
            KEY => self.key = index(value, NOTE_NAMES.len(), KEY_DEFAULT),
            SCALE => self.scale = index(value, SCALES.len(), SCALE_DEFAULT),
            SPEED => self.speed_ms = limit(value, SPEED_RANGE, SPEED_DEFAULT),
            HUMANIZE => self.humanize = limit(value, HUMANIZE_RANGE, HUMANIZE_DEFAULT),
            REFERENCE => self.reference = limit(value, REFERENCE_RANGE, REFERENCE_DEFAULT),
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
            let dry = [left_in[frame], right_in[frame]];
            if self.detector.push(0.5 * (dry[0] + dry[1])) {
                self.retarget();
            }
            self.shift = self.target + (self.shift - self.target) * self.glide;
            let ratio = 2.0_f64.powf(self.shift / SEMITONES_PER_OCTAVE);
            let taps = self.taps.taps();
            let mut wet = [0.0; CHANNELS];
            let mut aligned = [0.0; CHANNELS];
            for (((line, sample), wet), aligned) in self
                .lines
                .iter_mut()
                .zip(dry)
                .zip(&mut wet)
                .zip(&mut aligned)
            {
                line.push(sample);
                *wet = taps.read(line);
                *aligned = line.read(aligned_delay);
            }
            if self.keep_formants {
                wet = self.formants.tick(wet, ratio);
            }
            let mix = self.mix.peek(frame);
            left_out[frame] = aligned[0] * (1.0 - mix) + wet[0] * mix;
            right_out[frame] = aligned[1] * (1.0 - mix) + wet[1] * mix;
            self.taps.advance(self.taps.speed(ratio));
        }
        self.mix.advance(left_in.len());
    }

    fn latency(&self) -> u32 {
        (self.taps.half() + self.formant_latency()) as u32
    }
}
