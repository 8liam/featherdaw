//! One voice: two unison wavetable oscillators with phase warps, sub and
//! noise into two driven multimode filters, an amp envelope, two free
//! envelopes and two LFOs feeding the matrix.

use std::f64::consts::{FRAC_PI_4, TAU};

use super::config::*;
use super::filter::{FilterMods, Memory, VoiceFilter};
use super::patch::Patch;
use super::tables::{TableSet, mip_level};
use super::warp::{Warp, fastest_step};
use crate::builtin::instrument::{Envelope, Noise, Slot, hz, oscillator, ratio};
use crate::config::CHANNELS;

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
    env3: Envelope,
    env3_level: f64,
    /// Last sample of each oscillator, unison copies averaged, for FM.
    last: [f64; OSCILLATORS],
    /// DC of the warped oscillators, left and right.
    dc: [f64; CHANNELS],
    lfo_phase: [f64; LFOS],
    lfo_random: [f64; LFOS],
    noise: Noise,
    noise_state: f64,
    filters: [Memory; FILTERS],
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
    warp: Warp,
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
        self.env3.trigger();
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
            self.env3.trigger();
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

/// Adds one sample of an oscillator's unison copies to `out` and moves
/// their phases on. `sample` reads the cycle at a phase and a step.
#[inline(always)]
fn add_copies(
    control: &OscControl,
    phases: &mut [f64; MAX_UNISON],
    unison: usize,
    [left, right]: [&mut f64; CHANNELS],
    mut sample: impl FnMut(f64, f64) -> f64,
) {
    for copy in 0..unison.min(MAX_UNISON) {
        let phase = &mut phases[copy];
        let step = control.steps[copy];
        let value = sample(*phase, step);
        *left += value * control.left[copy];
        *right += value * control.right[copy];
        *phase += step;
        if *phase >= 1.0 {
            *phase -= 1.0;
        }
    }
}

/// Adds one voice to `left` and `right`.
pub(super) fn render(
    slot: &mut Slot<Voice>,
    patch: &Patch,
    tables: &TableSet,
    bend: f64,
    left: &mut [f32],
    right: &mut [f32],
) {
    if slot.amp.released() {
        slot.data.env2.release();
        slot.data.env3.release();
    }
    let dc_coef = TAU * WARP_DC_HZ / patch.rate;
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
        sources[SOURCE_ENV_3] = voice.env3_level;
        let mut mods = [0.0; DEST_COUNT];
        for route in patch.routes() {
            if let (Some(&value), Some(slot)) =
                (sources.get(route.source), mods.get_mut(route.dest))
            {
                *slot += value * route.amount;
            }
        }

        // Oscillators.
        let pitch = voice.key + bend + mods[DEST_PITCH] * MOD_PITCH_SEMITONES;
        let steps: [f64; OSCILLATORS] = std::array::from_fn(|index| {
            let semitones = pitch
                + patch.oscs[index].transpose
                + mods[DEST_OSC_PITCH[index]] * MOD_PITCH_SEMITONES;
            hz(semitones) / patch.rate
        });
        let sources = std::array::from_fn::<_, OSCILLATORS, _>(|index| {
            let osc = &patch.oscs[index];
            tables.get(index, osc.table, osc.imported)
        });
        let mut oscs = [OscControl::default(); OSCILLATORS];
        for (index, (settings, control)) in patch.oscs.iter().zip(&mut oscs).enumerate() {
            let level = if settings.on {
                (settings.level + mods[DEST_OSC_LEVEL[index]]).clamp(0.0, 1.0)
            } else {
                0.0
            };
            // A silent oscillator still runs while the other's FM reads it.
            if level <= 0.0 && !settings.modulates {
                continue;
            }
            let step = steps[index];
            let detune = (settings.detune + mods[DEST_DETUNE[index]] * MOD_DETUNE_CENTS)
                .clamp(0.0, MOD_DETUNE_CENTS);
            let count = settings.unison;
            // The middle copy, or the middle two, stay at full level.
            let weight = |copy: usize| {
                if (2 * copy).abs_diff(count - 1) <= 1 {
                    1.0
                } else {
                    settings.blend
                }
            };
            let power: f64 = (0..count).map(|copy| weight(copy).powi(2)).sum();
            let gain = level / power.powf(UNISON_LEVEL_EXPONENT);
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
                control.left[copy] = l * gain * weight(copy);
                control.right[copy] = r * gain * weight(copy);
            }
            let table = sources[index];
            let (first, mix) = table.frame_position(settings.position + mods[DEST_POSITION[index]]);
            let amount = (settings.warp + mods[DEST_WARP[index]]).clamp(0.0, 1.0);
            let other_step = steps[OSCILLATORS - 1 - index];
            let level = mip_level(fastest_step(
                settings.warp_mode,
                amount,
                fastest,
                other_step,
            ));
            *control = OscControl {
                on: true,
                first,
                mix,
                level,
                warp: Warp::new(settings.warp_mode, amount, fastest, other_step, |phase| {
                    f64::from(table.read(first, mix, level, phase))
                }),
                ..*control
            };
        }
        let sub_level = (patch.sub_level + mods[DEST_SUB]).clamp(0.0, 1.0) * SUB_GAIN;
        let sub_step = (hz(pitch - 12.0 * patch.sub_octaves) / patch.rate).min(MAX_HARMONIC_STEP);
        let sub_wave = SUB_WAVES[patch.sub_shape.min(SUB_WAVES.len() - 1)];
        let noise_level = (patch.noise_level + mods[DEST_NOISE]).clamp(0.0, 1.0);
        let noise_coef = NOISE_DARKEST + (1.0 - NOISE_DARKEST) * patch.noise_color.powi(2);

        // Filters and amp.
        let filter = |index: usize| {
            let moves = FilterMods {
                key: voice.key,
                env: voice.env2_level,
                cutoff: mods[DEST_CUTOFF[index]],
                resonance: mods[DEST_RESONANCE[index]],
                drive: mods[DEST_DRIVE],
            };
            VoiceFilter::new(&patch.filters[index], moves, patch.rate)
        };
        let first = filter(0);
        let second = patch.filter_2.then(|| filter(1));
        let velocity_gain = 1.0 - patch.velocity * (1.0 - voice.velocity);
        let amp_gain = (1.0 + mods[DEST_AMP]).max(0.0) * velocity_gain * VOICE_GAIN;

        for frame in start..end {
            let (mut l, mut r) = (0.0, 0.0);
            for (index, (control, phases)) in oscs.iter().zip(&mut voice.phases).enumerate() {
                if !control.on {
                    continue;
                }
                let table = sources[index];
                let read = |phase: f64| {
                    f64::from(table.read(control.first, control.mix, control.level, phase))
                };
                let unison = patch.oscs[index].unison;
                let out = [&mut l, &mut r];
                if matches!(control.warp, Warp::Off) && !patch.oscs[index].modulates {
                    add_copies(control, phases, unison, out, |phase, _| read(phase));
                    continue;
                }
                let other = voice.last[OSCILLATORS - 1 - index];
                let mut sum = 0.0;
                add_copies(control, phases, unison, out, |phase, step| {
                    let value = control.warp.sample(phase, step, other, read);
                    sum += value;
                    value
                });
                voice.last[index] = sum / unison as f64;
            }
            if patch.warps {
                for (sample, dc) in [&mut l, &mut r].into_iter().zip(&mut voice.dc) {
                    *dc += dc_coef * (*sample - *dc);
                    *sample -= *dc;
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
            let [memory_one, memory_two] = &mut voice.filters;
            let dry = [l, r];
            let mut out = first.next(dry, memory_one);
            if let Some(filter) = &second {
                out = if patch.parallel {
                    let second = filter.next(dry, memory_two);
                    std::array::from_fn(|channel| (out[channel] + second[channel]) * PARALLEL_GAIN)
                } else {
                    filter.next(out, memory_two)
                };
            }
            voice.amp_level = slot.amp.next(patch.amp);
            let gain = voice.amp_level * amp_gain;
            left[frame] += (out[0] * gain) as f32;
            right[frame] += (out[1] * gain) as f32;
        }
        // The free envelopes are only read between control periods.
        for _ in 0..frames {
            voice.env2_level = voice.env2.next(patch.env2);
        }
        for _ in 0..frames {
            voice.env3_level = voice.env3.next(patch.env3);
        }
        if voice.noise_state.abs() < FLUSH {
            voice.noise_state = 0.0;
        }
        start = end;
    }
}
