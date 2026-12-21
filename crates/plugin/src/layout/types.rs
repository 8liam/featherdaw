//! Resolved layout types: every control names a parameter by id.

use std::borrow::Cow;

use crate::param::ParamId;

pub use super::config::{RESPONSE_MAX_HZ, RESPONSE_MIN_HZ, TRANSFER_FLOOR_DB};

/// The control that shows one parameter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Widget {
    /// A rotary knob.
    Knob,
    /// A vertical fader, for levels.
    Slider,
    /// A dropdown of named choices.
    Choice,
    /// An on and off switch.
    Toggle,
    /// A display dragged or clicked in whole steps.
    Lcd,
}

/// How wide the editor window should be.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LayoutWidth {
    /// A handful of controls.
    #[default]
    Narrow,
    /// A few sections side by side.
    Medium,
    /// A big synth.
    Wide,
}

/// A curve over one cycle or one note: points with `x` and `y` in 0 to 1.
pub type CurvePoints = Vec<[f32; 2]>;

/// Reads the current value of a parameter.
pub type ValueOf<'a> = &'a dyn Fn(ParamId) -> f64;

/// Draws a curve from the current parameter values.
pub type CurveFn = fn(ValueOf<'_>) -> CurvePoints;

/// How a graph is gridded and drawn. The points are always `x` and `y` in
/// 0 to 1; the style says what the axes mean.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GraphStyle {
    /// Level in against level out, both from [`TRANSFER_FLOOR_DB`] to 0 dB,
    /// drawn square with the unity line. The editor marks the live input
    /// level on it when the effect has meters.
    Transfer,
    /// A frequency response: `x` is log frequency from
    /// [`RESPONSE_MIN_HZ`] to [`RESPONSE_MAX_HZ`].
    Response,
    /// A shape over time, such as a decay, with quarter guides.
    Time,
    /// Separate taps: each pair of points is one stem, such as from the
    /// floor up or the top down, as in a delay's echo pattern.
    Taps,
    /// A sample waveshape: input -1 to 1 across, output -1 to 1 up, with
    /// centre lines.
    Shape,
}

/// Which live meters a meter strip shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MeterSet {
    /// Input peak.
    pub input: bool,
    /// Output peak.
    pub output: bool,
    /// Gain reduction.
    pub reduction: bool,
    /// Correlation and width of the output.
    pub stereo: bool,
}

impl MeterSet {
    /// Input and output.
    pub const LEVELS: Self = Self {
        input: true,
        output: true,
        reduction: false,
        stereo: false,
    };
    /// Input, gain reduction and output, for dynamics.
    pub const DYNAMICS: Self = Self {
        reduction: true,
        ..Self::LEVELS
    };
    /// Output, correlation and width, for stereo tools.
    pub const STEREO: Self = Self {
        input: false,
        output: true,
        reduction: false,
        stereo: true,
    };
}

/// A small picture of what some parameters do.
#[derive(Debug, Clone, Copy)]
pub enum Display {
    /// An ADSR envelope from four parameters.
    Envelope {
        /// Attack time.
        attack: ParamId,
        /// Decay time.
        decay: ParamId,
        /// Sustain level, 0 to 1.
        sustain: ParamId,
        /// Release time.
        release: ParamId,
    },
    /// A curve the processor computes itself.
    Curve(CurveFn),
    /// A response curve drawn over the live spectrum the processor's
    /// controller reports (`Controller::spectrum`).
    Analyzer(CurveFn),
    /// A curve the processor computes, drawn in a style.
    Graph {
        /// The curve.
        draw: CurveFn,
        /// What the axes mean.
        style: GraphStyle,
    },
    /// Live meters the controller reports (`Controller::meters`).
    Meters(MeterSet),
}

impl Display {
    /// Whether the picture moves on its own and needs regular repaints.
    pub fn is_live(&self) -> bool {
        matches!(
            self,
            Self::Analyzer(_)
                | Self::Meters(_)
                | Self::Graph {
                    style: GraphStyle::Transfer,
                    ..
                }
        )
    }
}

/// One parameter and how it is shown.
#[derive(Debug, Clone, PartialEq)]
pub struct Control {
    /// Which parameter.
    pub param: ParamId,
    /// Short name shown under the control.
    pub label: Cow<'static, str>,
    /// How it is shown.
    pub widget: Widget,
}

/// One entry of a row.
#[derive(Debug, Clone)]
pub enum Item {
    /// A parameter control.
    Control(Control),
    /// A picture.
    Display(Display),
}

/// A titled box of rows.
#[derive(Debug, Clone)]
pub struct Section {
    /// Heading.
    pub title: Cow<'static, str>,
    /// A toggle shown in the heading that turns the section on.
    pub enable: Option<ParamId>,
    /// Rows, top to bottom.
    pub rows: Vec<Vec<Item>>,
}

/// A page of sections.
#[derive(Debug, Clone)]
pub struct Tab {
    /// Tab label.
    pub title: Cow<'static, str>,
    /// Sections, laid out left to right and wrapped.
    pub sections: Vec<Section>,
}

/// A processor's whole editor layout. A single tab shows no tab strip.
#[derive(Debug, Clone, Default)]
pub struct ParamLayout {
    /// Window width hint.
    pub width: LayoutWidth,
    /// Pages.
    pub tabs: Vec<Tab>,
}

impl ParamLayout {
    /// Every parameter id placed in the layout, in order.
    pub fn params(&self) -> impl Iterator<Item = ParamId> + '_ {
        self.tabs
            .iter()
            .flat_map(|tab| &tab.sections)
            .flat_map(|section| {
                section
                    .enable
                    .into_iter()
                    .chain(section.rows.iter().flatten().filter_map(|item| match item {
                        Item::Control(control) => Some(control.param),
                        Item::Display(_) => None,
                    }))
            })
    }
}
