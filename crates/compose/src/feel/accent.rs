//! Metric accents and the per-genre feel lookup.

use crate::genre::Genre;
use crate::groove::Humanize;

use super::config::*;
use super::types::{Dynamics, GenreFeel, MetricLevel};

impl MetricLevel {
    /// The level of a sixteenth step, counted from the bar start of a 4/4 bar.
    pub fn of_step(step: u32) -> Self {
        let in_bar = step % STEPS_PER_BAR;
        if in_bar == 0 {
            Self::Downbeat
        } else if in_bar % HALF_BAR == STEPS_PER_BEAT {
            Self::Backbeat
        } else if in_bar.is_multiple_of(STEPS_PER_BEAT) {
            Self::Beat
        } else if in_bar.is_multiple_of(EIGHTH) {
            Self::Offbeat
        } else {
            Self::Sixteenth
        }
    }

    /// Loudness share, 1.0 on the downbeat.
    pub fn weight(self) -> f32 {
        let index = match self {
            Self::Downbeat => 0,
            Self::Backbeat => 1,
            Self::Beat => 2,
            Self::Offbeat => 3,
            Self::Sixteenth => 4,
        };
        METRIC_WEIGHTS[index]
    }
}

impl Dynamics {
    /// The velocity of a note at `step` whose written strength is `share`
    /// (1.0 accent, lower for softer hits). Weak steps lose up to
    /// `accent_depth` of the metric drop; the result stays in `floor..=1.0`.
    pub fn velocity(self, share: f32, step: u32) -> f32 {
        let drop = 1.0 - MetricLevel::of_step(step).weight();
        let metric = 1.0 - drop * self.accent_depth.clamp(0.0, 1.0);
        (self.peak * share.clamp(0.0, 1.0) * metric).clamp(self.floor.clamp(0.0, 1.0), 1.0)
    }
}

/// How the genre is usually played.
pub fn genre_feel(genre: Genre) -> GenreFeel {
    genre_table(genre)
}

/// Dynamics of the genre, or neutral ones.
pub fn dynamics_for(genre: Option<Genre>) -> Dynamics {
    genre.map_or(NEUTRAL_DYNAMICS, |genre| genre_feel(genre).dynamics)
}

/// The humanize amount to use: the caller's, else the genre's subtle default,
/// else a neutral subtle one. Always seeded by `seed`.
pub fn default_humanize(given: Option<Humanize>, genre: Option<Genre>, seed: u64) -> Humanize {
    given.unwrap_or_else(|| match genre {
        Some(genre) => {
            let feel = genre_feel(genre);
            Humanize {
                seed,
                timing_ticks: feel.timing_ticks,
                velocity: feel.velocity_jitter,
            }
        }
        None => Humanize {
            seed,
            timing_ticks: SUBTLE_TIMING_TICKS,
            velocity: SUBTLE_VELOCITY,
        },
    })
}
