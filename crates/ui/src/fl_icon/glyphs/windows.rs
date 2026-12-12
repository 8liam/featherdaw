//! Window shortcut glyphs.

use crate::fl_icon::types::{Ink, Shape};

const FRAME: Shape = Shape::Rect([1.5, 2.5], [14.5, 13.5], Ink::Stroke);

pub(super) const PLAYLIST: &[Shape] = &[
    FRAME,
    Shape::Rect([3.5, 4.5], [8.0, 6.5], Ink::Fill),
    Shape::Rect([6.5, 7.0], [12.5, 9.0], Ink::Fill),
    Shape::Rect([3.5, 9.5], [10.0, 11.5], Ink::Fill),
];

pub(super) const CHANNEL_RACK: &[Shape] = &[
    FRAME,
    Shape::Rect([3.5, 4.5], [5.5, 6.5], Ink::Fill),
    Shape::Line(&[[7.0, 5.5], [12.5, 5.5]]),
    Shape::Rect([3.5, 7.0], [5.5, 9.0], Ink::Fill),
    Shape::Line(&[[7.0, 8.0], [12.5, 8.0]]),
    Shape::Rect([3.5, 9.5], [5.5, 11.5], Ink::Fill),
    Shape::Line(&[[7.0, 10.5], [12.5, 10.5]]),
];

pub(super) const PIANO_ROLL: &[Shape] = &[
    FRAME,
    Shape::Line(&[[5.0, 2.5], [5.0, 13.5]]),
    Shape::Rect([1.5, 5.0], [3.5, 6.5], Ink::Fill),
    Shape::Rect([1.5, 9.0], [3.5, 10.5], Ink::Fill),
    Shape::Rect([6.5, 4.25], [10.0, 6.0], Ink::Fill),
    Shape::Rect([9.0, 7.25], [13.0, 9.0], Ink::Fill),
    Shape::Rect([7.0, 10.25], [11.0, 12.0], Ink::Fill),
];

pub(super) const BROWSER: &[Shape] = &[
    Shape::Line(&[[3.0, 3.0], [3.0, 13.0]]),
    Shape::Rect([2.0, 2.0], [8.0, 4.5], Ink::Fill),
    Shape::Line(&[[3.0, 7.0], [5.0, 7.0]]),
    Shape::Rect([6.0, 6.0], [14.0, 8.0], Ink::Stroke),
    Shape::Line(&[[3.0, 11.5], [5.0, 11.5]]),
    Shape::Rect([6.0, 10.5], [14.0, 12.5], Ink::Stroke),
];

pub(super) const MIXER: &[Shape] = &[
    Shape::Line(&[[4.0, 2.5], [4.0, 13.5]]),
    Shape::Line(&[[8.0, 2.5], [8.0, 13.5]]),
    Shape::Line(&[[12.0, 2.5], [12.0, 13.5]]),
    Shape::Rect([2.5, 9.0], [5.5, 11.0], Ink::Fill),
    Shape::Rect([6.5, 4.0], [9.5, 6.0], Ink::Fill),
    Shape::Rect([10.5, 7.0], [13.5, 9.0], Ink::Fill),
];

pub(super) const PLUGIN_PICKER: &[Shape] = &[
    Shape::Rect([2.5, 2.5], [7.0, 7.0], Ink::Stroke),
    Shape::Rect([9.0, 2.5], [13.5, 7.0], Ink::Stroke),
    Shape::Rect([2.5, 9.0], [7.0, 13.5], Ink::Stroke),
    Shape::Rect([9.0, 9.0], [13.5, 13.5], Ink::Fill),
];
