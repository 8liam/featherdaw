//! Window shortcut glyphs.

use crate::fl_icon::types::{Ink, Shape};

pub(super) const PLAYLIST: &[Shape] = &[
    Shape::Polygon(
        &[[2.0, 2.0], [14.0, 2.0], [14.0, 14.0], [2.0, 14.0]],
        Ink::Stroke,
    ),
    Shape::Line(&[[5.0, 2.0], [5.0, 14.0]]),
    Shape::Line(&[[7.0, 5.0], [11.0, 5.0]]),
    Shape::Line(&[[10.0, 8.0], [12.0, 8.0]]),
    Shape::Line(&[[7.0, 11.0], [9.0, 11.0]]),
];

pub(super) const CHANNEL_RACK: &[Shape] = &[
    Shape::Line(&[[1.5, 4.0], [5.0, 4.0]]),
    Shape::Line(&[[1.5, 8.0], [5.0, 8.0]]),
    Shape::Line(&[[1.5, 12.0], [5.0, 12.0]]),
    Shape::Line(&[[8.0, 4.0], [9.0, 4.0]]),
    Shape::Line(&[[12.0, 4.0], [14.0, 4.0]]),
    Shape::Line(&[[8.0, 8.0], [10.0, 8.0]]),
    Shape::Line(&[[13.0, 8.0], [14.0, 8.0]]),
    Shape::Line(&[[8.0, 12.0], [9.0, 12.0]]),
    Shape::Line(&[[12.0, 12.0], [14.0, 12.0]]),
];

pub(super) const PIANO_ROLL: &[Shape] = &[
    Shape::Polygon(
        &[[1.0, 3.0], [15.0, 3.0], [15.0, 13.0], [1.0, 13.0]],
        Ink::Stroke,
    ),
    Shape::Line(&[[5.5, 3.0], [5.5, 13.0]]),
    Shape::Line(&[[10.5, 3.0], [10.5, 13.0]]),
];

pub(super) const BROWSER: &[Shape] = &[
    Shape::Polygon(
        &[
            [1.5, 13.5],
            [1.5, 2.5],
            [6.0, 2.5],
            [8.0, 4.5],
            [14.5, 4.5],
            [14.5, 13.5],
        ],
        Ink::Stroke,
    ),
    Shape::Line(&[[2.0, 7.0], [14.0, 7.0]]),
];

pub(super) const MIXER: &[Shape] = &[
    Shape::Line(&[[3.0, 2.0], [3.0, 8.0]]),
    Shape::Line(&[[3.0, 11.0], [3.0, 14.0]]),
    Shape::Line(&[[8.0, 2.0], [8.0, 4.0]]),
    Shape::Line(&[[8.0, 7.0], [8.0, 14.0]]),
    Shape::Line(&[[13.0, 2.0], [13.0, 9.0]]),
    Shape::Line(&[[13.0, 12.0], [13.0, 14.0]]),
    Shape::Polygon(
        &[[1.5, 8.0], [4.5, 8.0], [4.5, 11.0], [1.5, 11.0]],
        Ink::Stroke,
    ),
    Shape::Polygon(
        &[[6.5, 4.0], [9.5, 4.0], [9.5, 7.0], [6.5, 7.0]],
        Ink::Stroke,
    ),
    Shape::Polygon(
        &[[11.5, 9.0], [14.5, 9.0], [14.5, 12.0], [11.5, 12.0]],
        Ink::Stroke,
    ),
];

pub(super) const PLUGIN_PICKER: &[Shape] = &[
    Shape::Line(&[[5.0, 2.0], [5.0, 6.0]]),
    Shape::Line(&[[11.0, 2.0], [11.0, 6.0]]),
    Shape::Polygon(
        &[
            [3.0, 6.0],
            [13.0, 6.0],
            [13.0, 7.0],
            [12.83, 8.29],
            [12.33, 9.5],
            [11.54, 10.54],
            [10.5, 11.33],
            [9.29, 11.83],
            [8.0, 12.0],
            [6.71, 11.83],
            [5.5, 11.33],
            [4.46, 10.54],
            [3.67, 9.5],
            [3.17, 8.29],
            [3.0, 7.0],
        ],
        Ink::Stroke,
    ),
    Shape::Line(&[[8.0, 12.0], [8.0, 15.0]]),
];

pub(super) const PERFORMANCE: &[Shape] = &[
    Shape::Rect([2.0, 2.0], [7.0, 7.0], Ink::Fill),
    Shape::Rect([9.0, 2.0], [14.0, 7.0], Ink::Stroke),
    Shape::Rect([2.0, 9.0], [7.0, 14.0], Ink::Stroke),
    Shape::Rect([9.0, 9.0], [14.0, 14.0], Ink::Stroke),
];
