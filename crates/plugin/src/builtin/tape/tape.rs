//! The tape processor.
//!
//! Each channel runs: a delay line read at a moving point (wow and flutter),
//! a biased tanh (saturation), hiss, a head-bump shelf, a roll-off low-pass
//! and a DC blocker. The dry path reads the same line at the center delay,
//! so the mix stays phase-aligned, and the center delay is the latency.

use super::config::*;
use crate::builtin::dsp::{
    BUTTERWORTH_Q, Biquad, Coeffs, DcBlocker, DelayLine, MS_PER_SECOND, PI, SmoothedParam,
    db_to_lin, ms_to_frames,
};
use crate::builtin::effect::{
    DEFAULT_SAMPLE_RATE, Effect, EffectProcessor, db_param, hz_param, metered_effect_factory,
    number_param, percent_param,
};
use crate::builtin::factory::MeteredFactory;
use crate::config::CHANNELS;
use crate::param::ParamDescriptor;
use crate::processor::TransportInfo;

/// Registry entry of the tape.
pub(in crate::builtin) fn factory() -> MeteredFactory {
    metered_effect_factory(TAPE_ID, NAME, params, |meter| {
        Box::new(EffectProcessor::metered(Tape::new(), meter))
    })
}

fn params() -> Vec<ParamDescriptor> {
    vec![
        db_param(DRIVE, DRIVE_NAME, DRIVE_RANGE, DRIVE_DEFAULT),
        number_param(BIAS, BIAS_NAME, BIAS_RANGE, BIAS_DEFAULT),
        percent_param(WOW, WOW_NAME, WOW_RANGE, WOW_DEFAULT),
        percent_param(FLUTTER, FLUTTER_NAME, FLUTTER_RANGE, FLUTTER_DEFAULT),
        percent_param(HISS, HISS_NAME, HISS_RANGE, HISS_DEFAULT),
        db_param(BUMP, BUMP_NAME, BUMP_RANGE, BUMP_DEFAULT),
        hz_param(
            BUMP_FREQ,
            BUMP_FREQ_NAME,
            BUMP_FREQ_RANGE,
            BUMP_FREQ_DEFAULT,
        ),
        hz_param(ROLL_OFF, ROLL_OFF_NAME, ROLL_OFF_RANGE, ROLL_OFF_DEFAULT),
        percent_param(MIX, MIX_NAME, MIX_RANGE, MIX_DEFAULT),
        db_param(OUTPUT, OUTPUT_NAME, OUTPUT_RANGE, OUTPUT_DEFAULT),
    ]
}

/// The saturation curve: `input` driven by `drive_db` into a tanh offset by
/// `bias` (-1 to 1). The offset is taken back out, so silence stays silent,
/// and the slope at zero equals the drive gain whatever the bias.
pub(super) fn transfer(input: f32, drive_db: f32, bias: f32) -> f32 {
    let offset = bias.clamp(-1.0, 1.0) * BIAS_SCALE;
    let rest = offset.tanh();
    let slope = 1.0 - rest * rest;
    ((input * db_to_lin(drive_db) + offset).tanh() - rest) / slope
}

/// One channel's filters and hiss source.
#[derive(Clone)]
struct Channel {
    line: DelayLine,
    bump: Biquad,
    roll_off: Biquad,
    dc: DcBlocker,
    /// Xorshift state of the hiss.
    seed: u32,
    last_hiss: f32,
}

impl Channel {
    fn new(seed: u32) -> Self {
        Self {
            line: DelayLine::default(),
            bump: Biquad::new(),
            roll_off: Biquad::new(),
            dc: DcBlocker::new(),
            seed,
            last_hiss: 0.0,
        }
    }

    /// White noise in -1 to 1, tilted up like tape hiss.
    #[inline]
    fn hiss(&mut self) -> f32 {
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 17;
        self.seed ^= self.seed << 5;
        let white = self.seed as f32 / u32::MAX as f32 * 2.0 - 1.0;
        let tilted = white - HISS_TILT * self.last_hiss;
        self.last_hiss = white;
        tilted
    }

    fn reset(&mut self) {
        self.line.clear();
        self.bump.reset();
        self.roll_off.reset();
        self.dc.reset();
        self.last_hiss = 0.0;
    }
}

/// Hiss seeds of the two channels, different so the hiss is stereo.
const SEEDS: [u32; CHANNELS] = [0x1234_5678, 0x0BAD_CAFE];

pub(super) struct Tape {
    rate: f64,
    drive: SmoothedParam,
    bias: f32,
    wow: f64,
    flutter: f64,
    hiss: SmoothedParam,
    bump_db: f64,
    bump_freq: f64,
    roll_off: f64,
    mix: SmoothedParam,
    output: SmoothedParam,
    /// Center delay in frames.
    center: usize,
    /// Phases of the wow, flutter and scrape oscillators, 0 to 1.
    phases: [f64; 3],
    channels: [Channel; CHANNELS],
}

impl Tape {
    pub(super) fn new() -> Self {
        let mut tape = Self {
            rate: DEFAULT_SAMPLE_RATE,
            drive: SmoothedParam::new(DRIVE_DEFAULT as f32),
            bias: BIAS_DEFAULT as f32,
            wow: WOW_DEFAULT,
            flutter: FLUTTER_DEFAULT,
            hiss: SmoothedParam::new(HISS_DEFAULT as f32),
            bump_db: BUMP_DEFAULT,
            bump_freq: BUMP_FREQ_DEFAULT,
            roll_off: ROLL_OFF_DEFAULT,
            mix: SmoothedParam::new(MIX_DEFAULT as f32),
            output: SmoothedParam::new(db_to_lin(OUTPUT_DEFAULT as f32)),
            center: 0,
            phases: [0.0; 3],
            channels: SEEDS.map(Channel::new),
        };
        tape.update();
        tape
    }

    fn update(&mut self) {
        let bump = Coeffs::low_shelf(self.bump_freq, BUMP_Q, self.bump_db, self.rate);
        let roll_off = Coeffs::low_pass(self.roll_off, BUTTERWORTH_Q, self.rate);
        for channel in &mut self.channels {
            channel.bump.set(bump);
            channel.roll_off.set(roll_off);
        }
        self.center = ms_to_frames(CENTER_MS, self.rate);
    }

    fn smoothed(&mut self) -> [&mut SmoothedParam; 4] {
        [
            &mut self.drive,
            &mut self.hiss,
            &mut self.mix,
            &mut self.output,
        ]
    }

    /// Read delay in frames for the current oscillator phases.
    #[inline]
    fn delay(&self) -> f32 {
        let frames = self.rate / MS_PER_SECOND;
        let wave = |phase: f64| (2.0 * PI * phase).sin();
        let flutter = wave(self.phases[1]) + FLUTTER_SCRAPE * wave(self.phases[2]);
        let swing = self.wow * WOW_DEPTH_MS * wave(self.phases[0])
            + self.flutter * FLUTTER_DEPTH_MS * flutter / (1.0 + FLUTTER_SCRAPE);
        (self.center as f64 + swing * frames) as f32
    }

    #[inline]
    fn advance_phases(&mut self) {
        let step = 1.0 / self.rate;
        for (phase, hz) in self
            .phases
            .iter_mut()
            .zip([WOW_HZ, FLUTTER_HZ, FLUTTER_SCRAPE_HZ])
        {
            *phase = (*phase + hz * step).fract();
        }
    }
}

impl Effect for Tape {
    fn prepare(&mut self, sample_rate: f64, _max_block_frames: usize) {
        self.rate = sample_rate;
        for param in self.smoothed() {
            param.set_rate(sample_rate);
            param.snap();
        }
        let longest = ms_to_frames(CENTER_MS + WOW_DEPTH_MS + FLUTTER_DEPTH_MS, sample_rate) + 4;
        for channel in &mut self.channels {
            channel.line.allocate(longest);
            channel.dc.set_rate(sample_rate);
        }
        self.update();
        self.reset();
    }

    fn reset(&mut self) {
        self.phases = [0.0; 3];
        self.channels.iter_mut().for_each(Channel::reset);
    }

    fn set_param(&mut self, id: u32, value: f64) {
        let clamp = |range: (f64, f64)| value.clamp(range.0, range.1);
        match id {
            DRIVE => self.drive.set(clamp(DRIVE_RANGE) as f32),
            BIAS => self.bias = clamp(BIAS_RANGE) as f32,
            WOW => self.wow = clamp(WOW_RANGE),
            FLUTTER => self.flutter = clamp(FLUTTER_RANGE),
            HISS => self.hiss.set(clamp(HISS_RANGE) as f32),
            BUMP => self.bump_db = clamp(BUMP_RANGE),
            BUMP_FREQ => self.bump_freq = clamp(BUMP_FREQ_RANGE),
            ROLL_OFF => self.roll_off = clamp(ROLL_OFF_RANGE),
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
        let hiss_peak = db_to_lin(HISS_MAX_DB);
        for (frame, (left, right)) in in_left.iter().zip(in_right).enumerate() {
            let delay = self.delay();
            self.advance_phases();
            let drive = self.drive.peek(frame);
            let hiss = self.hiss.peek(frame) * hiss_peak;
            let mix = self.mix.peek(frame);
            let output = self.output.peek(frame);
            let bias = self.bias;
            let center = self.center;
            let run = |channel: &mut Channel, input: f32| {
                channel.line.push(input);
                // A read of 1 is the sample just pushed, so add one.
                let dry = channel.line.read(center + 1);
                let moved = channel.line.read_frac(delay + 1.0);
                let mut wet = channel.dc.process(transfer(moved, drive, bias));
                if hiss > 0.0 {
                    wet += hiss * channel.hiss();
                }
                wet = channel.roll_off.process(channel.bump.process(wet));
                (dry + (wet - dry) * mix) * output
            };
            let [left_channel, right_channel] = &mut self.channels;
            out_left[frame] = run(left_channel, *left);
            out_right[frame] = run(right_channel, *right);
        }
        for param in self.smoothed() {
            param.advance(in_left.len());
        }
        for channel in &mut self.channels {
            channel.bump.flush(FILTER_FLOOR);
            channel.roll_off.flush(FILTER_FLOOR);
        }
    }

    fn latency(&self) -> u32 {
        self.center as u32
    }
}
