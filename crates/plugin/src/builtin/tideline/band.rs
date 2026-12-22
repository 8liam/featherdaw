//! One band: its settings, how they glide, its detector and its filters.

use super::config::*;
use super::design::Curve;
use super::detector::{Detector, GainCurve};
use super::svf::{Coefficients, Svf};
use crate::builtin::dsp::time_coef;
use crate::builtin::effect::{is_external, is_on};
use crate::config::CHANNELS;

/// The parts of a band that cannot glide. A change fades the band out,
/// switches, and fades it back in.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Topology {
    shape: Shape,
    slope: usize,
    channel: Channel,
}

/// The parts of a band that glide.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Position {
    octave: f64,
    gain: f64,
    q: f64,
}

/// One control block of the signal, as mid and side.
pub(super) type Planes = [[f64; CONTROL_FRAMES]; CHANNELS];

/// One control block of a key signal, left and right.
pub(super) type Key<'a> = [&'a [f32]; CHANNELS];

pub(super) struct Band {
    on: bool,
    wanted: Topology,
    target: Position,
    curve: GainCurve,
    attack_ms: f64,
    release_ms: f64,
    external: bool,

    active: Topology,
    position: Position,
    /// 0 while the band is out, 1 while it is in.
    fade: f64,
    /// Gain change of the dynamics, in dB.
    dynamic: f32,

    detector: Detector,
    /// Shape, frequency and Q the detector is tuned to.
    tuned: Option<(Shape, f64, f64)>,
    /// What `coefficients` were made for.
    designed: Option<Curve>,
    stages: usize,
    coefficients: [Coefficients; MAX_STAGES],
    filters: [[Svf; MAX_STAGES]; CHANNELS],

    rate: f64,
    glide: f64,
    fade_step: f64,
    attack: f32,
    release: f32,
}

impl Band {
    pub(super) fn new(index: usize, rate: f64) -> Self {
        let (shape, freq) = BAND_DEFAULTS[index];
        let topology = Topology {
            shape,
            slope: SLOPE_DEFAULT,
            channel: Channel::Stereo,
        };
        let position = Position {
            octave: freq.log2(),
            gain: 0.0,
            q: default_q(shape),
        };
        let mut band = Self {
            on: true,
            wanted: topology,
            target: position,
            curve: GainCurve {
                mode: Dynamics::Off,
                threshold: THRESHOLD_DEFAULT as f32,
                ratio: RATIO_DEFAULT as f32,
                range: RANGE_DEFAULT as f32,
            },
            attack_ms: ATTACK_DEFAULT,
            release_ms: RELEASE_DEFAULT,
            external: false,
            active: topology,
            position,
            fade: 1.0,
            dynamic: 0.0,
            detector: Detector::new(),
            tuned: None,
            designed: None,
            stages: 1,
            coefficients: [Coefficients::IDENTITY; MAX_STAGES],
            filters: [[Svf::default(); MAX_STAGES]; CHANNELS],
            rate,
            glide: 0.0,
            fade_step: 1.0,
            attack: 0.0,
            release: 0.0,
        };
        band.set_rate(rate);
        band
    }

    pub(super) fn set_rate(&mut self, rate: f64) {
        self.rate = rate;
        let blocks = rate / CONTROL_FRAMES as f64;
        self.glide = f64::from(time_coef(GLIDE_MS, blocks));
        self.fade_step = 1_000.0 / (FADE_MS * blocks);
        self.tuned = None;
        self.designed = None;
        self.set_times();
    }

    fn set_times(&mut self) {
        self.attack = time_coef(self.attack_ms, self.rate);
        self.release = time_coef(self.release_ms, self.rate);
    }

    /// Sets parameter `param` of the band. `value` is not NaN.
    pub(super) fn set(&mut self, param: u32, value: f64) {
        let within = |range: (f64, f64)| value.clamp(range.0, range.1);
        match param {
            ON => self.on = is_on(value),
            SHAPE => self.wanted.shape = Shape::from_value(value),
            FREQ => self.target.octave = within(FREQ_RANGE).log2(),
            GAIN => self.target.gain = within(GAIN_RANGE),
            Q => self.target.q = within(Q_RANGE),
            SLOPE => self.wanted.slope = choice_index(value, MAX_STAGES),
            CHANNEL => self.wanted.channel = Channel::from_value(value),
            DYNAMICS => self.curve.mode = Dynamics::from_value(value),
            THRESHOLD => self.curve.threshold = within(THRESHOLD_RANGE) as f32,
            RATIO => self.curve.ratio = within(RATIO_RANGE) as f32,
            ATTACK => self.attack_ms = within(ATTACK_RANGE),
            RELEASE => self.release_ms = within(RELEASE_RANGE),
            RANGE => self.curve.range = within(RANGE_RANGE) as f32,
            KEY => self.external = is_external(value, KEY_EXTERNAL),
            _ => return,
        }
        self.set_times();
    }

    /// Jumps to the settings and clears all memory.
    pub(super) fn reset(&mut self) {
        self.active = self.wanted;
        self.position = self.target;
        self.fade = if self.on { 1.0 } else { 0.0 };
        self.dynamic = 0.0;
        self.detector.reset();
        self.clear_filters();
    }

    fn clear_filters(&mut self) {
        self.filters = [[Svf::default(); MAX_STAGES]; CHANNELS];
    }

    /// Gain change of the dynamics now, in dB.
    pub(super) fn dynamic(&self) -> f32 {
        self.dynamic
    }

    /// Whether the band changes nothing now, and will not until a setting
    /// moves.
    fn idle(&self) -> bool {
        if self.fade == 0.0 && !self.on {
            return true;
        }
        self.active == self.wanted
            && self.active.shape.has_gain()
            && self.curve.mode == Dynamics::Off
            && self.dynamic == 0.0
            && self.position.gain == 0.0
            && self.target.gain == 0.0
    }

    /// Moves the band by one control block of `frames` frames: fades,
    /// glides, and the dynamics from the input or the external key. Returns
    /// whether the band changes the signal.
    pub(super) fn advance(
        &mut self,
        input: Key<'_>,
        sidechain: Option<Key<'_>>,
        frames: usize,
    ) -> bool {
        if self.idle() {
            self.position = self.target;
            self.fade = if self.on { 1.0 } else { 0.0 };
            self.dynamic = 0.0;
            self.clear_filters();
            self.detector.reset();
            return false;
        }
        self.fade_and_switch();
        self.glide();
        let key = if self.external {
            sidechain
        } else {
            Some(input)
        };
        self.follow(key, frames);
        true
    }

    fn fade_and_switch(&mut self) {
        let settled = self.on && self.active == self.wanted;
        if settled {
            self.fade = (self.fade + self.fade_step).min(1.0);
            return;
        }
        self.fade = (self.fade - self.fade_step).max(0.0);
        if self.fade == 0.0 {
            self.active = self.wanted;
            self.clear_filters();
            self.detector.reset();
        }
    }

    fn glide(&mut self) {
        let step = |now: &mut f64, target: f64| {
            *now = target + (*now - target) * self.glide;
            if (*now - target).abs() < GLIDE_SNAP {
                *now = target;
            }
        };
        step(&mut self.position.octave, self.target.octave);
        step(&mut self.position.gain, self.target.gain);
        step(&mut self.position.q, self.target.q);
    }

    /// Runs the detector over `key` and moves the dynamic gain. Without a
    /// key, or with the dynamics off, the gain returns to rest.
    fn follow(&mut self, key: Option<Key<'_>>, frames: usize) {
        let shape = self.active.shape;
        let live = self.curve.mode != Dynamics::Off && shape.has_gain();
        let Some([left, right]) = key.filter(|_| live) else {
            if self.dynamic != 0.0 {
                for _ in 0..frames {
                    self.move_towards(0.0);
                }
            }
            return;
        };
        let tuning = (shape, self.position.octave, self.position.q);
        if self.tuned != Some(tuning) {
            let freq = self.position.octave.exp2();
            self.detector.tune(shape, freq, self.position.q, self.rate);
            self.tuned = Some(tuning);
        }
        for (left, right) in left.iter().zip(right) {
            let level =
                self.detector
                    .level(self.active.channel, f64::from(*left), f64::from(*right));
            self.move_towards(self.curve.gain(level));
        }
        self.detector.flush();
    }

    #[inline]
    fn move_towards(&mut self, target: f32) {
        let further = target.abs() > self.dynamic.abs();
        let coef = if further { self.attack } else { self.release };
        self.dynamic = target + (self.dynamic - target) * coef;
        if (self.dynamic - target).abs() < GAIN_SNAP_DB {
            self.dynamic = target;
        }
    }

    /// The band's filter with a dynamic gain of `dynamic` dB.
    fn curve_with(&self, dynamic: f32) -> Curve {
        Curve {
            shape: self.active.shape,
            freq: self.position.octave.exp2(),
            q: self.position.q,
            gain: self.position.gain + f64::from(dynamic),
            slope: self.active.slope,
        }
    }

    /// Filters `frames` frames in place, on the planes the band works on.
    pub(super) fn filter(&mut self, planes: &mut Planes, frames: usize) {
        let curve = self.curve_with(self.dynamic);
        if self.designed != Some(curve) {
            self.stages = curve.stages();
            let sections = curve.sections(self.rate);
            for (slot, section) in self.coefficients.iter_mut().zip(&sections) {
                *slot = Coefficients::new(section);
            }
            self.designed = Some(curve);
        }
        let used = self.active.channel.planes();
        for ((plane, filters), used) in planes.iter_mut().zip(&mut self.filters).zip(used) {
            if !used {
                continue;
            }
            for sample in &mut plane[..frames] {
                let mut wet = *sample;
                let stages = filters.iter_mut().zip(&self.coefficients);
                for (filter, coefficients) in stages.take(self.stages) {
                    wet = filter.process(coefficients, wet);
                }
                *sample += (wet - *sample) * self.fade;
            }
            filters[..self.stages].iter_mut().for_each(Svf::flush);
        }
    }

    /// What the linear-phase path needs to draw this band, with the dynamic
    /// gain it had when the audio it now renders came in.
    pub(super) fn shape_for_kernel(&self, dynamic: f32) -> Option<KernelBand> {
        (!self.idle() || dynamic != 0.0).then(|| KernelBand {
            curve: self.curve_with(dynamic),
            channel: self.active.channel,
            fade: self.fade,
        })
    }
}

/// One band of a linear-phase kernel.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct KernelBand {
    pub(super) curve: Curve,
    pub(super) channel: Channel,
    pub(super) fade: f64,
}

/// The Q a band of `shape` starts with.
pub(super) fn default_q(shape: Shape) -> f64 {
    if shape == Shape::Bell {
        Q_BELL
    } else {
        Q_SHELF
    }
}
