//! Musical time types.

use serde::{Deserialize, Serialize};

use crate::config::{
    DEFAULT_DENOMINATOR, DEFAULT_NUMERATOR, DEFAULT_TEMPO, TEMPO_MAX, TEMPO_MIN,
    TIME_SIGNATURE_DENOMINATOR_MAX, TIME_SIGNATURE_NUMERATOR_MAX,
};

/// A position or length in PPQ ticks.
#[derive(
    Debug, Clone, Copy, Default, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize,
)]
pub struct Tick(pub u64);

impl Tick {
    /// The start of a song or pattern.
    pub const ZERO: Self = Self(0);

    /// Adds two tick values without overflowing.
    pub fn saturating_add(self, other: Self) -> Self {
        Self(self.0.saturating_add(other.0))
    }

    /// Subtracts without going below zero.
    pub fn saturating_sub(self, other: Self) -> Self {
        Self(self.0.saturating_sub(other.0))
    }
}

/// Tempo in beats per minute.
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd, Serialize, Deserialize)]
pub struct Bpm(pub f64);

impl Bpm {
    /// This tempo limited to `TEMPO_MIN..=TEMPO_MAX`. A NaN becomes the default.
    pub fn clamped(self) -> Self {
        if self.0.is_nan() {
            Self::default()
        } else {
            Self(self.0.clamp(TEMPO_MIN, TEMPO_MAX))
        }
    }
}

impl Default for Bpm {
    fn default() -> Self {
        Self(DEFAULT_TEMPO)
    }
}

/// Beats per bar over the beat unit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct TimeSignature {
    /// Beats per bar.
    pub numerator: u8,
    /// Note value of one beat.
    pub denominator: u8,
}

impl TimeSignature {
    /// Whether the numerator is 1 to `TIME_SIGNATURE_NUMERATOR_MAX` and the
    /// beat unit a power of two up to `TIME_SIGNATURE_DENOMINATOR_MAX`.
    pub fn is_valid(self) -> bool {
        (1..=TIME_SIGNATURE_NUMERATOR_MAX).contains(&self.numerator)
            && self.denominator.is_power_of_two()
            && self.denominator <= TIME_SIGNATURE_DENOMINATOR_MAX
    }
}

impl Default for TimeSignature {
    fn default() -> Self {
        Self {
            numerator: DEFAULT_NUMERATOR,
            denominator: DEFAULT_DENOMINATOR,
        }
    }
}

/// A position as whole bars, whole beats of the time signature and the
/// ticks left over. All three count from zero.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct BarBeat {
    /// Whole bars.
    pub bar: u64,
    /// Whole beats inside the bar, below the numerator.
    pub beat: u64,
    /// Ticks inside the beat.
    pub tick: u64,
}

/// Grid that edits snap to.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Snap {
    /// No snapping.
    None,
    /// The visible grid line. Editors resolve it from zoom; core treats it as a step.
    Line,
    /// A quarter of a step.
    QuarterStep,
    /// Half a step.
    HalfStep,
    /// One step.
    #[default]
    Step,
    /// One quarter note.
    Beat,
    /// One bar.
    Bar,
}

/// Which way `snap_tick` moves a position that is off the grid.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SnapRound {
    /// Earlier grid position.
    Floor,
    /// Closest grid position, halfway rounds up.
    Nearest,
    /// Later grid position.
    Ceil,
}

/// Whether the transport plays the current pattern or the whole song.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PlayMode {
    /// Loop the current pattern.
    #[default]
    Pattern,
    /// Play the playlist.
    Song,
}
