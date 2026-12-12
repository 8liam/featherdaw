//! Mixer routing and track-state glyphs.

use crate::fl_icon::types::{Ink, Shape};

pub(super) const INSERT: &[Shape] = &[
    Shape::Line(&[[6.0, 2.5], [6.0, 13.5]]),
    Shape::Rect([3.5, 7.0], [8.5, 9.0], Ink::Fill),
    Shape::Rect([10.5, 2.5], [13.0, 13.5], Ink::Stroke),
    Shape::Rect([10.5, 8.0], [13.0, 13.5], Ink::Fill),
];

pub(super) const SEND: &[Shape] = &[
    Shape::Line(&[[2.5, 13.0], [2.5, 8.0], [11.0, 8.0]]),
    Shape::Polygon(&[[10.5, 5.0], [14.0, 8.0], [10.5, 11.0]], Ink::Fill),
];

pub(super) const ROUTE: &[Shape] = &[
    Shape::Line(&[[2.0, 8.0], [10.5, 8.0]]),
    Shape::Polygon(&[[10.0, 4.5], [14.5, 8.0], [10.0, 11.5]], Ink::Fill),
];

pub(super) const FX_SLOT: &[Shape] = &[
    Shape::Rect([1.5, 5.0], [14.5, 11.0], Ink::Stroke),
    Shape::Circle([4.5, 8.0], 1.2, Ink::Fill),
    Shape::Line(&[[7.0, 8.0], [12.5, 8.0]]),
];

pub(super) const SOLO: &[Shape] = &[
    Shape::Arc([8.0, 9.0], 5.5, 180.0, 360.0),
    Shape::Rect([2.0, 9.0], [4.5, 14.0], Ink::Fill),
    Shape::Rect([11.5, 9.0], [14.0, 14.0], Ink::Fill),
];

pub(super) const ARM_RECORD: &[Shape] = &[
    Shape::Circle([8.0, 8.0], 6.0, Ink::Stroke),
    Shape::Circle([8.0, 8.0], 3.5, Ink::Fill),
];
