//! Browser tree node and expander glyphs.

use crate::fl_icon::types::{Ink, Shape};

/// Page outline with a folded top-right corner.
const PAGE: Shape = Shape::Polygon(
    &[
        [3.5, 1.5],
        [9.5, 1.5],
        [12.5, 4.5],
        [12.5, 14.5],
        [3.5, 14.5],
    ],
    Ink::Stroke,
);
const PAGE_FOLD: Shape = Shape::Line(&[[9.5, 1.5], [9.5, 4.5], [12.5, 4.5]]);

pub(super) const TREE_COLLAPSED: &[Shape] = &[Shape::Polygon(
    &[[6.0, 4.0], [11.0, 8.0], [6.0, 12.0]],
    Ink::Fill,
)];

pub(super) const TREE_EXPANDED: &[Shape] = &[Shape::Polygon(
    &[[4.5, 6.0], [11.5, 6.0], [8.0, 10.5]],
    Ink::Fill,
)];

pub(super) const FOLDER_OPEN: &[Shape] = &[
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
        Ink::Stroke,
    ),
];

pub(super) const FILE: &[Shape] = &[PAGE, PAGE_FOLD];

pub(super) const PRESET: &[Shape] = &[
    PAGE,
    PAGE_FOLD,
    Shape::Circle([8.0, 9.5], 2.25, Ink::Stroke),
    Shape::Line(&[[8.0, 9.5], [8.0, 7.25]]),
];

pub(super) const PROJECT_FILE: &[Shape] = &[
    PAGE,
    PAGE_FOLD,
    Shape::Rect([5.5, 7.0], [9.0, 8.5], Ink::Fill),
    Shape::Rect([7.0, 10.5], [10.5, 12.0], Ink::Fill),
];

pub(super) const FOLDER_PLUS: &[Shape] = &[
    Shape::Polygon(
        &[
            [1., 13.],
            [1., 3.],
            [6., 3.],
            [8., 5.],
            [15., 5.],
            [15., 13.],
        ],
        Ink::Stroke,
    ),
    Shape::Line(&[[8., 7.], [8., 11.]]),
    Shape::Line(&[[6., 9.], [10., 9.]]),
];
