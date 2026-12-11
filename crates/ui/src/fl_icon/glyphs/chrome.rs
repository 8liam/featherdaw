//! Panel chrome and browser glyphs.

use crate::fl_icon::types::{Ink, Shape};

pub(super) const MENU_TRIANGLE: &[Shape] = &[Shape::Polygon(
    &[[3.0, 5.0], [13.0, 5.0], [8.0, 11.0]],
    Ink::Fill,
)];

pub(super) const MINIMIZE: &[Shape] = &[Shape::Line(&[[3.5, 12.0], [12.5, 12.0]])];

pub(super) const MAXIMIZE: &[Shape] = &[
    Shape::Rect([3.5, 3.5], [12.5, 12.5], Ink::Stroke),
    Shape::Line(&[[3.5, 5.0], [12.5, 5.0]]),
];

pub(super) const CLOSE: &[Shape] = &[
    Shape::Line(&[[4.0, 4.0], [12.0, 12.0]]),
    Shape::Line(&[[12.0, 4.0], [4.0, 12.0]]),
];

pub(super) const HELP: &[Shape] = &[
    Shape::Circle([8.0, 8.0], 6.5, Ink::Stroke),
    Shape::Arc([8.0, 6.25], 2.0, 180.0, 405.0),
    Shape::Line(&[[9.41, 7.66], [8.0, 9.0], [8.0, 10.0]]),
    Shape::Circle([8.0, 12.0], 0.8, Ink::Fill),
];

pub(super) const REFRESH: &[Shape] = &[
    Shape::Arc([8.0, 8.5], 5.0, 20.0, 290.0),
    Shape::Polygon(&[[8.5, 1.5], [12.5, 3.0], [9.5, 6.5]], Ink::Fill),
];

pub(super) const COLLAPSE: &[Shape] = &[
    Shape::Line(&[[4.0, 2.5], [8.0, 6.5], [12.0, 2.5]]),
    Shape::Line(&[[4.0, 13.5], [8.0, 9.5], [12.0, 13.5]]),
];

pub(super) const STAR: &[Shape] = &[Shape::Polygon(
    &[
        [8.0, 2.5],
        [9.53, 6.4],
        [13.71, 6.65],
        [10.47, 9.3],
        [11.53, 13.35],
        [8.0, 11.1],
        [4.47, 13.35],
        [5.53, 9.3],
        [2.29, 6.65],
        [6.47, 6.4],
    ],
    Ink::Fill,
)];

pub(super) const FOLDER: &[Shape] = &[
    Shape::Polygon(
        &[
            [1.5, 3.5],
            [6.0, 3.5],
            [7.5, 5.0],
            [14.5, 5.0],
            [14.5, 13.0],
            [1.5, 13.0],
        ],
        Ink::Stroke,
    ),
    Shape::Line(&[[1.5, 7.0], [14.5, 7.0]]),
];

pub(super) const SAMPLE: &[Shape] = &[Shape::Line(&[
    [1.5, 8.0],
    [3.0, 8.0],
    [4.0, 4.0],
    [5.5, 12.0],
    [7.0, 2.5],
    [8.5, 13.5],
    [10.0, 5.0],
    [11.5, 10.5],
    [12.5, 8.0],
    [14.5, 8.0],
])];

pub(super) const PLUG: &[Shape] = &[
    Shape::Line(&[[6.0, 1.5], [6.0, 5.5]]),
    Shape::Line(&[[10.0, 1.5], [10.0, 5.5]]),
    Shape::Polygon(
        &[
            [3.5, 5.5],
            [12.5, 5.5],
            [12.5, 8.5],
            [10.0, 11.5],
            [6.0, 11.5],
            [3.5, 8.5],
        ],
        Ink::Stroke,
    ),
    Shape::Line(&[[8.0, 11.5], [8.0, 14.5]]),
];

pub(super) const LOCK: &[Shape] = &[
    Shape::Rect([3.0, 7.5], [13.0, 14.0], Ink::Stroke),
    Shape::Line(&[[5.5, 7.5], [5.5, 5.0]]),
    Shape::Arc([8.0, 5.0], 2.5, 180.0, 360.0),
    Shape::Line(&[[10.5, 5.0], [10.5, 7.5]]),
    Shape::Circle([8.0, 10.75], 1.1, Ink::Fill),
];

pub(super) const ADD: &[Shape] = &[
    Shape::Line(&[[8.0, 3.0], [8.0, 13.0]]),
    Shape::Line(&[[3.0, 8.0], [13.0, 8.0]]),
];

pub(super) const PREVIOUS: &[Shape] = &[Shape::Line(&[[10.0, 3.0], [5.0, 8.0], [10.0, 13.0]])];

pub(super) const NEXT: &[Shape] = &[Shape::Line(&[[6.0, 3.0], [11.0, 8.0], [6.0, 13.0]])];

pub(super) const DETACH: &[Shape] = &[
    Shape::Line(&[
        [7.0, 5.5],
        [1.5, 5.5],
        [1.5, 14.5],
        [10.5, 14.5],
        [10.5, 9.0],
    ]),
    Shape::Line(&[[7.0, 9.0], [14.0, 2.0]]),
    Shape::Line(&[[9.5, 2.0], [14.0, 2.0], [14.0, 6.5]]),
];

pub(super) const CPU: &[Shape] = &[
    Shape::Rect([4.0, 4.0], [12.0, 12.0], Ink::Stroke),
    Shape::Rect([6.5, 6.5], [9.5, 9.5], Ink::Fill),
    Shape::Line(&[[6.0, 1.5], [6.0, 4.0]]),
    Shape::Line(&[[10.0, 1.5], [10.0, 4.0]]),
    Shape::Line(&[[6.0, 12.0], [6.0, 14.5]]),
    Shape::Line(&[[10.0, 12.0], [10.0, 14.5]]),
    Shape::Line(&[[1.5, 6.0], [4.0, 6.0]]),
    Shape::Line(&[[1.5, 10.0], [4.0, 10.0]]),
    Shape::Line(&[[12.0, 6.0], [14.5, 6.0]]),
    Shape::Line(&[[12.0, 10.0], [14.5, 10.0]]),
];

pub(super) const MEMORY: &[Shape] = &[
    Shape::Rect([1.5, 4.5], [14.5, 10.5], Ink::Stroke),
    Shape::Rect([3.5, 6.5], [5.5, 8.5], Ink::Fill),
    Shape::Rect([7.0, 6.5], [9.0, 8.5], Ink::Fill),
    Shape::Rect([10.5, 6.5], [12.5, 8.5], Ink::Fill),
    Shape::Line(&[[4.0, 10.5], [4.0, 13.0]]),
    Shape::Line(&[[8.0, 10.5], [8.0, 13.0]]),
    Shape::Line(&[[12.0, 10.5], [12.0, 13.0]]),
];
