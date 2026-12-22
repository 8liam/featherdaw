//! One voice: two unison wavetable oscillators, sub and noise into a
//! driven multimode filter, an amp envelope, a free envelope and two LFOs
//! feeding the matrix.

use std::f64::consts::{FRAC_PI_4, TAU};

use super::config::*;
use super::patch::Patch;
use super::tables::{Wavetable, frame_position, mip_level};
use crate::builtin::instrument::{
    Envelope, Filter, FilterState, Noise, Slot, hz, oscillator, ratio,
};

/// The shared oscillator waves the sub uses, in `SUB_SHAPES` order.
const SUB_WAVES: [usize; 3] = [0, 1, 3];
/// Sub level relative to a full oscillator.
const SUB_GAIN: f64 = 0.8;

#[derive(Default)]
pub(super) struct Voice {
    phases: [[f64; MAX_UNISON]; OSCILLATORS],
    sub_phase: f64,
    env2: Envelope,
    amp_level: f64,
    env2_level: f64,
    lfo_phase: [f64; LFOS],
    lfo_random: [f64; LFOS],
    noise: Noise,
    noise_state: f64,
    /// Filter stage, then channel.
    filters: [[FilterState; 2]; 2],
    key: f64,
    target: f64,
    /// Semitones per frame toward the target.
    glide_step: f64,
    velocity: f64,
    random: f64,
}

/// Per-oscillator values for one control period.
#[derive(Clone, Copy, Default)]
struct OscControl {
    on: bool,
    first: usize,
    mix: f32,
    level: usize,
    steps: [f64; MAX_UNISON],
    left: [f64; MAX_UNISON],
    right: [f64; MAX_UNISON],
}

/// Where a fresh note glides from, and over how many frames.
#[derive(Clone, Copy)]
pub(super) struct Glide {
    pub from: Option<f64>,
    pub frames: f64,
}

impl Voice {
    /// A fresh note, gliding when `glide` gives a start key.
    pub(super) fn start(
        &mut self,
        patch: &Patch,
        key: f64,
        velocity: f64,
        glide: Glide,
        free_lfo: [f64; LFOS],
        seed: &mut Noise,
    ) {
        self.key = key;
        self.target = key;
        self.glide_to(key, glide.from, glide.frames);
        self.velocity = velocity;
        self.random = seed.next();
        for (osc, phases) in patch.oscs.iter().zip(&mut self.phases) {
            for phase in phases.iter_mut() {
                *phase = if osc.random_phase {
                    seed.next() * 0.5 + 0.5
                } else {
                    0.0
                };
            }
        }
        self.sub_phase = 0.0;
        for index in 0..LFOS {
            self.lfo_phase[index] = if patch.lfos[index].retrigger {
                0.0
            } else {
                free_lfo[index]
            };
            self.lfo_random[index] = seed.next();
        }
        self.noise = Noise::seeded(seed.next().to_bits() as u32);
        self.env2.trigger();
    }

    /// A new note in a mono voice that keeps its phases. `retrigger` restarts
    /// the envelopes and retriggered LFOs.
    pub(super) fn retarget(
        &mut self,
        patch: &Patch,
        key: f64,
        velocity: f64,
        glide_frames: f64,
        retrigger: bool,
    ) {
        let from = self.key;
        self.glide_to(key, Some(from), glide_frames);
        self.velocity = velocity;
        if retrigger {
            self.env2.trigger();
            for index in 0..LFOS {
                if patch.lfos[index].retrigger {
                    self.lfo_phase[index] = 0.0;
                }
            }
        }
    }

    fn glide_to(&mut self, key: f64, from: Option<f64>, frames: f64) {
        self.target = key;
        match from {
            Some(from) if frames >= 1.0 => {
                self.key = from;
                self.glide_step = (key - from).abs() / frames;
            }
            _ => {
                self.key = key;
                self.glide_step = 0.0;
            }
        }
    }
}

fn lfo_value(shape: usize, phase: f64, held: f64) -> f64 {
    match shape {
        LFO_SINE => (phase * TAU).sin(),
        LFO_TRIANGLE => 1.0 - 4.0 * (phase - 0.5).abs(),
        LFO_SAW => 2.0 * phase - 1.0,
        LFO_SQUARE => {
            if phase < 0.5 {
                1.0
            } else {
                -1.0
            }
        }
        _ => held,
    }
}

/// Constant-power left and right gains for a pan from -1 to 1.
fn pan_gains(pan: f64) -> (f64, f64) {
    let angle = (pan.clamp(-1.0, 1.0) + 1.0) * FRAC_PI_4;
    let (sin, cos) = angle.sin_cos();
    (cos, sin)
}

/// Adds one voice to `left` and `right`.
pub(super) fn render(
    slot: &mut Slot<Voice>,
    patch: &Patch,
    tables: &[Wavetable; TABLE_COUNT],
    bend: f64,
    left: &mut [f32],
    right: &mut [f32],
) {
    if slot.amp.released() {
        slot.data.env2.release();
    }
    let len = left.len();
    let mut start = 0;
    while start < len && slot.amp.active() {
        let end = (start + CONTROL_FRAMES).min(len);
        let voice = &mut slot.data;
        let frames = end - start;

        // Glide.
        if voice.key != voice.target {
            let step = voice.glide_step * frames as f64;
            voice.key = if voice.key < voice.target {
                (voice.key + step).min(voice.target)
            } else {
                (voice.key - step).max(voice.target)
            };
        }

        // Matrix sources and destinations.
        let mut lfo = [0.0; LFOS];
        for index in 0..LFOS {
            let settings = patch.lfos[index];
            lfo[index] = lfo_value(
                settings.shape,
                voice.lfo_phase[index],
                voice.lfo_random[index],
            );
            let phase = voice.lfo_phase[index] + settings.step * frames as f64;
            if phase >= 1.0 {
                voice.lfo_random[index] = voice.noise.next();
            }
            voice.lfo_phase[index] = phase.fract();
        }
        let mut sources = [0.0; MOD_SOURCES.len()];
        sources[SOURCE_ENV_1] = voice.amp_level;
        sources[SOURCE_ENV_2] = voice.env2_level;
        sources[SOURCE_LFO_1] = lfo[0];
        sources[SOURCE_LFO_2] = lfo[1];
        sources[SOURCE_VELOCITY] = voice.velocity;
        sources[SOURCE_KEY] = (voice.key - KEY_PIVOT) / KEY_SPAN;
        sources[SOURCE_RANDOM] = voice.random;
        let mut mods = [0.0; DEST_COUNT];
        for route in patch.routes() {
            if let (Some(&value), Some(slot)) =
                (sources.get(route.source), mods.get_mut(route.dest))
            {
                *slot += value * route.amount;
            }
        }

        // Oscillators.
        let pitch =
            voice.key + bend + slot.expression.bend() + mods[DEST_PITCH] * MOD_PITCH_SEMITONES;
        let mut oscs = [OscControl::default(); OSCILLATORS];
        for (index, (settings, control)) in patch.oscs.iter().zip(&mut oscs).enumerate() {
            if !settings.on {
                continue;
            }
            let level = (settings.level + mods[DEST_OSC_LEVEL[index]]).clamp(0.0, 1.0);
            if level <= 0.0 {
                continue;
            }
            let semitones =
                pitch + settings.transpose + mods[DEST_OSC_PITCH[index]] * MOD_PITCH_SEMITONES;
            let step = hz(semitones) / patch.rate;
            let detune = (settings.detune + mods[DEST_DETUNE[index]] * MOD_DETUNE_CENTS)
                .clamp(0.0, MOD_DETUNE_CENTS);
            let count = settings.unison;
            let gain = level / (count as f64).powf(UNISON_LEVEL_EXPONENT);
            let mut fastest: f64 = 0.0;
            for copy in 0..count {
                let offset = if count > 1 {
                    copy as f64 / (count - 1) as f64 * 2.0 - 1.0
                } else {
                    0.0
                };
                let copy_step =
                    (step * ratio(offset * detune * 0.5 / 100.0)).min(MAX_HARMONIC_STEP);
                fastest = fastest.max(copy_step);
                control.steps[copy] = copy_step;
                let (l, r) = pan_gains(settings.pan + offset * settings.spread + mods[DEST_PAN]);
                control.left[copy] = l * gain;
                control.right[copy] = r * gain;
            }
            let (first, mix) = frame_position(settings.position + mods[DEST_POSITION[index]]);
            *control = OscControl {
                on: true,
                first,
                mix,
                level: mip_level(fastest),
                ..*control
            };
        }
        let sub_level = (patch.sub_level + mods[DEST_SUB]).clamp(0.0, 1.0) * SUB_GAIN;
        let sub_step = (hz(pitch - 12.0 * patch.sub_octaves) / patch.rate).min(MAX_HARMONIC_STEP);
        let sub_wave = SUB_WAVES[patch.sub_shape.min(SUB_WAVES.len() - 1)];
        let noise_level = (patch.noise_level + mods[DEST_NOISE]).clamp(0.0, 1.0);
        let noise_coef = NOISE_DARKEST + (1.0 - NOISE_DARKEST) * patch.noise_color.powi(2);

        // Filter and amp.
        let semitones = (voice.key - KEY_PIVOT) * patch.key_track
            + voice.env2_level * patch.env_amount
            + slot.expression.brightness()
            + mods[DEST_CUTOFF] * MOD_CUTOFF_SEMITONES;
        let cutoff = (patch.cutoff * ratio(semitones)).clamp(CUTOFF_RANGE.0, CUTOFF_RANGE.1);
        let resonance = (patch.resonance + mods[DEST_RESONANCE]).clamp(0.0, 1.0);
        let damping = 2.0 - (2.0 - MIN_DAMPING) * resonance;
        let first_stage = Filter::new(cutoff, damping, patch.rate);
        let second_stage = Filter::new(cutoff, SECOND_STAGE_DAMPING, patch.rate);
        let drive = (patch.drive + mods[DEST_DRIVE]).clamp(0.0, 1.0);
        let drive_gain = 1.0 + (MAX_DRIVE - 1.0) * drive;
        let drive_makeup = 1.0 / drive_gain.sqrt();
        let velocity_gain = 1.0 - patch.velocity * (1.0 - voice.velocity);
        let amp_gain = (1.0 + mods[DEST_AMP]).max(0.0) * velocity_gain * VOICE_GAIN;
        let mode = patch.filter_mode;

        for frame in start..end {
            let (mut l, mut r) = (0.0, 0.0);
            for (control, (settings, phases)) in
                oscs.iter().zip(patch.oscs.iter().zip(&mut voice.phases))
            {
                if !control.on {
                    continue;
                }
                let table = &tables[settings.table];
                for copy in 0..settings.unison {
                    let phase = &mut phases[copy];
                    let value =
                        f64::from(table.read(control.first, control.mix, control.level, *phase));
                    l += value * control.left[copy];
                    r += value * control.right[copy];
                    *phase += control.steps[copy];
                    if *phase >= 1.0 {
                        *phase -= 1.0;
                    }
                }
            }
            if sub_level > 0.0 {
                let value =
                    oscillator(sub_wave, voice.sub_phase, sub_step, &mut voice.noise) * sub_level;
                l += value;
                r += value;
                voice.sub_phase = (voice.sub_phase + sub_step).fract();
            }
            if noise_level > 0.0 {
                voice.noise_state += noise_coef * (voice.noise.next() - voice.noise_state);
                l += voice.noise_state * noise_level;
                r += voice.noise_state * noise_level;
            }
            if drive > 0.0 {
                let shape = |x: f64| x + drive * ((drive_gain * x).tanh() * drive_makeup - x);
                l = shape(l);
                r = shape(r);
            }
            let [stage_one, stage_two] = &mut voice.filters;
            let mut out = [l, r];
            for (sample, (one, two)) in out.iter_mut().zip(stage_one.iter_mut().zip(stage_two)) {
                *sample = one.next(*sample, first_stage, mode);
                one.flush(FLUSH);
                if patch.filter_24 {
                    *sample = two.next(*sample, second_stage, mode);
                    two.flush(FLUSH);
                }
            }
            voice.amp_level = slot.amp.next(patch.amp);
            voice.env2_level = voice.env2.next(patch.env2);
            let gain = voice.amp_level * amp_gain * slot.expression.next_gain();
            left[frame] += (out[0] * gain) as f32;
            right[frame] += (out[1] * gain) as f32;
        }
        if voice.noise_state.abs() < FLUSH {
            voice.noise_state = 0.0;
        }
        start = end;
    }
}
