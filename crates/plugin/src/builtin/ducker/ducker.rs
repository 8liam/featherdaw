//! The ducker processor.
//!
//! In Tempo mode the cycle follows the host's beat: at each block start the
//! song position resyncs the beat counter, and between blocks (or while
//! stopped) it runs on at the tempo. In Sidechain mode a hit on the key that
//! crosses the threshold starts one cycle, which then holds at full volume
//! until the next hit. The volume follows the curve through an attack and
//! release smoother so hard shapes do not click.

use std::sync::Arc;

use super::config::*;
use super::curve::DuckCurve;
use crate::builtin::dsp::{GainTap, db_to_lin, lin_to_db, time_coef};
use crate::builtin::effect::{
    DEFAULT_SAMPLE_RATE, Effect, EffectProcessor, db_param, detector_level, is_external,
    ms_linear_param, number_param, percent_param,
};
use crate::builtin::metered::{MeteredFactory, metered_factory};
use crate::config::{CHANNELS, SECONDS_PER_MINUTE};
use crate::param::ParamDescriptor;
use crate::processor::TransportInfo;

/// Registry entry of the ducker.
pub(in crate::builtin) fn factory() -> MeteredFactory {
    metered_factory(DUCKER_ID, NAME, params, METER_LABELS, |tap, meter| {
        Box::new(EffectProcessor::metered(Ducker::new(tap), meter))
    })
}

/// Id of custom point `index`'s time (`field` 0) or level (`field` 1).
pub(super) const fn point_id(index: usize, field: u32) -> u32 {
    POINT_BASE + index as u32 * POINT_STRIDE + field
}

fn params() -> Vec<ParamDescriptor> {
    let mut list = vec![
        ParamDescriptor::choice(MODE, MODE_NAME, MODE_LABELS, 0),
        ParamDescriptor::choice(RATE, RATE_NAME, RATE_LABELS, RATE_DEFAULT),
        ParamDescriptor::choice(SHAPE, SHAPE_NAME, SHAPE_LABELS, SHAPE_PUMP),
        percent_param(DEPTH, DEPTH_NAME, DEPTH_RANGE, DEPTH_DEFAULT),
        number_param(TENSION, TENSION_NAME, TENSION_RANGE, TENSION_DEFAULT),
        percent_param(OFFSET, OFFSET_NAME, OFFSET_RANGE, OFFSET_DEFAULT),
        ms_linear_param(ATTACK, ATTACK_NAME, ATTACK_RANGE, ATTACK_DEFAULT),
        ms_linear_param(RELEASE, RELEASE_NAME, RELEASE_RANGE, RELEASE_DEFAULT),
        db_param(
            THRESHOLD,
            THRESHOLD_NAME,
            THRESHOLD_RANGE,
            THRESHOLD_DEFAULT,
        ),
    ];
    for (index, (names, defaults)) in POINT_NAMES.iter().zip(POINT_DEFAULTS).enumerate() {
        for (field, (name, default)) in names.iter().zip(defaults).enumerate() {
            list.push(percent_param(
                point_id(index, field as u32),
                name,
                POINT_RANGE,
                default,
            ));
        }
    }
    list
}

pub(super) struct Ducker {
    rate: f64,
    sidechain: bool,
    cycle_beats: f64,
    depth: f32,
    offset: f64,
    attack_ms: f64,
    release_ms: f64,
    attack: f32,
    release: f32,
    threshold: f32,
    curve: DuckCurve,
    /// Custom points as set, before sorting.
    points: [[f32; 2]; CUSTOM_POINTS],
    /// Beat counter of Tempo mode.
    beat: f64,
    last_position: f64,
    was_playing: bool,
    /// Phase of the running cycle in Sidechain mode, or `None` when idle.
    triggered: Option<f64>,
    armed: bool,
    key_release: f32,
    key: f32,
    /// Smoothed volume.
    gain: f32,
    tap: Arc<GainTap>,
}

impl Ducker {
    pub(super) fn new(tap: Arc<GainTap>) -> Self {
        let curve = DuckCurve::default();
        let mut ducker = Self {
            rate: DEFAULT_SAMPLE_RATE,
            sidechain: false,
            cycle_beats: RATE_BEATS[RATE_DEFAULT],
            depth: DEPTH_DEFAULT as f32,
            offset: OFFSET_DEFAULT,
            attack_ms: ATTACK_DEFAULT,
            release_ms: RELEASE_DEFAULT,
            attack: 0.0,
            release: 0.0,
            threshold: db_to_lin(THRESHOLD_DEFAULT as f32),
            curve,
            points: POINT_DEFAULTS.map(|[time, level]| [time as f32, level as f32]),
            beat: 0.0,
            last_position: 0.0,
            was_playing: false,
            triggered: None,
            armed: true,
            key_release: 0.0,
            key: 0.0,
            gain: 1.0,
            tap,
        };
        ducker.update();
        ducker
    }

    fn update(&mut self) {
        // A zero time is an instant move.
        let coef = |ms: f64, rate: f64| if ms > 0.0 { time_coef(ms, rate) } else { 0.0 };
        self.attack = coef(self.attack_ms, self.rate);
        self.release = coef(self.release_ms, self.rate);
        self.key_release = time_coef(KEY_RELEASE_MS, self.rate);
        self.curve.points = self.points;
        self.curve.sort();
    }

    /// Follows the host clock at block starts and runs free otherwise.
    fn sync(&mut self, transport: &TransportInfo) {
        let moved = transport.position_beats != self.last_position;
        if transport.playing && (moved || !self.was_playing) {
            self.beat = transport.position_beats;
        }
        self.last_position = transport.position_beats;
        self.was_playing = transport.playing;
    }

    /// Cycle phase now, or `None` when Sidechain mode is idle.
    fn phase(&self) -> Option<f64> {
        if self.sidechain {
            self.triggered
        } else {
            Some((self.beat / self.cycle_beats - self.offset).rem_euclid(1.0))
        }
    }

    /// Sidechain mode: follows the key and starts a cycle on a new hit.
    #[inline]
    fn listen(&mut self, key: f32) {
        self.key = if key > self.key {
            key
        } else {
            key + (self.key - key) * self.key_release
        };
        if self.armed && self.key >= self.threshold {
            self.armed = false;
            self.triggered = Some(self.offset);
        } else if self.key < self.threshold * db_to_lin(-REARM_DB) {
            self.armed = true;
        }
    }

    /// Moves one frame on: the beat counter and any triggered cycle.
    #[inline]
    fn advance(&mut self, cycles_per_frame: f64, beats_per_frame: f64) {
        self.beat += beats_per_frame;
        if let Some(phase) = self.triggered {
            let next = phase + cycles_per_frame;
            self.triggered = (next < 1.0).then_some(next);
        }
    }
}

impl Effect for Ducker {
    fn prepare(&mut self, sample_rate: f64, _max_block_frames: usize) {
        self.rate = sample_rate;
        self.update();
        self.reset();
    }

    fn reset(&mut self) {
        self.triggered = None;
        self.armed = true;
        self.key = 0.0;
        self.gain = 1.0;
        self.tap.set_cycle(None);
        self.tap.set_meter(0, 0.0);
    }

    fn set_param(&mut self, id: u32, value: f64) {
        let clamp = |range: (f64, f64)| value.clamp(range.0, range.1);
        let index = |labels: &[&str]| value.round().clamp(0.0, (labels.len() - 1) as f64) as usize;
        match id {
            MODE => {
                self.sidechain = is_external(value, MODE_SIDECHAIN);
                self.triggered = None;
            }
            RATE => self.cycle_beats = RATE_BEATS[index(RATE_LABELS)],
            SHAPE => self.curve.shape = index(SHAPE_LABELS),
            DEPTH => self.depth = clamp(DEPTH_RANGE) as f32,
            TENSION => self.curve.tension = clamp(TENSION_RANGE) as f32,
            OFFSET => self.offset = clamp(OFFSET_RANGE),
            ATTACK => self.attack_ms = clamp(ATTACK_RANGE),
            RELEASE => self.release_ms = clamp(RELEASE_RANGE),
            THRESHOLD => self.threshold = db_to_lin(clamp(THRESHOLD_RANGE) as f32),
            _ => {
                let Some(offset) = id.checked_sub(POINT_BASE) else {
                    return;
                };
                let point = (offset / POINT_STRIDE) as usize;
                let field = (offset % POINT_STRIDE) as usize;
                let Some(slot) = self.points.get_mut(point) else {
                    return;
                };
                slot[field] = clamp(POINT_RANGE) as f32;
            }
        }
        self.update();
    }

    fn render(
        &mut self,
        inputs: [&[f32]; CHANNELS],
        outputs: [&mut [f32]; CHANNELS],
        transport: &TransportInfo,
    ) {
        self.render_keyed(inputs, outputs, None, transport);
    }

    fn render_keyed(
        &mut self,
        inputs: [&[f32]; CHANNELS],
        outputs: [&mut [f32]; CHANNELS],
        sidechain: Option<[&[f32]; CHANNELS]>,
        transport: &TransportInfo,
    ) {
        self.sync(transport);
        let tempo = if transport.tempo > 0.0 {
            transport.tempo
        } else {
            FALLBACK_TEMPO
        };
        let beats_per_frame = tempo / SECONDS_PER_MINUTE / self.rate;
        let cycles_per_frame = beats_per_frame / self.cycle_beats;
        let [in_left, in_right] = inputs;
        let [out_left, out_right] = outputs;
        let mut lowest = 1.0_f32;
        for (frame, (left, right)) in in_left.iter().zip(in_right).enumerate() {
            if self.sidechain {
                self.listen(detector_level(true, sidechain, frame, 0.0, 0.0));
            }
            let level = self
                .phase()
                .map_or(1.0, |phase| self.curve.level(phase as f32));
            self.advance(cycles_per_frame, beats_per_frame);
            let target = 1.0 - self.depth * (1.0 - level);
            let coef = if target < self.gain {
                self.attack
            } else {
                self.release
            };
            self.gain = target + (self.gain - target) * coef;
            lowest = lowest.min(self.gain);
            out_left[frame] = left * self.gain;
            out_right[frame] = right * self.gain;
        }
        self.tap.set_meter(0, lin_to_db(lowest));
        self.tap.set_cycle(self.phase().map(|phase| phase as f32));
    }

    fn sidechain_input(&self) -> bool {
        true
    }

    fn take_reduction_db(&mut self) -> f32 {
        -self.tap.meter(0)
    }
}
