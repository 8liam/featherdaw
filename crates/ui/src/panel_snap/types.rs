//! Panel snapping types. Positions count from the corner of the room.

/// A rectangle inside the room, in logical pixels.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct PanelRect {
    /// Left edge.
    pub x: f32,
    /// Top edge.
    pub y: f32,
    /// Width.
    pub width: f32,
    /// Height.
    pub height: f32,
}

impl PanelRect {
    /// Right edge.
    pub fn right(self) -> f32 {
        self.x + self.width
    }

    /// Bottom edge.
    pub fn bottom(self) -> f32 {
        self.y + self.height
    }
}

/// Size of the area the panels float in.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Room {
    /// Width.
    pub width: f32,
    /// Height.
    pub height: f32,
}

/// The part of a panel's title bar that drags it, which has to stay in reach.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GrabArea {
    /// From the left edge of the panel to the area. `None` when only the end
    /// of the title bar drags, because controls fill the rest.
    pub from_left: Option<f32>,
    /// From the area to the right edge of the panel.
    pub from_right: f32,
    /// Height of the title bar.
    pub height: f32,
}

/// Edges a resize moves.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Edges {
    /// Left edge.
    pub left: bool,
    /// Top edge.
    pub top: bool,
    /// Right edge.
    pub right: bool,
    /// Bottom edge.
    pub bottom: bool,
}

/// What a drag does to the panel.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum DragMode {
    /// Moves it whole.
    Move {
        /// The pointer, `x` then `y`. At a side of the room it asks for a half.
        pointer: (f32, f32),
    },
    /// Moves some of its edges.
    Resize {
        /// The edges that follow the pointer.
        edges: Edges,
        /// The least width and height.
        least: (f32, f32),
    },
}

/// A panel drag at one moment.
#[derive(Debug, Clone, Copy)]
pub struct Drag<'a> {
    /// The panel when the drag began.
    pub start: PanelRect,
    /// How far the pointer went since, `x` then `y`.
    pub delta: (f32, f32),
    /// Move or resize.
    pub mode: DragMode,
    /// What has to stay in reach.
    pub grab: GrabArea,
    /// The other panels in the room.
    pub others: &'a [PanelRect],
    /// The room.
    pub room: Room,
    /// Whether edges stick and halves are offered.
    pub magnet: bool,
}

/// Direction of a guide.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GuideAxis {
    /// Runs from top to bottom at an `x`.
    Vertical,
    /// Runs from left to right at a `y`.
    Horizontal,
}

/// The line along an edge that sticks.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Guide {
    /// Direction.
    pub axis: GuideAxis,
    /// Position across the line.
    pub at: f32,
    /// Where the line begins.
    pub from: f32,
    /// Where the line ends.
    pub to: f32,
}

/// Where a drag puts the panel.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Landing {
    /// The panel now.
    pub rect: PanelRect,
    /// The guide of the edge that sticks sideways, then of the one that
    /// sticks up or down.
    pub guides: [Option<Guide>; 2],
    /// The half or quarter the panel fills if it is let go now.
    pub zone: Option<PanelRect>,
}
