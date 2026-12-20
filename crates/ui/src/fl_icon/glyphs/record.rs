//! Recording panel glyphs.

use crate::fl_icon::types::{Ink, Shape};

pub(super) const METRONOME: &[Shape] = &[
    Shape::Polygon(
        &[[2.0, 14.0], [6.0, 2.0], [9.0, 2.0], [13.0, 14.0]],
        Ink::Stroke,
    ),
    Shape::Line(&[[7.0, 11.0], [13.0, 3.0]]),
    Shape::Line(&[[10.0, 5.0], [12.0, 6.5]]),
];

pub(super) const WAIT_FOR_INPUT: &[Shape] = &[
    Shape::Line(&[[3.0, 2.0], [13.0, 2.0]]),
    Shape::Line(&[[3.0, 14.0], [13.0, 14.0]]),
    Shape::Line(&[
        [4.0, 2.0],
        [4.27, 3.56],
        [5.01, 4.95],
        [6.07, 6.22],
        [7.34, 7.42],
        [8.66, 8.58],
        [9.93, 9.78],
        [10.99, 11.05],
        [11.73, 12.44],
        [12.0, 14.0],
    ]),
    Shape::Line(&[
        [12.0, 2.0],
        [11.73, 3.56],
        [10.99, 4.95],
        [9.93, 6.22],
        [8.66, 7.42],
        [7.34, 8.58],
        [6.07, 9.78],
        [5.01, 11.05],
        [4.27, 12.44],
        [4.0, 14.0],
    ]),
];

pub(super) const COUNT_IN: &[Shape] = &[
    Shape::Line(&[[6.0, 1.0], [10.0, 1.0]]),
    Shape::Line(&[[8.0, 1.0], [8.0, 3.0]]),
    Shape::Line(&[[12.0, 5.0], [13.5, 3.5]]),
    Shape::Circle([8.0, 9.5], 5.5, Ink::Stroke),
    Shape::Line(&[[7.0, 8.0], [8.5, 7.0], [8.5, 12.0]]),
];

pub(super) const STEP_EDIT: &[Shape] = &[
    Shape::Polygon(
        &[[1.0, 4.0], [4.0, 4.0], [4.0, 9.0], [1.0, 9.0]],
        Ink::Stroke,
    ),
    Shape::Polygon(
        &[[6.5, 4.0], [9.5, 4.0], [9.5, 9.0], [6.5, 9.0]],
        Ink::Stroke,
    ),
    Shape::Polygon(
        &[[12.0, 4.0], [15.0, 4.0], [15.0, 9.0], [12.0, 9.0]],
        Ink::Stroke,
    ),
    Shape::Line(&[[6.0, 12.0], [10.0, 12.0]]),
];

pub(super) const BLEND_RECORD: &[Shape] = &[
    Shape::Line(&[
        [6.0, 3.0],
        [3.0, 3.0],
        [2.74, 3.02],
        [2.48, 3.07],
        [2.23, 3.15],
        [2.0, 3.27],
        [1.78, 3.41],
        [1.59, 3.59],
        [1.41, 3.78],
        [1.27, 4.0],
        [1.15, 4.23],
        [1.07, 4.48],
        [1.02, 4.74],
        [1.0, 5.0],
        [1.0, 11.0],
        [9.0, 11.0],
        [9.0, 8.0],
    ]),
    Shape::Polygon(
        &[[7.0, 5.0], [15.0, 5.0], [15.0, 13.0], [7.0, 13.0]],
        Ink::Stroke,
    ),
    Shape::Line(&[[9.0, 3.0], [9.0, 1.0]]),
    Shape::Line(&[[7.0, 2.0], [11.0, 2.0]]),
];

pub(super) const TYPING_KEYBOARD: &[Shape] = &[
    Shape::Polygon(
        &[[1.0, 3.0], [15.0, 3.0], [15.0, 13.0], [1.0, 13.0]],
        Ink::Stroke,
    ),
    Shape::Circle([3.5, 6.0], 0.75, Ink::Fill),
    Shape::Circle([6.5, 6.0], 0.75, Ink::Fill),
    Shape::Circle([9.5, 6.0], 0.75, Ink::Fill),
    Shape::Circle([12.5, 6.0], 0.75, Ink::Fill),
    Shape::Circle([4.0, 9.0], 0.75, Ink::Fill),
    Shape::Circle([7.0, 9.0], 0.75, Ink::Fill),
    Shape::Circle([10.0, 9.0], 0.75, Ink::Fill),
    Shape::Line(&[[5.0, 11.0], [11.0, 11.0]]),
];

pub(super) const AUTO_SCROLL: &[Shape] = &[
    Shape::Line(&[[2.0, 3.5], [2.0, 12.5]]),
    Shape::Line(&[[4.5, 8.0], [13.0, 8.0]]),
    Shape::Line(&[[10.0, 5.0], [13.0, 8.0], [10.0, 11.0]]),
];
