//! The Formant Shifter processor.
//!
//! Each channel writes into a delay line. With a pitch shift, a
//! `TapShifter` reads it at the wanted ratio; without one, a plain read at
//! the same mean delay passes it straight through, so the taps add no
//! crossfade colour. The result runs through a `FormantWarp`, a cepstral
//! envelope warp, that puts the spectral envelope back where the input had
//! it and then moves it by the formant shift: its warp is the pitch ratio
//! over the formant ratio. Throat bends the warp below 1 kHz, where the
//! first formant sits.
//!
//! Character is a macro on top of Formant and Pitch: it moves both the same
//! way, a little, for a smaller or bigger voice.
//!
//! Each mode has its own shifter window and warp frame: Quality resolves
//! the envelope finely, Low latency cuts the delay to about 15 ms. The
//! latency is half the window plus the warp frame, whatever the settings,
//! and the dry path is delayed to match.

use super::config::*;
use crate::builtin::dsp::{
    DelayLine, FORMANT_TILT_PIVOT_HZ, FormantWarp, SmoothedParam, TapShifter, ms_to_frames,
};
use crate::builtin::effect::{Effect, EffectProcessor, metered_effect_factory, percent_param};
use crate::builtin::factory::MeteredFactory;
use crate::config::CHANNELS;
use crate::param::{ParamCurve, ParamDescriptor, ParamUnit};
use crate::processor::TransportInfo;

/// Registry entry, with live meters for the editor.
pub(in crate::builtin) fn factory() -> MeteredFactory {
    metered_effect_factory(FORMANT_ID, NAME, params, |meter| {
        Box::new(EffectProcessor::metered(FormantShifter::new(), meter))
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
        semitones_param(FORMANT, FORMANT_NAME, FORMANT_RANGE, FORMANT_DEFAULT),
        semitones_param(PITCH, PITCH_NAME, PITCH_RANGE, PITCH_DEFAULT),
        percent_param(
            CHARACTER,
            CHARACTER_NAME,
            CHARACTER_RANGE,
            CHARACTER_DEFAULT,
        ),
        percent_param(THROAT, THROAT_NAME, THROAT_RANGE, THROAT_DEFAULT),
        percent_param(MIX, MIX_NAME, MIX_RANGE, MIX_DEFAULT),
        ParamDescriptor::choice(MODE, MODE_NAME, &MODE_LABELS, QUALITY),
    ]
}

/// Frequency ratio of `semitones`.
pub(super) fn ratio(semitones: f64) -> f64 {
    (semitones / SEMITONES_PER_OCTAVE).exp2()
}

/// The formant and pitch shifts in semitones that `formant`, `pitch` and
/// `character` add up to, each inside its range.
pub(super) fn shifts(formant: f64, pitch: f64, character: f64) -> (f64, f64) {
    (
        (formant + character * CHARACTER_FORMANT_SEMITONES).clamp(FORMANT_RANGE.0, FORMANT_RANGE.1),
        (pitch + character * CHARACTER_PITCH_SEMITONES).clamp(PITCH_RANGE.0, PITCH_RANGE.1),
    )
}

/// The warp tilt below the pivot for `throat`: more throat, lower first
/// formant.
pub(super) fn tilt(throat: f64) -> f64 {
    -throat * THROAT_TILT
}

/// How far the output's envelope at `hz` reads the input's: the inverse of
/// the formant move, bent below the pivot by `tilt`.
pub(super) fn source_hz(hz: f64, formant_ratio: f64, tilt: f64) -> f64 {
    let bend = (hz / FORMANT_TILT_PIVOT_HZ).min(1.0).powf(tilt);
    hz / formant_ratio * bend
}

pub(super) struct FormantShifter {
    formant: f64,
    pitch: f64,
    character: f64,
    throat: f64,
    mode: usize,
    taps: TapShifter,
    /// Half shifter windows of each mode, in frames.
    halves: [usize; MODE_COUNT],
    /// Phasor step per frame.
    speed: f64,
    /// Whether the pitch moves, so the taps run.
    shifting: bool,
    /// Envelope warp: pitch ratio over formant ratio.
    warp: f64,
    tilt: f32,
    warps: [FormantWarp; MODE_COUNT],
    mix: SmoothedParam,
    lines: [DelayLine; CHANNELS],
}

/// `value` inside `range`, or `fallback` for NaN.
fn limit(value: f64, range: (f64, f64), fallback: f64) -> f64 {
    if value.is_nan() {
        fallback
    } else {
        value.clamp(range.0, range.1)
    }
}

impl FormantShifter {
    pub(super) fn new() -> Self {
        let mut shifter = Self {
            formant: FORMANT_DEFAULT,
            pitch: PITCH_DEFAULT,
            character: CHARACTER_DEFAULT,
            throat: THROAT_DEFAULT,
            mode: QUALITY,
            taps: TapShifter::default(),
            halves: [1; MODE_COUNT],
            speed: 0.0,
            shifting: false,
            warp: 1.0,
            tilt: 0.0,
            warps: [(); MODE_COUNT].map(|()| FormantWarp::default()),
            mix: SmoothedParam::new(MIX_DEFAULT as f32),
            lines: [(); CHANNELS].map(|()| DelayLine::default()),
        };
        shifter.update();
        shifter
    }

    fn update(&mut self) {
        self.taps.set_half(self.halves[self.mode]);
        let (formant, pitch) = shifts(self.formant, self.pitch, self.character);
        let pitch = ratio(pitch);
        self.shifting = (pitch - 1.0).abs() > PITCH_UNITY;
        self.speed = self.taps.speed(pitch);
        self.warp = pitch / ratio(formant);
        self.tilt = tilt(self.throat) as f32;
    }
}

impl Effect for FormantShifter {
    fn prepare(&mut self, sample_rate: f64, _max_block_frames: usize) {
        self.mix.set_rate(sample_rate);
        self.mix.snap();
        for ((warp, half), (window, frame)) in self
            .warps
            .iter_mut()
            .zip(&mut self.halves)
            .zip(WINDOW_MS.into_iter().zip(FRAME_SECONDS))
        {
            warp.allocate_adaptive(sample_rate, frame);
            *half = (ms_to_frames(window, sample_rate) / 2).max(1);
        }
        let capacity = (0..MODE_COUNT)
            .map(|mode| 2 * self.halves[mode] + self.warps[mode].latency())
            .max()
            .unwrap_or(0)
            + 4;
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
        for warp in &mut self.warps {
            warp.reset();
        }
        self.taps.reset();
    }

    fn set_param(&mut self, id: u32, value: f64) {
        match id {
            FORMANT => self.formant = limit(value, FORMANT_RANGE, FORMANT_DEFAULT),
            PITCH => self.pitch = limit(value, PITCH_RANGE, PITCH_DEFAULT),
            CHARACTER => self.character = limit(value, CHARACTER_RANGE, CHARACTER_DEFAULT),
            THROAT => self.throat = limit(value, THROAT_RANGE, THROAT_DEFAULT),
            MODE => {
                let mode = if value.round() as usize == LOW_LATENCY {
                    LOW_LATENCY
                } else {
                    QUALITY
                };
                if mode != self.mode {
                    self.mode = mode;
                    self.warps[mode].reset();
                    self.taps.reset();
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
        let half = self.taps.half();
        let warp = &mut self.warps[self.mode];
        let aligned_delay = half + 1 + warp.latency();
        for frame in 0..left_in.len() {
            let taps = self.taps.taps();
            let dry = [left_in[frame], right_in[frame]];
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
                *wet = if self.shifting {
                    taps.read(line)
                } else {
                    line.read(half + 1)
                };
                *aligned = line.read(aligned_delay);
            }
            let wet = warp.tick_tilted(wet, self.warp, self.tilt);
            let mix = self.mix.peek(frame);
            left_out[frame] = aligned[0] * (1.0 - mix) + wet[0] * mix;
            right_out[frame] = aligned[1] * (1.0 - mix) + wet[1] * mix;
            if self.shifting {
                self.taps.advance(self.speed);
            }
        }
        self.mix.advance(left_in.len());
    }

    fn latency(&self) -> u32 {
        (self.taps.half() + self.warps[self.mode].latency()) as u32
    }
}
