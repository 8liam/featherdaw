//! One harmony voice: its settings, its shifter and what follows the shared
//! formant stage.

use super::config::*;
use crate::builtin::dsp::{
    CENTS_PER_SEMITONE, DelayLine, SEMITONES_PER_OCTAVE, ScaleMask, SmoothedParam, TapShifter,
    db_to_lin, ms_to_frames, step_note, time_coef,
};
use crate::builtin::effect::is_on;
use crate::builtin::sample_kit::balance;
use crate::config::CHANNELS;

/// Frequency ratio of `semitones`.
pub(super) fn ratio(semitones: f64) -> f64 {
    2.0_f64.powf(semitones / SEMITONES_PER_OCTAVE)
}

/// Linear gain of a level knob, silent at the bottom of its range.
pub(super) fn level_gain(db: f64) -> f32 {
    if db <= LEVEL_RANGE.0 {
        0.0
    } else {
        db_to_lin(db as f32)
    }
}

/// `value` inside `range`.
pub(super) fn limit(value: f64, range: (f64, f64)) -> f64 {
    value.clamp(range.0, range.1)
}

/// A choice value as an index below `count`.
pub(super) fn choice_index(value: f64, count: usize) -> usize {
    (value.round().max(0.0) as usize).min(count - 1)
}

pub(super) struct Voice {
    pub(super) on: bool,
    semitone_mode: bool,
    /// Scale steps from the lead.
    degrees: i32,
    semitones: f64,
    level: f64,
    pan: f64,
    keep_formants: bool,
    formant: f64,
    /// In semitones.
    detune: f64,
    delay_ms: f64,

    taps: TapShifter,
    /// Shift the glide is heading for, in semitones, without detune.
    pub(super) target: f64,
    /// Current shift, in semitones, with detune.
    shift: f64,
    /// Opens while the voice sings. Applied before the formant stage, so it
    /// stays in time with the pitch.
    gate: SmoothedParam,
    gains: [SmoothedParam; CHANNELS],
    line: DelayLine,
    /// Wanted and current delay, in frames.
    delay_target: f32,
    delay: f32,
    delay_glide: f32,
    /// Frames until everything the voice sang has left the later stages.
    tail: usize,
    rate: f64,
}

impl Voice {
    pub(super) fn new(defaults: &'static VoiceDefaults) -> Self {
        Self {
            on: defaults.on,
            semitone_mode: MODE_DEFAULT == MODE_SEMITONES,
            degrees: defaults.degree as i32 - UNISON,
            semitones: defaults.semitones,
            level: VOICE_LEVEL_DEFAULT,
            pan: defaults.pan,
            keep_formants: KEEP_FORMANTS_DEFAULT,
            formant: FORMANT_DEFAULT,
            detune: DETUNE_DEFAULT,
            delay_ms: DELAY_DEFAULT,
            taps: TapShifter::default(),
            target: 0.0,
            shift: 0.0,
            gate: SmoothedParam::new(0.0),
            gains: [SmoothedParam::new(0.0); CHANNELS],
            line: DelayLine::default(),
            delay_target: 0.0,
            delay: 0.0,
            delay_glide: 0.0,
            tail: 0,
            rate: 1.0,
        }
    }

    /// Sets the parameter at `offset` of this voice.
    pub(super) fn set_param(&mut self, offset: u32, value: f64) {
        match offset {
            ON => self.on = is_on(value),
            MODE => {
                self.semitone_mode = choice_index(value, MODES.len()) == MODE_SEMITONES;
            }
            DEGREE => {
                let index = choice_index(value, DEGREES.len());
                self.degrees = index as i32 - UNISON;
            }
            SEMITONES => {
                self.semitones = limit(value, SEMITONES_RANGE).round();
            }
            LEVEL => self.level = limit(value, LEVEL_RANGE),
            PAN => self.pan = limit(value, PAN_RANGE),
            KEEP_FORMANTS => self.keep_formants = is_on(value),
            FORMANT => self.formant = limit(value, FORMANT_RANGE),
            DETUNE => {
                self.detune = limit(value, DETUNE_RANGE) / CENTS_PER_SEMITONE;
            }
            DELAY => {
                self.delay_ms = limit(value, DELAY_RANGE);
                self.delay_target = ms_to_frames(self.delay_ms, self.rate) as f32;
            }
            _ => {}
        }
    }

    /// Follows the level and pan knobs, with `master` for every voice.
    pub(super) fn update_gains(&mut self, master: f32) {
        let gain = level_gain(self.level) * master;
        for (side, balance) in self.gains.iter_mut().zip(balance(self.pan)) {
            side.set(gain * balance as f32);
        }
    }

    pub(super) fn prepare(&mut self, sample_rate: f64, half: usize) {
        self.rate = sample_rate;
        self.taps.set_half(half);
        self.gate.set_rate(sample_rate);
        for gain in &mut self.gains {
            gain.set_rate(sample_rate);
            gain.snap();
        }
        self.line
            .allocate(ms_to_frames(DELAY_RANGE.1, sample_rate) + 4);
        self.delay_target = ms_to_frames(self.delay_ms, sample_rate) as f32;
        self.delay_glide = time_coef(DELAY_SMOOTHING_MS, sample_rate);
        self.reset();
    }

    pub(super) fn reset(&mut self) {
        self.taps.reset();
        self.gate.set(0.0);
        self.gate.snap();
        self.line.clear();
        self.delay = self.delay_target;
        self.tail = 0;
    }

    /// Semitones from the lead's `note` to this voice.
    pub(super) fn interval(&self, scale: &ScaleMask, note: i32) -> f64 {
        if self.semitone_mode {
            self.semitones
        } else {
            f64::from(step_note(scale, note, self.degrees) - note)
        }
    }

    /// Opens or closes the voice. One that starts from silence starts on its
    /// pitch instead of gliding to it.
    pub(super) fn sing(&mut self, sings: bool) {
        if sings && self.gate.current() == 0.0 {
            self.shift = self.target + self.detune;
        }
        self.gate.set(if sings { 1.0 } else { 0.0 });
    }

    /// Whether the voice is open, or closing.
    fn sounds(&self) -> bool {
        self.gate.current() > 0.0 || self.gate.is_ramping()
    }

    /// Whether anything the voice sang is still on its way out, `after`
    /// frames of later stages.
    pub(super) fn active(&mut self, after: usize) -> bool {
        if self.sounds() {
            self.tail = after + self.line.capacity();
        }
        self.tail > 0
    }

    /// Fits the taps to the lead's period, in frames.
    pub(super) fn set_period(&mut self, period: Option<f64>) {
        self.taps.set_period(period);
    }

    /// Pitch the voice sings over a lead at `lead`, while it is open.
    pub(super) fn pitch(&self, lead: f64) -> Option<f64> {
        (self.gate.current() > 0.0).then_some(lead + self.shift)
    }

    /// The next frame of `source` shifted and gated, and the formant warp it
    /// needs.
    #[inline]
    pub(super) fn shifted(&mut self, source: &DelayLine, frame: usize, glide: f64) -> (f32, f64) {
        let target = self.target + self.detune;
        self.shift = target + (self.shift - target) * glide;
        let pitch = ratio(self.shift);
        let sample = self.taps.taps().read(source) * self.gate.peek(frame);
        self.taps.advance(self.taps.speed(pitch));
        // The envelope moved with the pitch; put it back unless it should
        // follow, then move it by the formant shift.
        let moved = if self.keep_formants { pitch } else { 1.0 };
        (sample, moved / ratio(self.formant))
    }

    /// Delays and places a frame that left the formant stage.
    #[inline]
    pub(super) fn place(&mut self, sample: f32, frame: usize) -> [f32; CHANNELS] {
        self.line.push(sample);
        self.delay = self.delay_target + (self.delay - self.delay_target) * self.delay_glide;
        let sample = self.line.read_frac(1.0 + self.delay);
        [
            sample * self.gains[0].peek(frame),
            sample * self.gains[1].peek(frame),
        ]
    }

    /// Ends a stretch of `frames`.
    pub(super) fn advance(&mut self, frames: usize) {
        self.gate.advance(frames);
        for gain in &mut self.gains {
            gain.advance(frames);
        }
        self.tail = self.tail.saturating_sub(frames);
    }
}
