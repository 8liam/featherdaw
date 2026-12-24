//! Editor tool glyphs.

use crate::fl_icon::types::{Ink, Shape};

const SPEAKER: Shape = Shape::Polygon(
    &[
        [1.5, 6.0],
        [4.5, 6.0],
        [8.0, 3.0],
        [8.0, 13.0],
        [4.5, 10.0],
        [1.5, 10.0],
    ],
    Ink::Fill,
);

pub(super) const MAGNET: &[Shape] = &[
    Shape::Polygon(
        &[
            [2.0, 2.0],
            [5.0, 2.0],
            [5.0, 9.0],
            [5.1, 9.78],
            [5.4, 10.5],
            [5.88, 11.12],
            [6.5, 11.6],
            [7.22, 11.9],
            [8.0, 12.0],
            [8.78, 11.9],
            [9.5, 11.6],
            [10.12, 11.12],
            [10.6, 10.5],
            [10.9, 9.78],
            [11.0, 9.0],
            [11.0, 2.0],
            [14.0, 2.0],
            [14.0, 9.0],
            [13.8, 10.55],
            [13.2, 12.0],
            [12.24, 13.24],
            [11.0, 14.2],
            [9.55, 14.8],
            [8.0, 15.0],
            [6.45, 14.8],
            [5.0, 14.2],
            [3.76, 13.24],
            [2.8, 12.0],
            [2.2, 10.55],
            [2.0, 9.0],
        ],
        Ink::Stroke,
    ),
    Shape::Line(&[[2.0, 5.0], [5.0, 5.0]]),
    Shape::Line(&[[11.0, 5.0], [14.0, 5.0]]),
];

pub(super) const PENCIL: &[Shape] = &[
    Shape::Polygon(
        &[
            [2.0, 14.0],
            [3.0, 10.0],
            [11.0, 2.0],
            [14.0, 5.0],
            [6.0, 13.0],
        ],
        Ink::Stroke,
    ),
    Shape::Line(&[[9.0, 4.0], [12.0, 7.0]]),
];

pub(super) const PAINT_BRUSH: &[Shape] = &[
    Shape::Polygon(
        &[[2.0, 2.0], [12.0, 2.0], [12.0, 7.0], [2.0, 7.0]],
        Ink::Stroke,
    ),
    Shape::Line(&[
        [12.0, 4.0],
        [14.0, 4.0],
        [14.0, 9.0],
        [7.0, 9.0],
        [7.0, 14.0],
    ]),
    Shape::Line(&[[6.0, 12.0], [6.0, 14.0], [8.0, 14.0], [8.0, 12.0]]),
];

pub(super) const DELETE: &[Shape] = &[
    Shape::Circle([8.0, 8.0], 6.0, Ink::Stroke),
    Shape::Line(&[[4.0, 12.0], [12.0, 4.0]]),
];

pub(super) const MUTE: &[Shape] = &[
    Shape::Polygon(
        &[
            [2.0, 6.0],
            [5.0, 6.0],
            [9.0, 2.0],
            [9.0, 14.0],
            [5.0, 10.0],
            [2.0, 10.0],
        ],
        Ink::Stroke,
    ),
    Shape::Line(&[[11.0, 6.0], [15.0, 10.0]]),
    Shape::Line(&[[15.0, 6.0], [11.0, 10.0]]),
];

pub(super) const SPEAKER_PLAY: &[Shape] = &[
    SPEAKER,
    Shape::Polygon(&[[10.0, 5.0], [14.5, 8.0], [10.0, 11.0]], Ink::Fill),
];

pub(super) const PLAY_SELECTED: &[Shape] = &[
    SPEAKER,
    Shape::Arc([8.5, 8.0], 2.75, 300.0, 420.0),
    Shape::Arc([8.5, 8.0], 5.25, 305.0, 415.0),
];

pub(super) const SLIP: &[Shape] = &[
    Shape::Line(&[[1.0, 8.0], [15.0, 8.0]]),
    Shape::Line(&[[4.0, 5.0], [1.0, 8.0], [4.0, 11.0]]),
    Shape::Line(&[[12.0, 5.0], [15.0, 8.0], [12.0, 11.0]]),
];

pub(super) const SLICE: &[Shape] = &[
    Shape::Polygon(
        &[
            [2.0, 14.0],
            [5.0, 9.0],
            [11.0, 2.0],
            [14.0, 4.0],
            [8.0, 12.0],
        ],
        Ink::Stroke,
    ),
    Shape::Line(&[[5.0, 9.0], [8.0, 12.0]]),
];

pub(super) const SELECT: &[Shape] = &[Shape::Dashed(&[
    [2.5, 2.5],
    [13.5, 2.5],
    [13.5, 13.5],
    [2.5, 13.5],
])];

pub(super) const ZOOM: &[Shape] = &[
    Shape::Circle([7.0, 7.0], 5.0, Ink::Stroke),
    Shape::Line(&[[11.0, 11.0], [14.0, 14.0]]),
    Shape::Line(&[[5.0, 7.0], [9.0, 7.0]]),
    Shape::Line(&[[7.0, 5.0], [7.0, 9.0]]),
];

pub(super) const GRAPH_EDITOR: &[Shape] = &[
    Shape::Line(&[[2.0, 2.0], [2.0, 14.0], [14.0, 14.0]]),
    Shape::Line(&[[4.0, 11.0], [6.5, 6.0], [9.5, 9.0], [13.0, 3.5]]),
    Shape::Circle([6.5, 6.0], 1.0, Ink::Fill),
    Shape::Circle([9.5, 9.0], 1.0, Ink::Fill),
];

pub(super) const CHORD_STAMP: &[Shape] = &[
    Shape::Rect([2.5, 2.5], [10.0, 4.75], Ink::Fill),
    Shape::Rect([6.0, 6.75], [13.5, 9.0], Ink::Fill),
    Shape::Rect([2.5, 11.0], [10.0, 13.25], Ink::Fill),
];

pub(super) const SCALE_NOTE: &[Shape] = &[
    Shape::Circle([6.0, 12.0], 2.25, Ink::Fill),
    Shape::Line(&[[8.0, 12.0], [8.0, 2.5], [12.5, 5.0]]),
];

pub(super) const WRENCH: &[Shape] = &[
    Shape::Line(&[[2.5, 13.5], [8.25, 7.75]]),
    // The jaw opens away from the handle.
    Shape::Arc([10.5, 5.5], 3.25, 350.0, 640.0),
];

pub(super) const STEP_GRID: &[Shape] = &[
    Shape::Rect([1.5, 4.0], [4.0, 7.0], Ink::Fill),
    Shape::Rect([5.0, 4.0], [7.5, 7.0], Ink::Stroke),
    Shape::Rect([8.5, 4.0], [11.0, 7.0], Ink::Fill),
    Shape::Rect([12.0, 4.0], [14.5, 7.0], Ink::Stroke),
    Shape::Rect([1.5, 9.0], [4.0, 12.0], Ink::Stroke),
    Shape::Rect([5.0, 9.0], [7.5, 12.0], Ink::Fill),
    Shape::Rect([8.5, 9.0], [11.0, 12.0], Ink::Stroke),
    Shape::Rect([12.0, 9.0], [14.5, 12.0], Ink::Fill),
];

pub(super) const CHANNEL_OPTIONS: &[Shape] = &[
    Shape::Line(&[[2.0, 4.0], [10.0, 4.0]]),
    Shape::Line(&[[2.0, 8.0], [10.0, 8.0]]),
    Shape::Line(&[[2.0, 12.0], [10.0, 12.0]]),
    Shape::Polygon(&[[11.0, 7.0], [15.0, 7.0], [13.0, 10.0]], Ink::Fill),
];

pub(super) const DETUNE: &[Shape] = &[
    Shape::Rect([1.5, 6.5], [7.5, 9.5], Ink::Fill),
    Shape::Line(&[
        [9.0, 8.0],
        [10.5, 5.0],
        [12.0, 11.0],
        [13.5, 5.0],
        [14.5, 8.0],
    ]),
];

pub(super) const GLUE: &[Shape] = &[
    Shape::Rect([1.5, 6.5], [7.0, 9.5], Ink::Fill),
    Shape::Rect([9.0, 6.5], [14.5, 9.5], Ink::Fill),
    Shape::Line(&[[5.5, 2.5], [8.0, 5.0], [10.5, 2.5]]),
    Shape::Line(&[[5.5, 13.5], [8.0, 11.0], [10.5, 13.5]]),
];

pub(super) const GHOST_NOTES: &[Shape] = &[
    Shape::Dashed(&[[2.0, 3.0], [9.5, 3.0], [9.5, 6.5], [2.0, 6.5]]),
    Shape::Rect([6.0, 9.5], [14.0, 13.0], Ink::Fill),
];

pub(super) const PATTERN_CLIP: &[Shape] = &[
    Shape::Rect([1.5, 3.0], [14.5, 13.0], Ink::Stroke),
    Shape::Rect([1.5, 3.0], [14.5, 5.5], Ink::Fill),
    Shape::Rect([3.5, 7.5], [6.5, 8.75], Ink::Fill),
    Shape::Rect([9.5, 7.5], [12.5, 8.75], Ink::Fill),
    Shape::Rect([6.5, 10.0], [9.5, 11.25], Ink::Fill),
];

pub(super) const CLONE: &[Shape] = &[
    Shape::Rect([2.0, 5.0], [11.0, 14.0], Ink::Stroke),
    Shape::Line(&[
        [5.0, 5.0],
        [5.0, 2.0],
        [14.0, 2.0],
        [14.0, 11.0],
        [11.0, 11.0],
    ]),
];

pub(super) const PORTAMENTO: &[Shape] = &[
    Shape::Rect([1.5, 10.0], [6.0, 13.0], Ink::Fill),
    Shape::Line(&[[6.0, 11.5], [10.0, 4.5]]),
    Shape::Rect([10.0, 3.0], [14.5, 6.0], Ink::Fill),
];

pub(super) const SLIDE: &[Shape] = &[
    Shape::Rect([1.5, 4.0], [14.5, 12.0], Ink::Stroke),
    Shape::Polygon(&[[5.5, 5.75], [10.5, 8.0], [5.5, 10.25]], Ink::Fill),
];
