//! Transport, loop and file glyphs.

use crate::fl_icon::types::{Ink, Shape};

pub(super) const PLAY: &[Shape] = &[Shape::Polygon(
    &[[4.0, 2.5], [13.5, 8.0], [4.0, 13.5]],
    Ink::Fill,
)];

pub(super) const STOP: &[Shape] = &[Shape::Rect([3.5, 3.5], [12.5, 12.5], Ink::Fill)];

pub(super) const PAUSE: &[Shape] = &[
    Shape::Rect([3.5, 3.0], [6.75, 13.0], Ink::Fill),
    Shape::Rect([9.25, 3.0], [12.5, 13.0], Ink::Fill),
];

pub(super) const RECORD: &[Shape] = &[Shape::Circle([8.0, 8.0], 5.0, Ink::Fill)];

pub(super) const LOOP: &[Shape] = &[
    Shape::Line(&[[2.5, 9.0], [2.5, 5.0], [11.0, 5.0]]),
    Shape::Polygon(&[[10.5, 2.25], [14.0, 5.0], [10.5, 7.75]], Ink::Fill),
    Shape::Line(&[[13.5, 7.0], [13.5, 11.0], [5.0, 11.0]]),
    Shape::Polygon(&[[5.5, 8.25], [2.0, 11.0], [5.5, 13.75]], Ink::Fill),
];

pub(super) const UNDO: &[Shape] = &[
    Shape::Line(&[[5.0, 6.0], [10.0, 6.0]]),
    Shape::Arc([10.0, 9.5], 3.5, 270.0, 450.0),
    Shape::Line(&[[10.0, 13.0], [6.0, 13.0]]),
    Shape::Polygon(&[[5.5, 3.0], [2.0, 6.0], [5.5, 9.0]], Ink::Fill),
];

pub(super) const SAVE: &[Shape] = &[
    Shape::Polygon(
        &[
            [2.5, 2.5],
            [11.5, 2.5],
            [13.5, 4.5],
            [13.5, 13.5],
            [2.5, 13.5],
        ],
        Ink::Stroke,
    ),
    Shape::Rect([5.0, 2.5], [10.5, 6.0], Ink::Fill),
    Shape::Rect([4.75, 9.0], [11.25, 13.5], Ink::Stroke),
];

pub(super) const RENDER: &[Shape] = &[
    Shape::Line(&[
        [1.5, 8.0],
        [3.0, 4.5],
        [4.5, 11.5],
        [6.0, 5.5],
        [7.5, 10.0],
        [8.5, 8.0],
    ]),
    Shape::Line(&[[9.5, 8.0], [12.0, 8.0]]),
    Shape::Polygon(&[[11.5, 5.0], [14.5, 8.0], [11.5, 11.0]], Ink::Fill),
];

pub(super) const REDO: &[Shape] = &[
    Shape::Line(&[[11.0, 6.0], [6.0, 6.0]]),
    Shape::Arc([6.0, 9.5], 3.5, 90.0, 270.0),
    Shape::Line(&[[6.0, 13.0], [10.0, 13.0]]),
    Shape::Polygon(&[[10.5, 3.0], [14.0, 6.0], [10.5, 9.0]], Ink::Fill),
];

pub(super) const OPEN: &[Shape] = &[
    Shape::Line(&[
        [12.5, 7.5],
        [12.5, 5.0],
        [7.5, 5.0],
        [6.0, 3.5],
        [1.5, 3.5],
        [1.5, 13.0],
    ]),
    Shape::Polygon(
        &[[1.5, 13.0], [4.0, 7.5], [14.5, 7.5], [12.0, 13.0]],
        Ink::Fill,
    ),
];

pub(super) const EXPORT: &[Shape] = &[
    Shape::Line(&[
        [5.0, 6.0],
        [2.5, 6.0],
        [2.5, 13.5],
        [13.5, 13.5],
        [13.5, 6.0],
        [11.0, 6.0],
    ]),
    Shape::Line(&[[8.0, 10.5], [8.0, 3.5]]),
    Shape::Polygon(&[[5.0, 4.5], [8.0, 1.5], [11.0, 4.5]], Ink::Fill),
];

pub(super) const PATTERN_MODE: &[Shape] = &[
    Shape::Rect([1.5, 4.0], [14.5, 12.0], Ink::Stroke),
    Shape::Rect([3.5, 6.5], [5.5, 9.5], Ink::Fill),
    Shape::Rect([6.5, 6.5], [8.5, 9.5], Ink::Stroke),
    Shape::Rect([9.5, 6.5], [11.5, 9.5], Ink::Fill),
];

pub(super) const SONG_MODE: &[Shape] = &[
    Shape::Rect([1.5, 2.5], [7.0, 5.0], Ink::Fill),
    Shape::Rect([6.0, 6.75], [11.5, 9.25], Ink::Fill),
    Shape::Rect([10.0, 11.0], [14.5, 13.5], Ink::Fill),
    Shape::Line(&[[1.5, 14.5], [14.5, 14.5]]),
];

pub(super) const TEMPO_TAP: &[Shape] = &[
    Shape::Circle([8.0, 8.5], 2.0, Ink::Fill),
    Shape::Arc([8.0, 8.5], 4.5, 200.0, 340.0),
    Shape::Arc([8.0, 8.5], 6.5, 215.0, 325.0),
];
