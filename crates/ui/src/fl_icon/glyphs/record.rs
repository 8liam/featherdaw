//! Recording panel glyphs.

use crate::fl_icon::types::{Ink, Shape};

pub(super) const METRONOME: &[Shape] = &[
    Shape::Polygon(
        &[[3.5, 14.0], [12.5, 14.0], [10.0, 2.0], [6.0, 2.0]],
        Ink::Stroke,
    ),
    Shape::Line(&[[8.0, 11.0], [12.5, 4.0]]),
    Shape::Circle([10.9, 6.5], 1.1, Ink::Fill),
];

pub(super) const WAIT_FOR_INPUT: &[Shape] = &[
    Shape::Line(&[[3.0, 2.0], [13.0, 2.0]]),
    Shape::Line(&[[3.0, 14.0], [13.0, 14.0]]),
    Shape::Polygon(&[[4.5, 2.0], [11.5, 2.0], [8.0, 8.0]], Ink::Stroke),
    Shape::Polygon(&[[8.0, 8.0], [11.5, 14.0], [4.5, 14.0]], Ink::Fill),
];

pub(super) const COUNT_IN: &[Shape] = &[
    Shape::Circle([8.0, 9.0], 5.0, Ink::Stroke),
    Shape::Line(&[[8.0, 9.0], [8.0, 6.0]]),
    Shape::Line(&[[8.0, 9.0], [10.0, 10.5]]),
    Shape::Line(&[[6.0, 1.75], [10.0, 1.75]]),
    Shape::Line(&[[8.0, 1.75], [8.0, 4.0]]),
];

pub(super) const STEP_EDIT: &[Shape] = &[
    Shape::Rect([1.0, 5.0], [4.0, 10.5], Ink::Stroke),
    Shape::Rect([4.75, 5.0], [7.75, 10.5], Ink::Fill),
    Shape::Rect([8.5, 5.0], [11.5, 10.5], Ink::Stroke),
    Shape::Rect([12.25, 5.0], [15.25, 10.5], Ink::Stroke),
    Shape::Line(&[[4.75, 13.0], [7.75, 13.0]]),
];

pub(super) const BLEND_RECORD: &[Shape] = &[
    Shape::Circle([5.75, 8.0], 3.75, Ink::Stroke),
    Shape::Circle([10.25, 8.0], 3.75, Ink::Stroke),
];

pub(super) const TYPING_KEYBOARD: &[Shape] = &[
    Shape::Rect([1.5, 4.0], [14.5, 12.0], Ink::Stroke),
    Shape::Circle([4.25, 6.75], 0.75, Ink::Fill),
    Shape::Circle([6.75, 6.75], 0.75, Ink::Fill),
    Shape::Circle([9.25, 6.75], 0.75, Ink::Fill),
    Shape::Circle([11.75, 6.75], 0.75, Ink::Fill),
    Shape::Line(&[[5.0, 9.5], [11.0, 9.5]]),
];

pub(super) const AUTO_SCROLL: &[Shape] = &[
    Shape::Line(&[[2.0, 3.5], [2.0, 12.5]]),
    Shape::Line(&[[4.5, 8.0], [13.0, 8.0]]),
    Shape::Line(&[[10.0, 5.0], [13.0, 8.0], [10.0, 11.0]]),
];
