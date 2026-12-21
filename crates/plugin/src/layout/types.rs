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

/// One step of a step-sequencer picture.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct StepCell {
    /// Bar height, 0 to 1, such as the step's note.
    pub level: f32,
    /// The step plays.
    pub on: bool,
    /// The step is accented.
    pub accent: bool,
    /// The step slides into the next one.
    pub slide: bool,
    /// The step is inside the pattern length.
    pub active: bool,
}

/// Draws a step grid from the current parameter values.
pub type StepsFn = fn(ValueOf<'_>) -> Vec<StepCell>;

/// A stretch of keyboard and the keys and zones a processor uses on it.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct KeyMap {
    /// Lowest key shown, as a MIDI note.
    pub low: u8,
    /// Highest key shown, as a MIDI note.
    pub high: u8,
    /// Key ranges that play, both ends included.
    pub zones: Vec<[u8; 2]>,
    /// Single keys that matter, such as a root key or a drum's key.
    pub marks: Vec<u8>,
}

impl KeyMap {
    /// The keys an octave or so either side of `root`, with `root` marked.
    pub fn around(root: f64) -> Self {
        let root = root.round().clamp(0.0, f64::from(super::config::TOP_KEY)) as u8;
        let span = super::config::KEYS_AROUND;
        let low = root.saturating_sub(span);
        let high = root.saturating_add(span).min(super::config::TOP_KEY);
        Self {
            low,
            high,
            zones: Vec::new(),
            marks: vec![root],
        }
    }
}

/// Draws a keyboard strip from the current parameter values.
pub type KeysFn = fn(ValueOf<'_>) -> KeyMap;

/// Where playback starts and ends in a loaded sample, as shares of its
/// length.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SampleMarks {
    /// Start of playback, 0 to 1.
    pub start: f32,
    /// End of playback, 0 to 1.
    pub end: f32,
    /// Playback loops between start and end.
    pub looped: bool,
    /// Playback runs backwards.
    pub reversed: bool,
    /// A highlighted stretch, such as where grains are read from.
    pub region: Option<[f32; 2]>,
}

impl Default for SampleMarks {
    fn default() -> Self {
        Self {
            start: 0.0,
            end: 1.0,
            looped: false,
            reversed: false,
            region: None,
        }
    }
}

/// Places the markers on a sample overview from the current parameter
/// values.
pub type SampleFn = fn(ValueOf<'_>) -> SampleMarks;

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
    /// One cycle of a waveform, `y` 0.5 being zero, drawn around a centre
    /// line.
    Wave(CurveFn),
    /// A row of sequencer steps.
    Steps(StepsFn),
    /// A keyboard strip with the keys and zones that play.
    Keys(KeysFn),
    /// The loaded sample's overview (`Controller::sample_overview`) with
    /// playback markers.
    Sample(SampleFn),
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
