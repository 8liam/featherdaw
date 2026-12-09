//! Mixer strips, routing and summing.

use studio_core::{MAX_EFFECT_SLOTS, MAX_MIXER_TRACKS, RenderMixerTrack, StereoPeak};
use studio_utils::gain::pan_law;

use super::meter::{decay_over, fall_stereo};
use super::smoothing::{Smoothed, ramp_frames};
use crate::config::{MASTER_TRACK, OUTPUT_CHANNELS};
use crate::processors::rack::ProcessorRack;

#[derive(Clone, Copy)]
struct Strip {
    settings: RenderMixerTrack,
    left: Smoothed,
    right: Smoothed,
    meter: StereoPeak,
}

const UNITY: RenderMixerTrack = RenderMixerTrack {
    volume: 1.0,
    pan: 0.0,
    muted: false,
    solo: false,
    route_to: 0,
    effects: [None; MAX_EFFECT_SLOTS],
};

/// Preallocated stereo buses for every mixer track. `RenderSong::mixer` is
/// indexed by mixer track number; the processing order is derived here.
pub(crate) struct Mixer {
    strips: [Strip; MAX_MIXER_TRACKS],
    buses: Vec<f32>,
    bus_len: usize,
    count: usize,
    order: [usize; MAX_MIXER_TRACKS],
    sample_rate: u32,
    ramp: u32,
}

impl Mixer {
    pub(crate) fn new(sample_rate: u32, max_block_frames: usize) -> Self {
        let bus_len = max_block_frames * OUTPUT_CHANNELS;
        let mut mixer = Self {
            strips: [Strip {
                settings: UNITY,
                left: Smoothed::default(),
                right: Smoothed::default(),
                meter: StereoPeak::default(),
            }; MAX_MIXER_TRACKS],
            buses: vec![0.0; bus_len * MAX_MIXER_TRACKS],
            bus_len,
            count: 1,
            order: [MASTER_TRACK; MAX_MIXER_TRACKS],
            sample_rate,
            ramp: ramp_frames(sample_rate),
        };
        mixer.load(&[], true);
        mixer
    }

    /// Takes over the strips of a new song. `snap` skips the ramps.
    pub(crate) fn load(&mut self, tracks: &[RenderMixerTrack], snap: bool) {
        self.count = tracks.len().clamp(1, MAX_MIXER_TRACKS);
        for (index, strip) in self.strips.iter_mut().enumerate() {
            strip.settings = tracks.get(index).copied().unwrap_or(UNITY);
        }
        self.route();
        self.update_targets(snap);
    }

    pub(crate) fn settings(&self, track: usize) -> Option<&RenderMixerTrack> {
        self.strips.get(track).map(|strip| &strip.settings)
    }

    /// Applies a live change.
    pub(crate) fn edit(&mut self, track: usize, change: impl FnOnce(&mut RenderMixerTrack)) {
        if track < self.count {
            change(&mut self.strips[track].settings);
            self.update_targets(false);
        }
    }

    /// The bus a source routed to `track` writes into. Unknown tracks use master.
    pub(crate) fn bus_index(&self, track: u16) -> usize {
        let index = usize::from(track);
        if index < self.count {
            index
        } else {
            MASTER_TRACK
        }
    }

    /// `frames` of a track's bus, starting at `offset`.
    pub(crate) fn bus(&mut self, track: usize, offset: usize, frames: usize) -> &mut [f32] {
        let start = track * self.bus_len + offset * OUTPUT_CHANNELS;
        &mut self.buses[start..start + frames * OUTPUT_CHANNELS]
    }

    pub(crate) fn clear(&mut self, frames: usize) {
        for track in 0..self.count {
            self.bus(track, 0, frames).fill(0.0);
        }
    }

    /// Runs every strip, effects first, and writes the master into `out`.
    pub(crate) fn process(
        &mut self,
        out: &mut [f32],
        offset: usize,
        processors: &mut ProcessorRack,
    ) {
        let frames = out.len() / OUTPUT_CHANNELS;
        let decay = decay_over(frames, self.sample_rate);
        let len = frames * OUTPUT_CHANNELS;
        for position in 0..self.count {
            let track = self.order[position];
            let target = usize::from(self.strips[track].settings.route_to);
            let effects = self.strips[track].settings.effects;
            let strip = &mut self.strips[track];
            let mut peak = StereoPeak::default();
            let start = track * self.bus_len + offset * OUTPUT_CHANNELS;
            let bus = &mut self.buses[start..start + len];
            for effect in effects.iter().flatten() {
                processors.run_effect(effect.slot, effect.mix, bus);
            }
            for frame in bus.as_chunks_mut::<OUTPUT_CHANNELS>().0 {
                frame[0] *= strip.left.tick();
                frame[1] *= strip.right.tick();
                peak.left = peak.left.max(frame[0].abs());
                peak.right = peak.right.max(frame[1].abs());
            }
            strip.meter = fall_stereo(strip.meter, peak, decay);
            if track == MASTER_TRACK {
                out.copy_from_slice(&self.buses[start..start + len]);
            } else {
                let destination = target * self.bus_len + offset * OUTPUT_CHANNELS;
                for index in 0..len {
                    self.buses[destination + index] += self.buses[start + index];
                }
            }
        }
        for strip in &mut self.strips[self.count..] {
            strip.meter = fall_stereo(strip.meter, StereoPeak::default(), decay);
        }
    }

    pub(crate) fn meters(&self, meters: &mut [StereoPeak; MAX_MIXER_TRACKS]) {
        for (meter, strip) in meters.iter_mut().zip(&self.strips) {
            *meter = strip.meter;
        }
    }

    /// Orders tracks so each one runs before its destination, master last.
    /// A destination that is missing or part of a loop is replaced by master.
    fn route(&mut self) {
        for track in 1..self.count {
            let direct = usize::from(self.strips[track].settings.route_to);
            let mut at = track;
            for _ in 0..self.count {
                if at == MASTER_TRACK {
                    break;
                }
                let next = usize::from(self.strips[at].settings.route_to);
                at = if next < self.count {
                    next
                } else {
                    MASTER_TRACK
                };
            }
            if at != MASTER_TRACK || direct >= self.count {
                self.strips[track].settings.route_to = MASTER_TRACK as u16;
            }
        }
        // Every path now ends at master.
        let mut depth = [0_usize; MAX_MIXER_TRACKS];
        for (track, hops) in depth.iter_mut().enumerate().take(self.count) {
            let mut at = track;
            while at != MASTER_TRACK {
                at = usize::from(self.strips[at].settings.route_to);
                *hops += 1;
            }
        }
        let mut position = 0;
        for level in (0..self.count).rev() {
            for (track, _) in depth[..self.count]
                .iter()
                .enumerate()
                .filter(|(_, hops)| **hops == level)
            {
                self.order[position] = track;
                position += 1;
            }
        }
    }

    /// FL solo: soloed inserts stay audible, along with everything that feeds
    /// them and everything they feed.
    fn audible(&self) -> [bool; MAX_MIXER_TRACKS] {
        let soloed = |track: usize| track != MASTER_TRACK && self.strips[track].settings.solo;
        if !(1..self.count).any(soloed) {
            return [true; MAX_MIXER_TRACKS];
        }
        let next = |track: usize| usize::from(self.strips[track].settings.route_to);
        let mut audible = [false; MAX_MIXER_TRACKS];
        audible[MASTER_TRACK] = true;
        for track in 1..self.count {
            let mut at = track;
            while at != MASTER_TRACK {
                if soloed(at) {
                    audible[track] = true;
                }
                at = next(at);
            }
            if soloed(track) {
                let mut at = track;
                while at != MASTER_TRACK {
                    audible[at] = true;
                    at = next(at);
                }
            }
        }
        audible
    }

    fn update_targets(&mut self, snap: bool) {
        let audible = self.audible();
        let ramp = self.ramp;
        for (strip, audible) in self.strips.iter_mut().zip(audible) {
            let settings = strip.settings;
            let gain = if settings.muted || !audible {
                0.0
            } else {
                settings.volume.max(0.0)
            };
            // Constant power, scaled so a centered strip passes audio unchanged.
            // The -3 dB of a centered pan is applied once, at the sampler voice.
            let (left, right) = pan_law(settings.pan);
            let (left, right) = (
                gain * left * std::f32::consts::SQRT_2,
                gain * right * std::f32::consts::SQRT_2,
            );
            if snap {
                strip.left.snap(left);
                strip.right.snap(right);
            } else {
                strip.left.set_target(left, ramp);
                strip.right.set_target(right, ramp);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn track(route_to: u16, solo: bool) -> RenderMixerTrack {
        RenderMixerTrack {
            route_to,
            effects: Default::default(),
            solo,
            ..UNITY
        }
    }

    #[test]
    fn sources_run_before_destinations() {
        let mut mixer = Mixer::new(48_000, 8);
        // 3 feeds 2, 2 feeds 1, 1 feeds master.
        mixer.load(
            &[
                track(0, false),
                track(0, false),
                track(1, false),
                track(2, false),
            ],
            true,
        );
        assert_eq!(mixer.order[..4], [3, 2, 1, 0]);
    }

    #[test]
    fn loops_and_missing_destinations_go_to_master() {
        let mut mixer = Mixer::new(48_000, 8);
        mixer.load(
            &[
                track(0, false),
                track(2, false),
                track(1, false),
                track(9, false),
            ],
            true,
        );
        assert_eq!(mixer.order[3], MASTER_TRACK);
        assert_eq!(mixer.strips[3].settings.route_to, 0);
        assert!(mixer.strips[1].settings.route_to == 0 || mixer.strips[2].settings.route_to == 0);
    }

    #[test]
    fn solo_keeps_the_routing_chain() {
        let mut mixer = Mixer::new(48_000, 8);
        // 1 -> 2 (soloed) -> 3 -> master, 4 -> master.
        mixer.load(
            &[
                track(0, false),
                track(2, false),
                track(3, true),
                track(0, false),
                track(0, false),
            ],
            true,
        );
        assert_eq!(mixer.audible()[..5], [true, true, true, true, false]);
    }
}
