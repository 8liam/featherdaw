//! Distances of the panel magnet, in logical pixels.

/// How close an edge comes to another before it sticks.
pub(super) const SNAP_DISTANCE: f32 = 10.0;
/// How close the pointer comes to the side of the room to ask for a half. The
/// last pixel of a screen reports a position just short of the edge.
pub(super) const ZONE_REACH: f32 = 2.0;
/// Share of the room's height at the top and the bottom that asks for a
/// quarter instead of a half.
pub(super) const QUARTER_SHARE: f32 = 0.25;
/// Part of the grab area that always stays in the room.
pub(super) const REACH: f32 = 24.0;
/// Halves of a side.
pub(super) const HALF: f32 = 0.5;
