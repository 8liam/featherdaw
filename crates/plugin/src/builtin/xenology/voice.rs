//! One voice: up to four partials, each a whole synth voice with its own
//! oscillator, pitch envelope, filter and filter envelope, amp envelope and
//! two LFOs, paired 1-2 and 3-4 through ring, cross FM or sync.

use std::f64::consts::{FRAC_PI_4, PI, TAU};

use super::config::*;
use super::osc::{Osc, OscFrame};
use super::params::*;
use super::waves::WaveBank;
use crate::NoteEvent;
use crate::builtin::dsp::{note_index, synced_rate};
use crate::builtin::instrument::{
    Adsr, Envelope, Filter, FilterState, Noise, VoiceExpression, hz, ratio,
};

/// SVF modes of the shared state-variable filter.
const SVF_LOW: usize = 0;
const SVF_HIGH: usize = 1;
const SVF_BAND: usize = 2;
/// Ladder output makeup per unit of feedback.
const LADDER_MAKEUP: f64 = 0.3;
const CENTS_PER_SEMITONE: f64 = 100.0;
const KEY_SPAN: f64 = 60.0;
const MS_PER_SECOND: f64 = 1_000.0;

/// One LFO's settings for the segment.
#[derive(Clone, Copy, Default)]
struct LfoPatch {
    shape: usize,
    /// Cycles per control tick.
    step: f64,
    /// Fade-in progress per control tick, 0 for none.
    fade: f64,
    pitch: f64,
    filter: f64,
    amp: f64,
    pan: f64,
}

/// One partial's settings for the segment.
#[derive(Clone, Copy)]
struct PartialPatch {
    on: bool,
    wave: usize,
    wave_mod: f64,
    level: f64,
    pan: f64,
    tune: f64,
    keys: (f64, f64),
    velocities: (f64, f64),
    vel_sens: f64,
    pitch_depth: f64,
    pitch_env: Adsr,
    filter: usize,
    cutoff: f64,
    resonance: f64,
    key_follow: f64,
    filter_depth: f64,
    filter_env: Adsr,
    amp_env: Adsr,
    lfos: [LfoPatch; LFOS],
}

#[derive(Clone, Copy, Default)]
struct ModRow {
    source: usize,
    target: usize,
    dest: usize,
    amount: f64,
}

/// Everything the voices read, worked out once per segment.
pub(super) struct Tone {
    partials: [PartialPatch; PARTIALS],
    structures: [(usize, f64); 2],
    mods: [ModRow; MOD_SLOTS],
    macros: [f64; MACROS],
    analog: f64,
    rate: f64,
    bend: f64,
}

impl Tone {
    pub(super) fn new(params: &[f64; PARAM_COUNT], rate: f64, tempo: f64, bend: f64) -> Self {
        let control = rate / CONTROL_FRAMES as f64;
        let partials = std::array::from_fn(|index| {
            let at = |offset: usize| params[partial(index, offset)];
            let adsr = |first: usize| {
                Adsr::new(
                    [at(first), at(first + 1), at(first + 2), at(first + 3)],
                    rate,
                )
            };
            let control_adsr = |first: usize| {
                Adsr::new(
                    [at(first), at(first + 1), at(first + 2), at(first + 3)],
                    control,
                )
            };
            let lfos = P_LFO.map(|first| {
                let field = |offset: usize| at(first + offset);
                let hertz = synced_rate(note_index(field(LFO_SYNC)), tempo, field(LFO_RATE));
                let fade_ticks = field(LFO_FADE) / MS_PER_SECOND * control;
                LfoPatch {
                    shape: field(LFO_SHAPE) as usize,
                    step: hertz / control,
                    fade: if fade_ticks >= 1.0 {
                        fade_ticks.recip()
                    } else {
                        0.0
                    },
                    pitch: field(LFO_PITCH),
                    filter: field(LFO_FILTER) * LFO_FILTER_OCTAVES,
                    amp: field(LFO_AMP),
                    pan: field(LFO_PAN),
                }
            });
            PartialPatch {
                on: at(P_ON) > 0.5,
                wave: at(P_WAVE) as usize,
                wave_mod: at(P_WAVE_MOD),
                level: at(P_LEVEL),
                pan: at(P_PAN),
                tune: at(P_COARSE) + at(P_FINE) / CENTS_PER_SEMITONE,
                keys: (at(P_KEY_LOW), at(P_KEY_HIGH)),
                velocities: (at(P_VEL_LOW), at(P_VEL_HIGH)),
                vel_sens: at(P_VEL_SENS),
                pitch_depth: at(P_PITCH_DEPTH),
                pitch_env: Adsr::new(
                    [
                        at(P_PITCH_ENV),
                        at(P_PITCH_ENV + 1),
                        0.0,
                        at(P_PITCH_ENV + 2),
                    ],
                    control,
                ),
                filter: at(P_FILTER_TYPE) as usize,
                cutoff: at(P_CUTOFF),
                resonance: at(P_RESONANCE),
                key_follow: at(P_KEY_FOLLOW),
                filter_depth: at(P_FILTER_ENV),
                filter_env: control_adsr(P_FILTER_ADSR),
                amp_env: adsr(P_AMP_ADSR),
                lfos,
            }
        });
        let structures = STRUCTURE.map(|first| (params[first] as usize, params[first + 1]));
        let mods = std::array::from_fn(|slot| {
            let field = |offset: usize| params[MOD + slot * MOD_STRIDE + offset];
            ModRow {
                source: field(MOD_SOURCE) as usize,
                target: field(MOD_TARGET) as usize,
                dest: field(MOD_DEST) as usize,
                amount: field(MOD_AMOUNT),
            }
        });
        Self {
            partials,
            structures,
            mods,
            macros: std::array::from_fn(|index| params[MACRO + index]),
            analog: params[ANALOG_FEEL],
            rate,
            bend,
        }
    }

    /// Whether partial `index` sounds for this key and velocity (1 to 127).
    fn plays(&self, index: usize, key: f64, velocity: f64) -> bool {
        let patch = &self.partials[index];
        patch.on
            && (patch.keys.0..=patch.keys.1).contains(&key)
            && (patch.velocities.0..=patch.velocities.1).contains(&velocity)
    }

    /// Whether any partial sounds for this key and velocity.
    pub(super) fn plays_any(&self, key: f64, velocity: f64) -> bool {
        (0..PARTIALS).any(|index| self.plays(index, key, velocity))
    }

    /// The pair structure partial `index` takes part in, and whether it is
    /// the pair's first (master) partial.
    fn structure(&self, index: usize) -> ((usize, f64), bool) {
        (self.structures[index / 2], index.is_multiple_of(2))
    }
}

/// Filter coefficients, refreshed at control rate.
#[derive(Clone, Copy)]
struct FilterCoeffs {
    kind: usize,
    svf: Filter,
    damping: f64,
    boost: f64,
    ladder: f64,
    feedback: f64,
}

impl FilterCoeffs {
    fn new(kind: usize, cutoff: f64, resonance: f64, rate: f64) -> Self {
        let resonance = resonance.clamp(0.0, 1.0);
        let cutoff = cutoff.clamp(MIN_CUTOFF, rate * MAX_CUTOFF_RATIO);
        let damping = SVF_DAMPING.0 + (SVF_DAMPING.1 - SVF_DAMPING.0) * resonance;
        let ladder = if kind == FILTER_LADDER {
            let g = (PI * cutoff / rate).tan();
            g / (1.0 + g)
        } else {
            0.0
        };
        Self {
            kind,
            svf: Filter::new(cutoff, damping, rate),
            damping,
            boost: PEAK_BOOST.0 + PEAK_BOOST.1 * resonance,
            ladder,
            feedback: resonance * LADDER_MAX_FEEDBACK,
        }
    }
}

impl Default for FilterCoeffs {
    fn default() -> Self {
        Self::new(
            FILTER_OFF,
            MIN_CUTOFF,
            0.0,
            crate::builtin::instrument::DEFAULT_RATE,
        )
    }
}

#[derive(Clone, Copy, Default)]
struct FilterRun {
    svf: FilterState,
    ladder: [f64; 4],
}

impl FilterRun {
    fn next(&mut self, input: f64, coeffs: &FilterCoeffs) -> f64 {
        let output = match coeffs.kind {
            FILTER_LOW => self.svf.next(input, coeffs.svf, SVF_LOW),
            FILTER_HIGH => self.svf.next(input, coeffs.svf, SVF_HIGH),
            FILTER_BAND => self.svf.next(input, coeffs.svf, SVF_BAND) * coeffs.damping,
            FILTER_PEAK => {
                input + coeffs.boost * coeffs.damping * self.svf.next(input, coeffs.svf, SVF_BAND)
            }
            FILTER_LADDER => {
                let mut signal = (input - coeffs.feedback * self.ladder[3]).tanh();
                for state in &mut self.ladder {
                    let v = (signal - *state) * coeffs.ladder;
                    let out = v + *state;
                    *state = out + v;
                    signal = out;
                }
                signal * (1.0 + LADDER_MAKEUP * coeffs.feedback)
            }
            _ => input,
        };
        self.svf.flush(FLUSH);
        for state in &mut self.ladder {
            if state.abs() < FLUSH {
                *state = 0.0;
            }
        }
        output
    }
}

#[derive(Clone, Copy)]
struct LfoRun {
    phase: f64,
    fade: f64,
    held: f64,
    noise: Noise,
}

impl LfoRun {
    fn new(seed: u32) -> Self {
        Self {
            phase: 0.0,
            fade: 0.0,
            held: 0.0,
            noise: Noise::seeded(seed),
        }
    }

    fn start(&mut self, patch: &LfoPatch) {
        self.phase = 0.0;
        self.fade = if patch.fade > 0.0 { 0.0 } else { 1.0 };
        self.held = self.noise.next();
    }

    /// The value now, -1 to 1 and faded in, then one control tick on.
    fn tick(&mut self, patch: &LfoPatch) -> f64 {
        let phase = self.phase;
        let value = match patch.shape {
            0 => (phase * TAU).sin(),
            1 => 1.0 - 4.0 * (phase - 0.5).abs(),
            2 => 2.0 * phase - 1.0,
            3 => {
                if phase < 0.5 {
                    1.0
                } else {
                    -1.0
                }
            }
            _ => self.held,
        } * self.fade;
        self.phase += patch.step;
        if self.phase >= 1.0 {
            self.phase = self.phase.fract();
            self.held = self.noise.next();
        }
        self.fade = (self.fade + patch.fade).min(1.0);
        value
    }
}

#[derive(Clone, Copy)]
struct PartialRun {
    /// Sounds: in range and its amp envelope still open.
    active: bool,
    /// Its oscillator runs, for its own sound or its pair's structure.
    running: bool,
    osc: Osc,
    frame: OscFrame,
    amp: Envelope,
    filter_env: Envelope,
    pitch_env: Envelope,
    lfos: [LfoRun; LFOS],
    filter: FilterRun,
    coeffs: FilterCoeffs,
    gain: [f64; 2],
    gain_step: [f64; 2],
    velocity_gain: f64,
}

impl PartialRun {
    fn new(seed: u32) -> Self {
        Self {
            active: false,
            running: false,
            osc: Osc::new(seed),
            frame: OscFrame::default(),
            amp: Envelope::default(),
            filter_env: Envelope::default(),
            pitch_env: Envelope::default(),
            lfos: [
                LfoRun::new(seed.wrapping_add(1)),
                LfoRun::new(seed.wrapping_add(2)),
            ],
            filter: FilterRun::default(),
            coeffs: FilterCoeffs::default(),
            gain: [0.0; 2],
            gain_step: [0.0; 2],
            velocity_gain: 1.0,
        }
    }
}

pub(super) struct Voice {
    pub(super) note: Option<NoteEvent>,
    pub(super) age: u64,
    key: f64,
    glide_from: f64,
    glide_to: f64,
    glide_pos: f64,
    glide_len: f64,
    velocity: f64,
    detune: f64,
    pan: f64,
    /// Only the bend is followed.
    pub(super) expression: VoiceExpression,
    drift: [f64; PARTIALS],
    drift_step: [f64; PARTIALS],
    offset: [f64; PARTIALS],
    partials: [PartialRun; PARTIALS],
    countdown: usize,
}

impl Voice {
    pub(super) fn new(seed: u32) -> Self {
        Self {
            note: None,
            age: 0,
            key: 0.0,
            glide_from: 0.0,
            glide_to: 0.0,
            glide_pos: 0.0,
            glide_len: 0.0,
            velocity: 0.0,
            detune: 0.0,
            pan: 0.0,
            expression: VoiceExpression::default(),
            drift: [0.0; PARTIALS],
            drift_step: [0.0; PARTIALS],
            offset: [0.0; PARTIALS],
            partials: std::array::from_fn(|index| {
                PartialRun::new(seed.wrapping_mul(31).wrapping_add(index as u32 * 7))
            }),
            countdown: 0,
        }
    }

    /// Whether any partial still sounds.
    pub(super) fn active(&self) -> bool {
        self.partials.iter().any(|partial| partial.active)
    }

    /// Whether every sounding partial is releasing.
    pub(super) fn released(&self) -> bool {
        self.partials
            .iter()
            .filter(|partial| partial.active)
            .all(|partial| partial.amp.released())
    }

    /// The key the voice sounds now, before tuning.
    pub(super) fn key(&self) -> f64 {
        self.key
    }

    /// Starts `note` from `from` (the key to glide from, if any). With
    /// `legato`, a sounding voice keeps its phases and envelopes running.
    #[allow(clippy::too_many_arguments, reason = "one call site, all distinct")]
    pub(super) fn start(
        &mut self,
        tone: &Tone,
        note: NoteEvent,
        from: Option<f64>,
        glide_frames: f64,
        detune: f64,
        pan: f64,
        noise: &mut Noise,
    ) {
        let key = f64::from(note.key);
        let velocity = f64::from(note.velocity.clamp(0.0, 1.0));
        let velocity_127 = (velocity * 127.0).round().max(1.0);
        let sounding = self.active();
        self.note = Some(note);
        self.expression = VoiceExpression::default();
        self.velocity = velocity;
        self.detune = detune;
        self.pan = pan;
        // Zones go by the key; the voice sounds at the key plus its fine pitch.
        let pitch = note.pitch();
        match from {
            Some(from) if glide_frames >= 1.0 => self.glide(from, pitch, glide_frames),
            _ => self.jump(pitch),
        }
        for index in 0..PARTIALS {
            self.drift[index] = 0.5 + 0.5 * noise.next();
            let (low, high) = DRIFT_RATE_HZ;
            let hertz = low + (high - low) * (0.5 + 0.5 * noise.next());
            self.drift_step[index] = hertz * CONTROL_FRAMES as f64 / tone.rate;
            self.offset[index] = noise.next();
        }
        for (index, run) in self.partials.iter_mut().enumerate() {
            let patch = &tone.partials[index];
            let plays = tone.plays(index, key, velocity_127);
            let ((kind, _), _) = tone.structure(index);
            let partner = index ^ 1;
            let needed = kind != 0 && patch.on && tone.plays(partner, key, velocity_127);
            let was_running = run.running;
            run.running = plays || needed || (sounding && run.active);
            if !(plays || needed) {
                run.amp.release();
                continue;
            }
            if !(sounding && was_running) {
                run.osc.start(patch.wave);
                run.filter = FilterRun::default();
                run.gain = [0.0; 2];
            }
            run.velocity_gain = 1.0 - patch.vel_sens + patch.vel_sens * velocity;
            if plays {
                run.active = true;
                run.amp.trigger();
                run.filter_env.trigger();
                run.pitch_env.trigger();
                for (lfo, lfo_patch) in run.lfos.iter_mut().zip(&patch.lfos) {
                    lfo.start(lfo_patch);
                }
            } else {
                run.amp.release();
            }
        }
        self.countdown = 0;
    }

    /// Moves to `key` over `frames` without retriggering.
    pub(super) fn glide_to(&mut self, key: f64, frames: f64, note: NoteEvent) {
        self.note = Some(note);
        self.expression = VoiceExpression::default();
        if frames >= 1.0 {
            self.glide(self.key, key, frames);
        } else {
            self.jump(key);
        }
    }

    fn glide(&mut self, from: f64, to: f64, frames: f64) {
        self.key = from;
        self.glide_from = from;
        self.glide_to = to;
        self.glide_pos = 0.0;
        self.glide_len = frames;
    }

    fn jump(&mut self, key: f64) {
        self.key = key;
        self.glide_to = key;
        self.glide_len = 0.0;
    }

    pub(super) fn release(&mut self) {
        for run in &mut self.partials {
            run.amp.release();
            run.filter_env.release();
            run.pitch_env.release();
        }
    }

    /// Cuts the voice off at once.
    pub(super) fn stop(&mut self) {
        for run in &mut self.partials {
            run.active = false;
            run.running = false;
            run.amp = Envelope::default();
        }
        self.note = None;
    }

    /// The matrix offsets of partial `index`, by destination.
    fn mods(&self, tone: &Tone, index: usize) -> [f64; MOD_DESTS] {
        let mut offsets = [0.0; MOD_DESTS];
        for row in &tone.mods {
            if row.target != 0 && row.target != index + 1 {
                continue;
            }
            let value = match row.source {
                SOURCE_VELOCITY => self.velocity,
                SOURCE_KEY => ((self.key - KEY_FOLLOW_PIVOT) / KEY_SPAN).clamp(-1.0, 1.0),
                source if (SOURCE_FIRST_MACRO..SOURCE_FIRST_MACRO + MACROS).contains(&source) => {
                    tone.macros[source - SOURCE_FIRST_MACRO]
                }
                _ => continue,
            };
            if let Some(slot) = offsets.get_mut(row.dest) {
                *slot += value * row.amount;
            }
        }
        offsets
    }

    /// Refreshes pitch, filter, LFOs and gains, once per control tick.
    fn control(&mut self, tone: &Tone) {
        if self.glide_pos < self.glide_len {
            self.glide_pos += CONTROL_FRAMES as f64;
            let at = (self.glide_pos / self.glide_len).min(1.0);
            self.key = self.glide_from + (self.glide_to - self.glide_from) * at;
        }
        let rate = tone.rate;
        for index in 0..PARTIALS {
            if !self.partials[index].running {
                continue;
            }
            let mods = self.mods(tone, index);
            let patch = &tone.partials[index];
            self.drift[index] = (self.drift[index] + self.drift_step[index]).fract();
            let wobble = (self.drift[index] * TAU).sin();
            let analog_cents =
                tone.analog * (DRIFT_CENTS * wobble + STATIC_DETUNE_CENTS * self.offset[index]);
            let ((kind, amount), master) = tone.structure(index);
            let run = &mut self.partials[index];
            let pitch_env = run.pitch_env.next(patch.pitch_env);
            let filter_env = run.filter_env.next(patch.filter_env);
            let mut lfo = [0.0; 4];
            for (state, lfo_patch) in run.lfos.iter_mut().zip(&patch.lfos) {
                let value = state.tick(lfo_patch);
                lfo[0] += value * lfo_patch.pitch;
                lfo[1] += value * lfo_patch.filter;
                lfo[2] += lfo_patch.amp * (0.5 + 0.5 * value);
                lfo[3] += value * lfo_patch.pan;
            }
            let sync_sweep = if kind == STRUCTURE_SYNC && !master {
                amount * SYNC_SWEEP
            } else {
                0.0
            };
            let semitones = self.key
                + patch.tune
                + self.detune
                + tone.bend
                + self.expression.bend()
                + pitch_env * patch.pitch_depth
                + lfo[0]
                + mods[DEST_PITCH] * MOD_PITCH_RANGE
                + analog_cents / CENTS_PER_SEMITONE
                + sync_sweep;
            let wave_mod = patch.wave_mod + mods[DEST_WAVE_MOD];
            run.frame = OscFrame::new(patch.wave, hz(semitones) / rate, wave_mod, rate);
            let octaves = patch.key_follow * (self.key - KEY_FOLLOW_PIVOT) / 12.0
                + (patch.filter_depth + mods[DEST_FILTER_ENV]) * FILTER_ENV_OCTAVES * filter_env
                + lfo[1]
                + mods[DEST_CUTOFF] * MOD_CUTOFF_OCTAVES
                + tone.analog * DRIFT_OCTAVES * wobble;
            let cutoff = patch.cutoff * ratio(12.0 * octaves);
            let resonance = patch.resonance + mods[DEST_RESONANCE];
            run.coeffs = FilterCoeffs::new(patch.filter, cutoff, resonance, rate);
            let level = (patch.level + mods[DEST_LEVEL]).clamp(0.0, 1.0);
            let tremolo = (1.0 - lfo[2]).clamp(0.0, 1.0);
            let gain = level * run.velocity_gain * tremolo * PARTIAL_GAIN;
            let pan = (patch.pan + self.pan + lfo[3] + mods[DEST_PAN]).clamp(-1.0, 1.0);
            let angle = (pan + 1.0) * FRAC_PI_4;
            let target = [angle.cos() * gain, angle.sin() * gain];
            for channel in 0..2 {
                run.gain_step[channel] =
                    (target[channel] - run.gain[channel]) / CONTROL_FRAMES as f64;
            }
        }
    }

    /// Adds `left.len()` frames of the voice into `left` and `right`.
    pub(super) fn render(
        &mut self,
        tone: &Tone,
        bank: &WaveBank,
        left: &mut [f32],
        right: &mut [f32],
    ) {
        for (left, right) in left.iter_mut().zip(right.iter_mut()) {
            if self.countdown == 0 {
                self.control(tone);
                self.countdown = CONTROL_FRAMES;
            }
            self.countdown -= 1;
            let mut raw = [0.0; PARTIALS];
            for (pair, &(kind, amount)) in tone.structures.iter().enumerate() {
                let (first, second) = (pair * 2, pair * 2 + 1);
                let mut wrapped = false;
                if self.partials[first].running {
                    let run = &mut self.partials[first];
                    (raw[first], wrapped) = run.osc.next(&run.frame, 0.0, bank);
                }
                if self.partials[second].running {
                    let master = raw[first];
                    let run = &mut self.partials[second];
                    if kind == STRUCTURE_SYNC && wrapped {
                        run.osc.sync();
                    }
                    let offset = if kind == STRUCTURE_FM {
                        amount * FM_INDEX * master
                    } else {
                        0.0
                    };
                    let (sample, _) = run.osc.next(&run.frame, offset, bank);
                    raw[second] = if kind == STRUCTURE_RING {
                        sample + (sample * master - sample) * amount
                    } else {
                        sample
                    };
                }
            }
            let (mut out_left, mut out_right) = (0.0, 0.0);
            for (index, run) in self.partials.iter_mut().enumerate() {
                if !run.active {
                    continue;
                }
                let amp = run.amp.next(tone.partials[index].amp_env);
                if !run.amp.active() {
                    run.active = false;
                    run.running = false;
                    continue;
                }
                let filtered = run.filter.next(raw[index], &run.coeffs) * amp;
                out_left += filtered * run.gain[0];
                out_right += filtered * run.gain[1];
                run.gain[0] += run.gain_step[0];
                run.gain[1] += run.gain_step[1];
            }
            // A master kept running only for its pair stops with its partner.
            for pair in 0..2 {
                let (first, second) = (pair * 2, pair * 2 + 1);
                if !self.partials[first].active && !self.partials[second].active {
                    self.partials[first].running = false;
                    self.partials[second].running = false;
                }
            }
            *left += out_left as f32;
            *right += out_right as f32;
        }
        if !self.active() {
            self.note = None;
        }
    }
}
