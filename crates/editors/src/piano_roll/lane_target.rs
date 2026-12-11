//! Note property shown and edited in the event lane under the piano roll.

use studio_core::Note;

use super::config::{
    LANE_MOD_X_LABEL, LANE_MOD_Y_LABEL, LANE_PAN_LABEL, LANE_RELEASE_LABEL, LANE_VELOCITY_LABEL,
};

/// A note property with a 0 to 1 lane value, FL's event editor targets.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum LaneTarget {
    /// Note-on velocity.
    #[default]
    Velocity,
    /// Stereo position; the lane middle is center.
    Pan,
    /// Note-off velocity.
    Release,
    /// Modulation X.
    ModX,
    /// Modulation Y.
    ModY,
}

impl LaneTarget {
    /// Every target in the order Shift+F cycles through them.
    pub(crate) const ALL: [Self; 5] = [
        Self::Velocity,
        Self::Pan,
        Self::Release,
        Self::ModX,
        Self::ModY,
    ];

    /// Name shown in the lane header and the target menu.
    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Velocity => LANE_VELOCITY_LABEL,
            Self::Pan => LANE_PAN_LABEL,
            Self::Release => LANE_RELEASE_LABEL,
            Self::ModX => LANE_MOD_X_LABEL,
            Self::ModY => LANE_MOD_Y_LABEL,
        }
    }

    /// The target after this one, wrapping around.
    pub(crate) fn next(self) -> Self {
        let index = Self::ALL
            .iter()
            .position(|target| *target == self)
            .unwrap_or(0);
        Self::ALL[(index + 1) % Self::ALL.len()]
    }

    /// The note's value as a lane height, 0 to 1.
    pub(crate) fn value(self, note: Note) -> f32 {
        match self {
            Self::Velocity => note.velocity,
            Self::Pan => (note.pan + 1.0) / 2.0,
            Self::Release => note.expr.release,
            Self::ModX => note.expr.mod_x,
            Self::ModY => note.expr.mod_y,
        }
    }

    /// The note with its value set from a lane height, clamped to 0 to 1.
    pub(crate) fn with_value(self, mut note: Note, value: f32) -> Note {
        let value = value.clamp(0.0, 1.0);
        match self {
            Self::Velocity => note.velocity = value,
            Self::Pan => note.pan = value * 2.0 - 1.0,
            Self::Release => note.expr.release = value,
            Self::ModX => note.expr.mod_x = value,
            Self::ModY => note.expr.mod_y = value,
        }
        note
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use studio_core::{NoteExpression, NoteId, Tick};

    fn note() -> Note {
        Note {
            id: NoteId(1),
            start: Tick(0),
            length: Tick(24),
            key: 60,
            velocity: 0.8,
            pan: 0.0,
            muted: false,
            expr: NoteExpression::default(),
        }
    }

    #[test]
    fn pan_maps_center_to_the_lane_middle() {
        assert_eq!(LaneTarget::Pan.value(note()), 0.5);
        assert_eq!(LaneTarget::Pan.with_value(note(), 1.0).pan, 1.0);
        assert_eq!(LaneTarget::Pan.with_value(note(), 0.0).pan, -1.0);
    }

    #[test]
    fn every_target_round_trips_and_clamps() {
        for target in LaneTarget::ALL {
            let changed = target.with_value(note(), 0.25);
            assert_eq!(target.value(changed), 0.25, "{target:?}");
            assert_eq!(target.value(target.with_value(note(), 2.0)), 1.0);
        }
    }

    #[test]
    fn next_cycles_through_every_target() {
        let mut target = LaneTarget::Velocity;
        for _ in 0..LaneTarget::ALL.len() {
            target = target.next();
        }
        assert_eq!(target, LaneTarget::Velocity);
    }
}
