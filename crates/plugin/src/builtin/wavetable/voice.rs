//! One voice: two unison wavetable oscillators with phase warps, sub and
//! noise into two driven multimode filters, an amp envelope, two free
//! envelopes and two LFOs feeding the matrix.

use std::f64::consts::{FRAC_PI_4, TAU};

use super::config::*;
use super::decimator::{Decimator, Taps};
use super::filter::{FilterMods, Memory, VoiceFilter};
use super::patch::Patch;
use super::tables::{Cycle, TableSet, Wavetable, mip_level};
use super::warp::{Warp, fastest_step, steepest_modulator};
use crate::builtin::instrument::{
    Adsr, Envelope, Noise, Slot, VoiceExpression, hz, oscillator, ratio,
};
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
    decimator: Decimator,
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
struct OscControl<'a> {
    on: bool,
    /// The cycle playing, and for a mirror warp its folded version.
    cycle: Cycle<'a>,
    folded: Cycle<'a>,
    /// What the other oscillator's FM reads: `cycle`, or a narrower copy.
    modulation: Cycle<'a>,
    /// The other's FM hears something else than this one plays, so it needs
    /// reading too.
    separate: bool,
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
    control: &OscControl<'_>,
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
    taps: &Taps,
    bend: f64,
    left: &mut [f32],
    right: &mut [f32],
) {
    if slot.amp.released() {
        slot.data.env2.release();
        slot.data.env3.release();
    }
    // Sync and FM run both oscillators faster, so their steps are shorter.
    let osc_rate = if patch.oversampled {
        patch.rate * OVERSAMPLE as f64
    } else {
        patch.rate
    };
    let len = left.len();
    let mut start = 0;
    // Kept between periods, since clearing the copies costs more than a period.
    let mut oscs = [OscControl::default(); OSCILLATORS];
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
        let pitch =
            voice.key + bend + slot.expression.bend() + mods[DEST_PITCH] * MOD_PITCH_SEMITONES;
        let osc_step = |index: usize| {
            let semitones = pitch
                + patch.oscs[index].transpose
                + mods[DEST_OSC_PITCH[index]] * MOD_PITCH_SEMITONES;
            hz(semitones) / osc_rate
        };
        let warp_amount =
            |index: usize| (patch.oscs[index].warp + mods[DEST_WARP[index]]).clamp(0.0, 1.0);
        let frame_position = |index: usize, table: &Wavetable| {
            table.frame_position(patch.oscs[index].position + mods[DEST_POSITION[index]])
        };
        // The copy oscillator `index` lends the other's FM, and how steep it
        // is. Harmonics only the fast rate has room for stay out of it.
        let modulator = |index: usize, step: f64| {
            let settings = &patch.oscs[index];
            let table = tables.get(index, settings.table, settings.imported);
            let (first, mix) = frame_position(index, table);
            let limit = steepest_modulator(warp_amount(OSCILLATORS - 1 - index), step);
            let mut level = mip_level(step * OVERSAMPLE as f64);
            while level < MIP_LEVELS - 1 && table.slope(first, mix, level) > limit {
                level += 1;
            }
            (level, table.slope(first, mix, level))
        };
        for (index, (settings, control)) in patch.oscs.iter().zip(&mut oscs).enumerate() {
            control.on = false;
            let level = if settings.on {
                (settings.level + mods[DEST_OSC_LEVEL[index]]).clamp(0.0, 1.0)
            } else {
                0.0
            };
            // A silent oscillator still runs while the other's FM reads it.
            if level <= 0.0 && !settings.modulates {
                continue;
            }
            let step = osc_step(index);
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
            let power: f64 = if settings.blend == 1.0 {
                count as f64
            } else {
                (0..count).map(|copy| weight(copy).powi(2)).sum()
            };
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
            let table = tables.get(index, settings.table, settings.imported);
            let (first, mix) = frame_position(index, table);
            control.on = true;
            control.warp = Warp::Off;
            control.separate = false;
            if settings.warp_mode == WARP_OFF && !settings.modulates {
                control.cycle = table.cycle(first, mix, mip_level(fastest));
                continue;
            }
            let copy = if settings.warp_mode == WARP_OFF {
                // The decimator takes out what only the fast rate has room for.
                mip_level(fastest * OVERSAMPLE as f64)
            } else {
                let mode = settings.warp_mode;
                let amount = warp_amount(index);
                let other_step = if mode == WARP_FM {
                    let other = OSCILLATORS - 1 - index;
                    let step = osc_step(other);
                    step * modulator(other, step).1.max(1.0)
                } else {
                    step
                };
                let copy = mip_level(fastest_step(mode, amount, fastest, other_step));
                control.warp = Warp::new(mode, amount, fastest, other_step);
                control.folded = table.folded_cycle(first, mix, copy);
                copy
            };
            control.cycle = table.warp_cycle(first, mix, copy);
            if settings.modulates {
                let (narrow, _) = modulator(index, step);
                control.modulation = table.warp_cycle(first, mix, narrow);
                if level <= 0.0 {
                    // Only the other's FM hears it.
                    control.cycle = control.modulation;
                    if settings.warp_mode == WARP_FM {
                        control.warp = Warp::Off;
                    }
                } else {
                    control.separate = narrow > copy || settings.warp_mode == WARP_FM;
                }
            }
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
                brightness: slot.expression.brightness(),
                resonance: mods[DEST_RESONANCE[index]],
                drive: mods[DEST_DRIVE],
            };
            VoiceFilter::new(&patch.filters[index], moves, patch.rate)
        };
        let velocity_gain = 1.0 - patch.velocity * (1.0 - voice.velocity);
        let first = filter(0);
        let second = patch.filter_2.then(|| filter(1));
        let period = Period {
            oscs: &oscs,
            taps,
            sub_level,
            sub_step,
            sub_wave,
            noise_level,
            noise_coef,
            first: &first,
            second: second.as_ref(),
            amp_gain: (1.0 + mods[DEST_AMP]).max(0.0) * velocity_gain * VOICE_GAIN,
        };
        let out = [&mut left[start..end], &mut right[start..end]];
        // Each patch only pays for the parts it uses.
        match (patch.warps, patch.filter_2) {
            (false, false) => run::<false, false>(
                voice,
                &mut slot.amp,
                &mut slot.expression,
                patch,
                &period,
                out,
            ),
            (false, true) => run::<false, true>(
                voice,
                &mut slot.amp,
                &mut slot.expression,
                patch,
                &period,
                out,
            ),
            (true, false) => run::<true, false>(
                voice,
                &mut slot.amp,
                &mut slot.expression,
                patch,
                &period,
                out,
            ),
            (true, true) => run::<true, true>(
                voice,
                &mut slot.amp,
                &mut slot.expression,
                patch,
                &period,
                out,
            ),
        }
        if patch.env3_used {
            voice.env3_level = advance(&mut voice.env3, patch.env3, frames);
        }
        if voice.noise_state.abs() < FLUSH {
            voice.noise_state = 0.0;
        }
        start = end;
    }
}

/// What holds still for one control period of a voice.
struct Period<'a> {
    oscs: &'a [OscControl<'a>; OSCILLATORS],
    taps: &'a Taps,
    sub_level: f64,
    sub_step: f64,
    sub_wave: usize,
    noise_level: f64,
    noise_coef: f64,
    first: &'a VoiceFilter,
    second: Option<&'a VoiceFilter>,
    amp_gain: f64,
}

/// Moves a free envelope on by `frames` (at least 1) and returns its level.
#[inline]
fn advance(envelope: &mut Envelope, adsr: Adsr, frames: usize) -> f64 {
    let mut level = 0.0;
    for _ in 0..frames {
        level = envelope.next(adsr);
    }
    level
}

/// One sample of both oscillators, read straight through.
#[inline(always)]
fn plain(voice: &mut Voice, patch: &Patch, period: &Period<'_>) -> [f64; CHANNELS] {
    let (mut l, mut r) = (0.0, 0.0);
    for (index, (control, phases)) in period.oscs.iter().zip(&mut voice.phases).enumerate() {
        if control.on {
            let unison = patch.oscs[index].unison;
            add_copies(control, phases, unison, [&mut l, &mut r], |phase, _| {
                control.cycle.read(phase)
            });
        }
    }
    [l, r]
}

/// One warped oscillator for one sample.
struct Warped<'a> {
    control: &'a OscControl<'a>,
    unison: usize,
    /// The other oscillator's last sample.
    other: f64,
}

impl Warped<'_> {
    /// Adds the copies to `out` and returns their average before panning.
    #[inline(always)]
    fn add(&self, warp: Warp, phases: &mut [f64; MAX_UNISON], out: [&mut f64; CHANNELS]) -> f64 {
        let (cycle, folded) = (self.control.cycle, self.control.folded);
        // Two oscillators bending each other would be a feedback loop, which
        // turns to noise. Each hears the other before its FM instead.
        let lent = match warp {
            Warp::Fm(_) => Warp::Off,
            warp => warp,
        };
        let mut sum = 0.0;
        add_copies(self.control, phases, self.unison, out, |phase, step| {
            let value = warp.sample(
                phase,
                step,
                self.other,
                |at| cycle.read(at),
                |at| folded.read(at),
            );
            sum += if self.control.separate {
                let narrow = self.control.modulation;
                lent.sample(
                    phase,
                    step,
                    self.other,
                    |at| narrow.read(at),
                    |at| folded.read(at),
                )
            } else {
                value
            };
            value
        });
        sum / self.unison as f64
    }
}

/// One sample of both oscillators through their warps.
#[inline(always)]
fn warped(voice: &mut Voice, patch: &Patch, period: &Period<'_>) -> [f64; CHANNELS] {
    let (mut l, mut r) = (0.0, 0.0);
    for (index, (control, phases)) in period.oscs.iter().zip(&mut voice.phases).enumerate() {
        if !control.on {
            continue;
        }
        let source = Warped {
            control,
            unison: patch.oscs[index].unison,
            other: voice.last[OSCILLATORS - 1 - index],
        };
        let out = [&mut l, &mut r];
        // Naming each warp here gives it a loop of its own.
        voice.last[index] = match control.warp {
            Warp::Off => source.add(Warp::Off, phases, out),
            Warp::Bend(depth) => source.add(Warp::Bend(depth), phases, out),
            Warp::Mirror(amount) => source.add(Warp::Mirror(amount), phases, out),
            Warp::Fm(depth) => source.add(Warp::Fm(depth), phases, out),
            Warp::Sync(ratio) => source.add(Warp::Sync(ratio), phases, out),
        };
    }
    [l, r]
}

/// Adds one control period of a voice to `left` and `right`. `WARPS` and
/// `SECOND` say whether the patch warps and plays its second filter.
fn run<const WARPS: bool, const SECOND: bool>(
    voice: &mut Voice,
    amp: &mut Envelope,
    expression: &mut VoiceExpression,
    patch: &Patch,
    period: &Period<'_>,
    [left, right]: [&mut [f32]; CHANNELS],
) {
    let dc_coef = TAU * WARP_DC_HZ / patch.rate;
    for (left, right) in left.iter_mut().zip(right) {
        let [mut l, mut r] = if !WARPS {
            plain(voice, patch, period)
        } else if patch.oversampled {
            for _ in 0..OVERSAMPLE {
                let frame = warped(voice, patch, period);
                voice.decimator.push(frame);
            }
            voice.decimator.output(period.taps)
        } else {
            warped(voice, patch, period)
        };
        if WARPS {
            for (sample, dc) in [&mut l, &mut r].into_iter().zip(&mut voice.dc) {
                *dc += dc_coef * (*sample - *dc);
                *sample -= *dc;
            }
        }
        if period.sub_level > 0.0 {
            let wave = oscillator(
                period.sub_wave,
                voice.sub_phase,
                period.sub_step,
                &mut voice.noise,
            );
            let value = wave * period.sub_level;
            l += value;
            r += value;
            voice.sub_phase = (voice.sub_phase + period.sub_step).fract();
        }
        if period.noise_level > 0.0 {
            voice.noise_state += period.noise_coef * (voice.noise.next() - voice.noise_state);
            l += voice.noise_state * period.noise_level;
            r += voice.noise_state * period.noise_level;
        }
        let [memory_one, memory_two] = &mut voice.filters;
        let dry = [l, r];
        let mut out = period.first.next(dry, memory_one);
        if SECOND && let Some(filter) = period.second {
            out = if patch.parallel {
                let second = filter.next(dry, memory_two);
                std::array::from_fn(|channel| (out[channel] + second[channel]) * PARALLEL_GAIN)
            } else {
                filter.next(out, memory_two)
            };
        }
        voice.amp_level = amp.next(patch.amp);
        voice.env2_level = voice.env2.next(patch.env2);
        let gain = voice.amp_level * period.amp_gain * expression.next_gain();
        *left += (out[0] * gain) as f32;
        *right += (out[1] * gain) as f32;
    }
}
