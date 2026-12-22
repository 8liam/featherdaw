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

/// The crossover frequency parameters in use now, lowest split first.
pub type SplitsFn = fn(ValueOf<'_>) -> Vec<ParamId>;

/// Reads the breakpoints of a curve kept in the processor's saved state
/// (its blob), given the blob bytes and the current parameter values.
pub type BlobCurveFn = fn(&[u8], ValueOf<'_>) -> CurvePoints;

/// Writes edited breakpoints back into the blob: the new blob bytes, or
/// `None` when the points do not fit.
pub type BlobWriteFn = fn(&[u8], ValueOf<'_>, &[[f32; 2]]) -> Option<Vec<u8>>;

/// A breakpoint curve the user draws on: clicks add or move points and
/// alt-clicks remove them, and the result is saved in the blob.
#[derive(Debug, Clone, Copy)]
pub struct EditableCurve {
    /// The breakpoints now.
    pub read: BlobCurveFn,
    /// Saves new breakpoints.
    pub write: BlobWriteFn,
}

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

/// An oscillator's wavetable: every frame, and the one playing now.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct FrameStack {
    /// Cycles of evenly spaced samples from -1 to 1, first frame first.
    pub frames: Vec<Vec<f32>>,
    /// The cycle playing, between frames and warped.
    pub current: Vec<f32>,
    /// Where that cycle sits in the stack, 0 to 1.
    pub position: f32,
}

/// Reads a wavetable from the current parameter values and the frames of
/// the oscillator's imported file, if it has one.
pub type FramesFn = fn(ValueOf<'_>, Option<&[Vec<f32>]>) -> FrameStack;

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

/// A point on a curve the editor lets you drag: one parameter moves it
/// across, another up and down, each across its whole range.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CurveHandle {
    /// Moves the point across: its normalised value is `x`.
    pub x: ParamId,
    /// Moves the point up and down: its normalised value is `y`.
    pub y: ParamId,
}

/// A small picture of what some parameters do.
#[derive(Debug, Clone)]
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
    /// A curve with points dragged to edit it. The curve must pass through
    /// the handles at their parameters' normalised values.
    Points {
        /// The curve.
        draw: CurveFn,
        /// The draggable points.
        handles: Vec<CurveHandle>,
    },
    /// A response curve drawn over the live spectrum the processor's
    /// controller reports (`Controller::spectrum`).
    Analyzer(CurveFn),
    /// A frequency split over the live spectrum (`Controller::spectrum`),
    /// with a handle at each crossover to drag it. The axes are those of
    /// [`GraphStyle::Response`].
    Crossovers {
        /// The curve.
        draw: CurveFn,
        /// The crossovers with a handle.
        splits: SplitsFn,
    },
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
    /// A wavetable as a stack of receding frames with the playing one lit.
    Frames {
        /// The frames.
        draw: FramesFn,
        /// Which oscillator's imported file to read
        /// (`Controller::imported_frames`).
        oscillator: usize,
    },
    /// A curve the processor computes, drawn in a style.
    Graph {
        /// The curve.
        draw: CurveFn,
        /// What the axes mean.
        style: GraphStyle,
    },
    /// Live meters the controller reports (`Controller::meters`).
    Meters(MeterSet),
    /// The gain meters the processor names itself (`Readout::Gain`), this
    /// many. A layout that shows them replaces the editor's own row.
    GainMeters(usize),
    /// A breakpoint curve kept in the blob that the user edits by clicking.
    Editable(EditableCurve),
}

impl Display {
    /// Whether the picture moves on its own and needs regular repaints.
    pub fn is_live(&self) -> bool {
        matches!(
            self,
            Self::Analyzer(_)
                | Self::Crossovers { .. }
                | Self::Meters(_)
                | Self::GainMeters(_)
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
    /// Unit written after the value, empty when the value has its own.
    pub unit: &'static str,
    /// Characters of the longest choice, 0 for other widgets.
    pub choice_chars: usize,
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

/// An accent an editor can declare in place of the theme's, as part of its
/// identity. Each theme says what it looks like there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditorAccent {
    /// Aqua on navy.
    Aqua,
}

/// A processor's whole editor layout. A single tab shows no tab strip.
#[derive(Debug, Clone, Default)]
pub struct ParamLayout {
    /// Window width hint.
    pub width: LayoutWidth,
    /// The editor's own accent, or the theme's.
    pub accent: Option<EditorAccent>,
    /// Pages.
    pub tabs: Vec<Tab>,
}

impl ParamLayout {
    /// Whether a page shows the processor's own gain meters.
    pub fn has_gain_meters(&self) -> bool {
        self.tabs
            .iter()
            .flat_map(|tab| &tab.sections)
            .flat_map(|section| section.rows.iter().flatten())
            .any(|item| matches!(item, Item::Display(Display::GainMeters(_))))
    }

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
