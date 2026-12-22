//! The rotary processor.
//!
//! The input is summed to mono, optionally driven into a tanh preamp, and
//! split by a 4th-order Linkwitz-Riley crossover. The highs feed the horn
//! and the lows the drum. Each rotor is a delay line read by two mics at a
//! moving point (Doppler) with a gain that follows the rotor's angle
//! (amplitude), the right mic `Spread` of a turn behind the left. Each
//! rotor's speed glides to its slow or fast setting with its own ramp, and
//! brakes more gently than it spins up. The dry path reads a stereo line at
//! the rotors' centre delay, so Mix stays phase-aligned; that delay is the
//! latency.

use super::config::*;
use crate::builtin::dsp::{
    BUTTERWORTH_Q, Biquad, Coeffs, DelayLine, MS_PER_SECOND, SmoothedParam, db_to_lin,
    flush_denormal, ms_to_frames,
};
use crate::builtin::effect::{
    DEFAULT_SAMPLE_RATE, Effect, EffectProcessor, db_param, hz_param, is_on,
    metered_effect_factory, ms_param, percent_param, toggle_param,
};
use crate::builtin::factory::MeteredFactory;
use crate::config::CHANNELS;
use crate::param::ParamDescriptor;
use crate::processor::TransportInfo;

/// Registry entry of the rotary.
pub(in crate::builtin) fn factory() -> MeteredFactory {
    metered_effect_factory(ROTARY_ID, NAME, params, |meter| {
        Box::new(EffectProcessor::metered(Rotary::new(), meter))
    })
}

fn params() -> Vec<ParamDescriptor> {
    vec![
        toggle_param(FAST, FAST_NAME, false),
        hz_param(HORN_SLOW, HORN_SLOW_NAME, SLOW_RANGE, HORN_SLOW_DEFAULT),
        hz_param(HORN_FAST, HORN_FAST_NAME, FAST_RANGE, HORN_FAST_DEFAULT),
        ms_param(HORN_RAMP, HORN_RAMP_NAME, RAMP_RANGE, HORN_RAMP_DEFAULT),
        hz_param(DRUM_SLOW, DRUM_SLOW_NAME, SLOW_RANGE, DRUM_SLOW_DEFAULT),
        hz_param(DRUM_FAST, DRUM_FAST_NAME, FAST_RANGE, DRUM_FAST_DEFAULT),
        ms_param(DRUM_RAMP, DRUM_RAMP_NAME, RAMP_RANGE, DRUM_RAMP_DEFAULT),
        hz_param(
            CROSSOVER,
            CROSSOVER_NAME,
            CROSSOVER_RANGE,
            CROSSOVER_DEFAULT,
        ),
        percent_param(BALANCE, BALANCE_NAME, BALANCE_RANGE, BALANCE_DEFAULT),
        percent_param(DOPPLER, DOPPLER_NAME, DOPPLER_RANGE, DOPPLER_DEFAULT),
        percent_param(
            AMPLITUDE,
            AMPLITUDE_NAME,
            AMPLITUDE_RANGE,
            AMPLITUDE_DEFAULT,
        ),
        percent_param(DISTANCE, DISTANCE_NAME, DISTANCE_RANGE, DISTANCE_DEFAULT),
        percent_param(SPREAD, SPREAD_NAME, SPREAD_RANGE, SPREAD_DEFAULT),
        db_param(DRIVE, DRIVE_NAME, DRIVE_RANGE, DRIVE_DEFAULT),
        percent_param(MIX, MIX_NAME, MIX_RANGE, MIX_DEFAULT),
        db_param(OUTPUT, OUTPUT_NAME, OUTPUT_RANGE, OUTPUT_DEFAULT),
    ]
}

/// The preamp: `input` through a tanh driven by `drive_db`. Zero drive is
/// a clean pass, so the default leaves the signal untouched.
pub(super) fn preamp(input: f32, drive_db: f32) -> f32 {
    if drive_db <= 0.0 {
        input
    } else {
        (input * db_to_lin(drive_db)).tanh()
    }
}

/// Horn and drum weights for `balance` (0 drum only, 1 horn only): both
/// at full in the middle.
pub(super) fn weights(balance: f64) -> [f64; 2] {
    let balance = balance.clamp(0.0, 1.0);
    [(2.0 * balance).min(1.0), (2.0 * (1.0 - balance)).min(1.0)]
}

/// One rotor's speed settings, in rotations per second.
#[derive(Clone, Copy)]
pub(super) struct Speeds {
    pub(super) slow: f64,
    pub(super) fast: f64,
    pub(super) ramp_ms: f64,
}

impl Speeds {
    pub(super) fn target(self, fast: bool) -> f64 {
        if fast { self.fast } else { self.slow }
    }

    /// Per-frame glide coefficients: spinning up, then braking.
    fn coefs(self, rate: f64) -> [f64; 2] {
        let frames = (self.ramp_ms * rate / MS_PER_SECOND).max(1.0);
        [
            1.0 - (-1.0 / frames).exp(),
            1.0 - (-1.0 / (frames * BRAKE_RATIO)).exp(),
        ]
    }
}

/// A rotor: its angle, its current speed and the delay line its mics read.
#[derive(Default)]
struct Rotor {
    /// Angle in rotations, 0 to 1.
    angle: f64,
    /// Speed in rotations per second.
    speed: f64,
    line: DelayLine,
    /// Spin-up and brake glide coefficients.
    coefs: [f64; 2],
}

/// What both mics take from one rotor in one frame.
#[derive(Clone, Copy)]
struct Take {
    /// Delay swing at the extremes, in frames.
    swing: f64,
    /// Depth of the gain dip when the rotor faces away.
    am: f64,
    weight: f64,
    /// Right mic angle behind the left, in rotations.
    spread: f64,
}

impl Rotor {
    /// Glides the speed one frame toward `target`.
    #[inline]
    fn glide(&mut self, target: f64) {
        let coef = if target > self.speed {
            self.coefs[0]
        } else {
            self.coefs[1]
        };
        self.speed += (target - self.speed) * coef;
    }

    /// Both mics' take of `input`, then one frame on.
    #[inline]
    fn next(&mut self, take: Take, centre: f64, rate: f64, input: f32) -> [f32; 2] {
        self.line.push(input);
        let mut out = [0.0_f32; 2];
        for (mic, out) in out.iter_mut().enumerate() {
            let angle = self.angle - take.spread * mic as f64;
            let (sin, cos) = (std::f64::consts::TAU * angle).sin_cos();
            // A read of 1 is the sample just pushed, so add one.
            let delay = centre + 1.0 + take.swing * sin;
            let gain = take.weight * (1.0 - take.am * 0.5 * (1.0 - cos));
            *out = (gain * f64::from(self.line.read_frac(delay as f32))) as f32;
        }
        self.angle = (self.angle + self.speed / rate).rem_euclid(1.0);
        out
    }
}

pub(super) struct Rotary {
    rate: f64,
    fast: bool,
    horn_speeds: Speeds,
    drum_speeds: Speeds,
    crossover: f64,
    balance: f64,
    doppler: f64,
    amplitude: f64,
    distance: f64,
    spread: f64,
    drive: SmoothedParam,
    mix: SmoothedParam,
    output: SmoothedParam,
    /// Centre delay in frames.
    centre: usize,
    /// Low-pass pair (drum) and high-pass pair (horn) of the crossover.
    low: [Biquad; 2],
    high: [Biquad; 2],
    /// The horn's high-cut, per mic.
    horn_cut: [Biquad; CHANNELS],
    horn: Rotor,
    drum: Rotor,
    dry: [DelayLine; CHANNELS],
}

impl Rotary {
    pub(super) fn new() -> Self {
        let mut rotary = Self {
            rate: DEFAULT_SAMPLE_RATE,
            fast: false,
            horn_speeds: Speeds {
                slow: HORN_SLOW_DEFAULT,
                fast: HORN_FAST_DEFAULT,
                ramp_ms: HORN_RAMP_DEFAULT,
            },
            drum_speeds: Speeds {
                slow: DRUM_SLOW_DEFAULT,
                fast: DRUM_FAST_DEFAULT,
                ramp_ms: DRUM_RAMP_DEFAULT,
            },
            crossover: CROSSOVER_DEFAULT,
            balance: BALANCE_DEFAULT,
            doppler: DOPPLER_DEFAULT,
            amplitude: AMPLITUDE_DEFAULT,
            distance: DISTANCE_DEFAULT,
            spread: SPREAD_DEFAULT,
            drive: SmoothedParam::new(DRIVE_DEFAULT as f32),
            mix: SmoothedParam::new(MIX_DEFAULT as f32),
            output: SmoothedParam::new(db_to_lin(OUTPUT_DEFAULT as f32)),
            centre: 0,
            low: [Biquad::new(), Biquad::new()],
            high: [Biquad::new(), Biquad::new()],
            horn_cut: [Biquad::new(), Biquad::new()],
            horn: Rotor::default(),
            drum: Rotor::default(),
            dry: Default::default(),
        };
        rotary.update();
        rotary
    }

    fn update(&mut self) {
        let low = Coeffs::low_pass(self.crossover, BUTTERWORTH_Q, self.rate);
        let high = Coeffs::high_pass(self.crossover, BUTTERWORTH_Q, self.rate);
        for (low_filter, high_filter) in self.low.iter_mut().zip(&mut self.high) {
            low_filter.set(low);
            high_filter.set(high);
        }
        let cut_hz = HORN_CLOSE_HZ + (HORN_FAR_HZ - HORN_CLOSE_HZ) * self.distance;
        let cut = Coeffs::low_pass(cut_hz, BUTTERWORTH_Q, self.rate);
        for filter in &mut self.horn_cut {
            filter.set(cut);
        }
        self.horn.coefs = self.horn_speeds.coefs(self.rate);
        self.drum.coefs = self.drum_speeds.coefs(self.rate);
        self.centre = ms_to_frames(CENTRE_MS, self.rate);
    }

    fn smoothed(&mut self) -> [&mut SmoothedParam; 3] {
        [&mut self.drive, &mut self.mix, &mut self.output]
    }

    /// Both rotors at their current target speed, without a glide.
    fn settle(&mut self) {
        self.horn.speed = self.horn_speeds.target(self.fast);
        self.drum.speed = self.drum_speeds.target(self.fast);
    }

    /// The horn's and the drum's take at the current settings.
    fn takes(&self) -> [Take; 2] {
        let frames_per_ms = self.rate / MS_PER_SECOND;
        let near = 1.0 - DISTANCE_AM_LOSS * self.distance;
        let [horn_weight, drum_weight] = weights(self.balance);
        let spread = self.spread * SPREAD_TURN;
        [
            Take {
                swing: self.doppler * HORN_SWING_MS * frames_per_ms,
                am: self.amplitude * HORN_AM * near,
                weight: horn_weight,
                spread,
            },
            Take {
                swing: self.doppler * DRUM_SWING_MS * frames_per_ms,
                am: self.amplitude * DRUM_AM * near,
                weight: drum_weight,
                spread,
            },
        ]
    }

    /// The current horn and drum speeds, for tests.
    #[cfg(test)]
    pub(super) fn speeds(&self) -> [f64; 2] {
        [self.horn.speed, self.drum.speed]
    }
}

impl Effect for Rotary {
    fn prepare(&mut self, sample_rate: f64, _max_block_frames: usize) {
        self.rate = sample_rate;
        for param in self.smoothed() {
            param.set_rate(sample_rate);
            param.snap();
        }
        let longest = ms_to_frames(CENTRE_MS + HORN_SWING_MS.max(DRUM_SWING_MS), sample_rate) + 4;
        for line in self
            .dry
            .iter_mut()
            .chain([&mut self.horn.line, &mut self.drum.line])
        {
            line.allocate(longest);
        }
        self.update();
        self.reset();
    }

    fn reset(&mut self) {
        for line in self
            .dry
            .iter_mut()
            .chain([&mut self.horn.line, &mut self.drum.line])
        {
            line.clear();
        }
        for filter in self
            .low
            .iter_mut()
            .chain(&mut self.high)
            .chain(&mut self.horn_cut)
        {
            filter.reset();
        }
        self.horn.angle = 0.0;
        self.drum.angle = 0.0;
        self.settle();
    }

    fn set_param(&mut self, id: u32, value: f64) {
        let clamp = |range: (f64, f64)| value.clamp(range.0, range.1);
        match id {
            FAST => self.fast = is_on(value),
            HORN_SLOW => self.horn_speeds.slow = clamp(SLOW_RANGE),
            HORN_FAST => self.horn_speeds.fast = clamp(FAST_RANGE),
            HORN_RAMP => self.horn_speeds.ramp_ms = clamp(RAMP_RANGE),
            DRUM_SLOW => self.drum_speeds.slow = clamp(SLOW_RANGE),
            DRUM_FAST => self.drum_speeds.fast = clamp(FAST_RANGE),
            DRUM_RAMP => self.drum_speeds.ramp_ms = clamp(RAMP_RANGE),
            CROSSOVER => self.crossover = clamp(CROSSOVER_RANGE),
            BALANCE => self.balance = clamp(BALANCE_RANGE),
            DOPPLER => self.doppler = clamp(DOPPLER_RANGE),
            AMPLITUDE => self.amplitude = clamp(AMPLITUDE_RANGE),
            DISTANCE => self.distance = clamp(DISTANCE_RANGE),
            SPREAD => self.spread = clamp(SPREAD_RANGE),
            DRIVE => self.drive.set(clamp(DRIVE_RANGE) as f32),
            MIX => self.mix.set(clamp(MIX_RANGE) as f32),
            OUTPUT => self.output.set(db_to_lin(clamp(OUTPUT_RANGE) as f32)),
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
        let [in_left, in_right] = inputs;
        let [out_left, out_right] = outputs;
        let [horn_take, drum_take] = self.takes();
        let horn_target = self.horn_speeds.target(self.fast);
        let drum_target = self.drum_speeds.target(self.fast);
        let centre = self.centre as f64;
        let rate = self.rate;
        for (frame, (left, right)) in in_left.iter().zip(in_right).enumerate() {
            let drive = self.drive.peek(frame);
            let mix = self.mix.peek(frame);
            let output = self.output.peek(frame);
            let mono = preamp(0.5 * (left + right), drive);
            let [low_first, low_second] = &mut self.low;
            // A ringing tail crosses zero, where a sample can land in the
            // subnormal range: flush what enters the rotors and the output.
            let low = flush_denormal(low_second.process(low_first.process(mono)));
            let [high_first, high_second] = &mut self.high;
            let high = flush_denormal(high_second.process(high_first.process(mono)));
            self.horn.glide(horn_target);
            self.drum.glide(drum_target);
            let horn = self.horn.next(horn_take, centre, rate, high);
            let drum = self.drum.next(drum_take, centre, rate, low);
            let mut wet = [0.0_f32; CHANNELS];
            for (mic, wet) in wet.iter_mut().enumerate() {
                *wet = self.horn_cut[mic].process(horn[mic]) + drum[mic];
            }
            for (channel, (input, out)) in [*left, *right]
                .into_iter()
                .zip([&mut out_left[frame], &mut out_right[frame]])
                .enumerate()
            {
                let line = &mut self.dry[channel];
                line.push(input);
                let dry = line.read(self.centre + 1);
                *out = flush_denormal((dry + (wet[channel] - dry) * mix) * output);
            }
        }
        for param in self.smoothed() {
            param.advance(in_left.len());
        }
        for filter in self
            .low
            .iter_mut()
            .chain(&mut self.high)
            .chain(&mut self.horn_cut)
        {
            filter.flush(FILTER_FLOOR);
        }
    }

    fn latency(&self) -> u32 {
        self.centre as u32
    }
}
