//! Resolved layout types: every control names a parameter by id.

use std::borrow::Cow;

use crate::param::ParamId;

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
