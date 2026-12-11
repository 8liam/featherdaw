//! Peak controllers: each follows the level of a mixer track and drives its
//! targets with it, once per mixed stretch, in every mode.

use studio_core::{AutomationScale, MAX_PEAK_CONTROLLERS, peak_output};

use super::Renderer;
use crate::config::MILLIS_PER_SECOND;

/// Share of the old follower level kept after `frames`, for a rise or fall
/// time in milliseconds. Zero time follows at once.
fn follow_coef(time_ms: f32, frames: usize, sample_rate: u32) -> f32 {
    if time_ms <= 0.0 {
        return 0.0;
    }
    let time_frames = time_ms / MILLIS_PER_SECOND * sample_rate as f32;
    (-(frames as f32) / time_frames).exp()
}

impl Renderer {
    /// Moves every peak controller's follower by the stretch just mixed and
    /// drives its targets. Values take effect from the next stretch.
    pub(super) fn follow_controllers(&mut self, frames: usize) {
        let count = self.song.controllers.len().min(MAX_PEAK_CONTROLLERS);
        let mut gains = false;
        for index in 0..count {
            let controller = &self.song.controllers[index];
            let level = self
                .mixer
                .level(usize::from(controller.source))
                .clamp(0.0, 1.0);
            let previous = self.peaks[index];
            let time = if level > previous {
                controller.attack_ms
            } else {
                controller.release_ms
            };
            let coef = follow_coef(time, frames, self.sample_rate);
            let follower = level + (previous - level) * coef;
            self.peaks[index] = follower;
            let output = f64::from(peak_output(
                controller.base,
                controller.volume,
                controller.tension,
                follower,
            ));
            for target in 0..self.song.controllers[index].targets.len() {
                let driven = &self.song.controllers[index].targets[target];
                let value = driven.scale.to_plain(output);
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
