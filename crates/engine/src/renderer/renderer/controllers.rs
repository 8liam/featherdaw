//! Internal controllers: each computes its outputs once per mixed stretch,
//! in every mode, and drives its linked targets. Allocation free.

use studio_core::{
    AutomationScale, FormulaInputs, MAX_PEAK_CONTROLLERS, RenderController, RenderControllerKind,
    SECONDS_PER_MINUTE, eval_ops, formula_output, lfo_wave, link_knob, peak_output, value_at,
};

use super::Renderer;
use crate::config::MILLIS_PER_SECOND;
use crate::voice::rules::NoteTap;

/// What a controller remembers between stretches.
#[derive(Debug, Clone, Copy)]
pub(crate) struct ControllerState {
    /// Peak follower level, 0.0 to 1.0.
    follower: f32,
    /// LFO phase in cycles, 0.0 to 1.0.
    phase: f64,
    /// Envelope position in ticks from the last note start. Infinite before
    /// the first note, which reads the envelope's last value.
    position: f64,
    /// Note count of the source channel when the envelope last restarted.
    seen: u32,
}

impl Default for ControllerState {
    fn default() -> Self {
        Self {
            follower: 0.0,
            phase: 0.0,
            position: f64::INFINITY,
            seen: 0,
        }
    }
}

/// Share of the old follower level kept after `frames`, for a rise or fall
/// time in milliseconds. Zero time follows at once.
fn follow_coef(time_ms: f32, frames: usize, sample_rate: u32) -> f32 {
    if time_ms <= 0.0 {
        return 0.0;
    }
    let time_frames = time_ms / MILLIS_PER_SECOND * sample_rate as f32;
    (-(frames as f32) / time_frames).exp()
}

/// The clock a stretch of controllers reads.
#[derive(Debug, Clone, Copy)]
struct Clock {
    frames: usize,
    sample_rate: u32,
    seconds: f64,
    /// Seconds since the engine started, at the end of the stretch.
    time: f64,
    /// Playhead in beats.
    beat: f64,
    /// Beats per second at the current tempo.
    beats_per_second: f64,
    ticks: f64,
    playing: bool,
}

/// Outputs 0 and 1 of a controller, before its LFO.
fn outputs(
    controller: &RenderController,
    state: &mut ControllerState,
    level: f32,
    taps: &[NoteTap],
    clock: &Clock,
) -> [f32; 2] {
    let tap = |channel: Option<u32>| channel.and_then(|channel| taps.get(channel as usize));
    match &controller.kind {
        RenderControllerKind::Peak {
            base,
            volume,
            tension,
            attack_ms,
            release_ms,
            ..
        } => {
            let previous = state.follower;
            let time = if level > previous {
                *attack_ms
            } else {
                *release_ms
            };
            let coef = follow_coef(time, clock.frames, clock.sample_rate);
            state.follower = level + (previous - level) * coef;
            [peak_output(*base, *volume, *tension, state.follower), 0.0]
        }
        RenderControllerKind::Envelope {
            channel,
            points,
            sustain,
        } => {
            if let Some(tap) = tap(*channel) {
                if tap.count != state.seen {
                    state.seen = tap.count;
                    state.position = 0.0;
                }
                let mut next = state.position + clock.ticks;
                let hold = sustain
                    .and_then(|index| points.get(index))
                    .map(|point| point.time.0 as f64);
                if let Some(hold) = hold
                    && tap.held
                    && state.position <= hold
                {
                    next = next.min(hold);
                }
                state.position = next;
            }
            [value_at(points, state.position).unwrap_or(0.0), 0.0]
        }
        RenderControllerKind::Keyboard {
            channel,
            key_low,
            key_high,
        } => match tap(*channel).filter(|tap| tap.count > 0) {
            Some(tap) => {
                let span = f32::from(key_high.saturating_sub(*key_low).max(1));
                let pitch = (f32::from(tap.key) - f32::from(*key_low)) / span;
                [pitch.clamp(0.0, 1.0), tap.velocity.clamp(0.0, 1.0)]
            }
            None => [0.0, 0.0],
        },
        RenderControllerKind::Formula { ops, inputs } => {
            let values = FormulaInputs {
                a: f64::from(inputs[0]),
                b: f64::from(inputs[1]),
                c: f64::from(inputs[2]),
                time: clock.time,
                beat: clock.beat,
            };
            [formula_output(eval_ops(ops, &values)), 0.0]
        }
        RenderControllerKind::Xy { x, y } => [*x, *y],
    }
}

/// Moves the LFO by a stretch and adds it to `output`. A synced LFO follows
/// the playhead while the song plays and runs at the tempo otherwise.
fn add_lfo(
    controller: &RenderController,
    state: &mut ControllerState,
    output: f32,
    clock: &Clock,
) -> f32 {
    let lfo = &controller.lfo;
    if lfo.amount == 0.0 {
        return output;
    }
    let phase = match lfo.sync_beats {
        Some(beats) if clock.playing => clock.beat / f64::from(beats),
        Some(beats) => state.phase + clock.seconds * clock.beats_per_second / f64::from(beats),
        None => state.phase + clock.seconds * f64::from(lfo.speed_hz),
    };
    state.phase = phase.rem_euclid(1.0);
    (output + lfo.amount * lfo_wave(lfo.shape, state.phase)).clamp(0.0, 1.0)
}

impl Renderer {
    /// Moves every controller by the stretch just mixed and drives its
    /// targets. Values take effect from the next stretch.
    pub(super) fn follow_controllers(&mut self, frames: usize) {
        let seconds = frames as f64 / f64::from(self.sample_rate);
        self.clock += seconds;
        let frames_per_tick = self.transport.frames_per_tick();
        let clock = Clock {
            frames,
            sample_rate: self.sample_rate,
            seconds,
            time: self.clock,
            beat: self.transport_info().position_beats,
            beats_per_second: self.transport.tempo().0 / SECONDS_PER_MINUTE,
            ticks: if frames_per_tick > 0.0 {
                frames as f64 / frames_per_tick
            } else {
                0.0
            },
            playing: self.transport.playing,
        };
        for tap in &mut self.rules.taps {
            tap.advance(frames as u64);
        }
        let count = self.song.controllers.len().min(MAX_PEAK_CONTROLLERS);
        let mut gains = false;
        for index in 0..count {
            let controller = &self.song.controllers[index];
            let level = match controller.kind {
                RenderControllerKind::Peak { source, .. } => {
                    self.mixer.level(usize::from(source)).clamp(0.0, 1.0)
                }
                _ => 0.0,
            };
            let state = &mut self.controller_state[index];
            let mut values = outputs(controller, state, level, &self.rules.taps, &clock);
            values[0] = add_lfo(controller, state, values[0], &clock);
            for target in 0..self.song.controllers[index].targets.len() {
                let driven = &self.song.controllers[index].targets[target];
                let output = values
                    .get(usize::from(driven.output))
                    .copied()
                    .unwrap_or(0.0);
                let knob = link_knob(driven.min, driven.max, driven.curve, output);
                let value = driven.scale.to_plain(knob);
                let default = match &driven.scale {
                    AutomationScale::Param(descriptor) => Some(descriptor.default),
                    AutomationScale::Linear { .. } => None,
                };
                let target = driven.target;
                if self.remember(target, value, default) {
                    gains |= self.drive(target, value, 0);
                }
            }
        }
        if gains {
            self.voices.refresh_gains(&self.song.channels);
            self.refresh_instrument_gains(false);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::follow_coef;

    #[test]
    fn the_follower_coefficient_falls_with_time_and_zero_is_instant() {
        assert_eq!(follow_coef(0.0, 256, 48_000), 0.0);
        let fast = follow_coef(1.0, 256, 48_000);
        let slow = follow_coef(100.0, 256, 48_000);
        assert!(fast < slow && slow < 1.0, "{fast} {slow}");
    }
}
