//! Curve view types.

use std::rc::Rc;

use gpui::{App, ElementId, IntoElement, Pixels, Window};

use super::config::GUIDES;
use crate::theme::ThemeColors;

/// How the curve is drawn.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum CurveStroke {
    /// One line through every point, with the area under it filled.
    #[default]
    Filled,
    /// One line through every point, without a fill.
    Line,
    /// Each pair of points is its own segment, such as the stems of taps.
    Segments,
}

/// Guide lines behind the curve, as positions from 0 to 1.
#[derive(Debug, Clone, PartialEq)]
pub struct CurveGrid {
    /// Vertical lines at these `x`.
    pub vertical: Vec<f32>,
    /// Horizontal lines at these `y`.
    pub horizontal: Vec<f32>,
    /// A line from the bottom left to the top right, such as unity gain.
    pub diagonal: bool,
}

impl Default for CurveGrid {
    /// Evenly spaced horizontal guides.
    fn default() -> Self {
        Self {
            vertical: Vec::new(),
            horizontal: (1..=GUIDES)
                .map(|guide| guide as f32 / (GUIDES + 1) as f32)
                .collect(),
            diagonal: false,
        }
    }
}

/// Hears a draggable point move or let go: its index and where it is, `x`
/// and `y` in 0 to 1.
pub type HandleHandler = Rc<dyn Fn(usize, [f32; 2], &mut Window, &mut App)>;

/// Points of a curve view that can be dragged.
pub(crate) struct CurveHandles {
    pub(crate) id: ElementId,
    pub(crate) points: Vec<[f32; 2]>,
    pub(crate) on_drag: Option<HandleHandler>,
    pub(crate) on_release: Option<HandleHandler>,
}

/// A filled line through points with `x` and `y` in 0 to 1, `y` up.
#[derive(IntoElement)]
pub struct CurveView {
    pub(crate) points: Vec<[f32; 2]>,
    /// A muted area drawn behind the curve, such as a live spectrum.
    pub(crate) backdrop: Vec<[f32; 2]>,
    pub(crate) width: Option<Pixels>,
    pub(crate) height: Option<Pixels>,
    /// Grow to the parent's height.
    pub(crate) fill: bool,
    /// Fill toward a centre line at `y` 0.5 instead of the bottom.
    pub(crate) bipolar: bool,
    pub(crate) grid: CurveGrid,
    pub(crate) stroke: CurveStroke,
    pub(crate) marker: Option<[f32; 2]>,
    /// A playhead line at this `x`, 0 to 1.
    pub(crate) playhead: Option<f32>,
    /// Points dragged to edit the curve.
    pub(crate) handles: Option<CurveHandles>,
    pub(crate) colors: Option<ThemeColors>,
}

impl CurveView {
    /// A plot of `points`.
    pub fn new(points: Vec<[f32; 2]>) -> Self {
        Self {
            points,
            backdrop: Vec::new(),
            width: None,
            height: None,
            fill: false,
            bipolar: false,
            grid: CurveGrid::default(),
            stroke: CurveStroke::default(),
            playhead: None,
            marker: None,
            handles: None,
            colors: None,
        }
    }

    /// Colors to draw in; the default is the theme's. An editor with an
    /// accent of its own passes [`ThemeColors::with_accent`].
    pub fn colors(mut self, colors: ThemeColors) -> Self {
        self.colors = Some(colors);
        self
    }

    /// A playhead line at `x` 0 to 1, or none.
    pub fn playhead(mut self, x: Option<f32>) -> Self {
        self.playhead = x;
        self
    }

    /// Width; the default fills the parent.
    pub fn width(mut self, width: Pixels) -> Self {
        self.width = Some(width);
        self
    }

    /// A muted area behind the curve, with the same axes.
    pub fn backdrop(mut self, points: Vec<[f32; 2]>) -> Self {
        self.backdrop = points;
        self
    }

    /// Draws around a centre line at `y` 0.5, for a waveform.
    pub fn bipolar(mut self) -> Self {
        self.bipolar = true;
        self
    }

    /// Height; the default is the theme's.
    pub fn height(mut self, height: Pixels) -> Self {
        self.height = Some(height);
        self
    }

    /// Grows to its parent's height, never below its own.
    pub fn fill_height(mut self) -> Self {
        self.fill = true;
        self
    }

    /// Guide lines; the default is a few horizontal ones.
    pub fn grid(mut self, grid: CurveGrid) -> Self {
        self.grid = grid;
        self
    }

    /// How the curve is drawn; the default is a filled line.
    pub fn stroke(mut self, stroke: CurveStroke) -> Self {
        self.stroke = stroke;
        self
    }

    /// A dot at `[x, y]`, such as a live level on the curve.
    pub fn marker(mut self, at: Option<[f32; 2]>) -> Self {
        self.marker = at;
        self
    }

    /// Points at `[x, y]` the user can drag. `id` keeps the drag between
    /// renders.
    pub fn handles(mut self, id: impl Into<ElementId>, points: Vec<[f32; 2]>) -> Self {
        self.handles = Some(CurveHandles {
            id: id.into(),
            points,
            on_drag: None,
            on_release: None,
        });
        self
    }

    /// Hears each step of a point's drag. Needs `handles`.
    pub fn on_handle_drag(
        mut self,
        handler: impl Fn(usize, [f32; 2], &mut Window, &mut App) + 'static,
    ) -> Self {
        if let Some(handles) = &mut self.handles {
            handles.on_drag = Some(Rc::new(handler));
        }
        self
    }

    /// Hears a moved point let go, once per drag. Needs `handles`.
    pub fn on_handle_release(
        mut self,
        handler: impl Fn(usize, [f32; 2], &mut Window, &mut App) + 'static,
    ) -> Self {
        if let Some(handles) = &mut self.handles {
            handles.on_release = Some(Rc::new(handler));
        }
        self
    }
}
