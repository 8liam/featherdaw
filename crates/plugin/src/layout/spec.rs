//! Layouts written by parameter name, resolved to ids against the
//! descriptor list. Names keep the layout files readable; the tests check
//! that every name exists and every parameter is placed once.

use std::borrow::Cow;

use super::types::{
    BlobCurveFn, BlobWriteFn, CurveFn, EditableCurve, EditorAccent, FramesFn, GraphStyle, KeysFn,
    LayoutWidth, MeterSet, SampleFn, SplitsFn, StepsFn, Widget,
};

/// A name used in a layout.
pub type Name = Cow<'static, str>;

/// One entry of a row, by name.
#[derive(Debug, Clone)]
pub enum ItemSpec {
    /// A parameter, with its widget, or the widget its kind suggests.
    Param {
        /// Parameter name.
        name: Name,
        /// Widget override.
        widget: Option<Widget>,
        /// Label shown instead of the name.
        label: Option<Name>,
        /// Unit written after a value that has none of its own.
        unit: &'static str,
    },
    /// An ADSR picture from attack, decay, sustain and release names.
    Envelope([Name; 4]),
    /// A curve the processor computes.
    Curve(CurveFn),
    /// A curve with draggable points, each named by its across and up
    /// parameters.
    Points(CurveFn, Vec<[Name; 2]>),
    /// A curve the processor computes, over its live spectrum.
    Analyzer(CurveFn),
    /// A frequency split over the live spectrum, with draggable crossovers.
    Crossovers(CurveFn, SplitsFn),
    /// One cycle of a waveform the processor computes.
    Wave(CurveFn),
    /// A row of sequencer steps.
    Steps(StepsFn),
    /// A keyboard strip.
    Keys(KeysFn),
    /// The loaded sample with playback markers.
    Sample(SampleFn),
    /// The wavetable of one oscillator.
    Frames(FramesFn, usize),
    /// A curve the processor computes, drawn in a style.
    Graph(CurveFn, GraphStyle),
    /// A strip of live meters.
    Meters(MeterSet),
    /// The processor's named gain meters, this many.
    GainMeters(usize),
    /// A breakpoint curve kept in the blob, edited by clicking.
    Editable(EditableCurve),
}

/// A titled box of rows, by name.
#[derive(Debug, Clone, Default)]
pub struct SectionSpec {
    /// Heading.
    pub title: Name,
    /// Stripped from the start of each parameter name for its label.
    pub prefix: Option<Name>,
    /// A toggle shown in the heading.
    pub enable: Option<Name>,
    /// Rows, top to bottom.
    pub rows: Vec<Vec<ItemSpec>>,
}

/// A page of sections, by name.
#[derive(Debug, Clone, Default)]
pub struct TabSpec {
    /// Tab label.
    pub title: Name,
    /// Sections.
    pub sections: Vec<SectionSpec>,
}

/// A whole layout, by name.
#[derive(Debug, Clone, Default)]
pub struct LayoutSpec {
    /// Window width hint.
    pub width: LayoutWidth,
    /// Pages.
    pub tabs: Vec<TabSpec>,
    /// The editor's own accent, or the theme's.
    pub accent: Option<EditorAccent>,
    /// Labels show parameter names as they are, for processors that word
    /// their own. Otherwise labels read in sentence case.
    pub keep_names: bool,
}

impl ItemSpec {
    /// Shows `text` under a parameter instead of its name, for a name that
    /// repeats its section's title. Pictures have no label.
    pub fn label(mut self, text: impl Into<Name>) -> Self {
        if let Self::Param { label, .. } = &mut self {
            *label = Some(text.into());
        }
        self
    }

    /// Writes `text` after the value of a parameter that has no unit of its
    /// own, such as ":1" for a ratio.
    pub fn unit(mut self, text: &'static str) -> Self {
        if let Self::Param { unit, .. } = &mut self {
            *unit = text;
        }
        self
    }
}

impl LayoutSpec {
    /// An empty layout of `width`.
    pub fn new(width: LayoutWidth) -> Self {
        Self {
            width,
            ..Self::default()
        }
    }

    /// Draws the editor in `accent` instead of the theme's.
    pub fn accent(mut self, accent: EditorAccent) -> Self {
        self.accent = Some(accent);
        self
    }

    /// Adds a page.
    pub fn tab(mut self, title: impl Into<Name>, sections: Vec<SectionSpec>) -> Self {
        self.tabs.push(TabSpec {
            title: title.into(),
            sections,
        });
        self
    }
}

impl SectionSpec {
    /// An empty section titled `title`.
    pub fn new(title: impl Into<Name>) -> Self {
        Self {
            title: title.into(),
            ..Self::default()
        }
    }

    /// Strips `prefix` from the labels of this section.
    pub fn prefix(mut self, prefix: impl Into<Name>) -> Self {
        self.prefix = Some(prefix.into());
        self
    }

    /// Shows the toggle `name` in the heading.
    pub fn enable(mut self, name: impl Into<Name>) -> Self {
        self.enable = Some(name.into());
        self
    }

    /// Adds a row.
    pub fn row(mut self, items: impl IntoIterator<Item = ItemSpec>) -> Self {
        self.rows.push(items.into_iter().collect());
        self
    }

    /// Adds a row of parameters with the widgets their kinds suggest.
    pub fn params<N: Into<Name>>(self, names: impl IntoIterator<Item = N>) -> Self {
        self.row(names.into_iter().map(param))
    }
}

/// A parameter with the widget its kind suggests.
pub fn param(name: impl Into<Name>) -> ItemSpec {
    ItemSpec::Param {
        name: name.into(),
        widget: None,
        label: None,
        unit: "",
    }
}

/// A parameter shown with `widget`.
pub fn with_widget(name: impl Into<Name>, widget: Widget) -> ItemSpec {
    ItemSpec::Param {
        name: name.into(),
        widget: Some(widget),
        label: None,
        unit: "",
    }
}

/// A parameter on a knob.
pub fn knob(name: impl Into<Name>) -> ItemSpec {
    with_widget(name, Widget::Knob)
}

/// A parameter on a fader.
pub fn slider(name: impl Into<Name>) -> ItemSpec {
    with_widget(name, Widget::Slider)
}

/// A parameter on a step display.
pub fn lcd(name: impl Into<Name>) -> ItemSpec {
    with_widget(name, Widget::Lcd)
}

/// The ADSR picture of the parameters `"{prefix}Attack"` and so on.
pub fn envelope(prefix: &str) -> ItemSpec {
    ItemSpec::Envelope(
        super::config::ADSR_SUFFIXES.map(|suffix| Cow::Owned(format!("{prefix}{suffix}"))),
    )
}

/// The four ADSR parameters `"{prefix}Attack"` and so on, as a row.
pub fn adsr(prefix: &str) -> Vec<ItemSpec> {
    super::config::ADSR_SUFFIXES
        .iter()
        .map(|suffix| param(format!("{prefix}{suffix}")))
        .collect()
}

/// A curve the processor computes.
pub fn curve(draw: CurveFn) -> ItemSpec {
    ItemSpec::Curve(draw)
}

/// A curve with a draggable point for each `[across, up]` pair of
/// parameter names. The curve must pass through the points at the
/// parameters' normalised values.
pub fn point_curve<const N: usize>(draw: CurveFn, handles: [[&'static str; 2]; N]) -> ItemSpec {
    ItemSpec::Points(
        draw,
        handles
            .into_iter()
            .map(|pair| pair.map(Cow::Borrowed))
            .collect(),
    )
}

/// A curve the processor computes, drawn over its live spectrum.
pub fn analyzer(draw: CurveFn) -> ItemSpec {
    ItemSpec::Analyzer(draw)
}

/// A frequency split drawn over the live spectrum, with a draggable handle at
/// each crossover `splits` returns.
pub fn crossovers(draw: CurveFn, splits: SplitsFn) -> ItemSpec {
    ItemSpec::Crossovers(draw, splits)
}

/// One cycle of a waveform the processor computes, drawn around a centre
/// line.
pub fn wave(draw: CurveFn) -> ItemSpec {
    ItemSpec::Wave(draw)
}

/// A row of sequencer steps.
pub fn steps(draw: StepsFn) -> ItemSpec {
    ItemSpec::Steps(draw)
}

/// A keyboard strip with the keys and zones that play.
pub fn keys(draw: KeysFn) -> ItemSpec {
    ItemSpec::Keys(draw)
}

/// The loaded sample's overview with playback markers.
pub fn sample(draw: SampleFn) -> ItemSpec {
    ItemSpec::Sample(draw)
}

/// The wavetable of oscillator `oscillator` as a stack of frames.
pub fn frames(draw: FramesFn, oscillator: usize) -> ItemSpec {
    ItemSpec::Frames(draw, oscillator)
}

/// A curve drawn in `style`.
pub fn graph(draw: CurveFn, style: GraphStyle) -> ItemSpec {
    ItemSpec::Graph(draw, style)
}

/// A level transfer curve, with the live input level marked on it.
pub fn transfer(draw: CurveFn) -> ItemSpec {
    graph(draw, GraphStyle::Transfer)
}

/// A frequency response on a log axis.
pub fn response(draw: CurveFn) -> ItemSpec {
    graph(draw, GraphStyle::Response)
}

/// A shape over time.
pub fn timeline(draw: CurveFn) -> ItemSpec {
    graph(draw, GraphStyle::Time)
}

/// Separate stems, such as a delay's echoes.
pub fn taps(draw: CurveFn) -> ItemSpec {
    graph(draw, GraphStyle::Taps)
}

/// A waveshape from -1 to 1 on both axes.
pub fn shape(draw: CurveFn) -> ItemSpec {
    graph(draw, GraphStyle::Shape)
}

/// A strip of live meters.
pub fn meters(set: MeterSet) -> ItemSpec {
    ItemSpec::Meters(set)
}

/// The first `count` gain meters the processor names itself
/// (`Readout::Gain`), such as the clipping and punch of a drum bus.
pub fn gain_meters(count: usize) -> ItemSpec {
    ItemSpec::GainMeters(count)
}

/// A breakpoint curve kept in the blob, read with `read` and saved with
/// `write`, that the user edits by clicking.
pub fn editable(read: BlobCurveFn, write: BlobWriteFn) -> ItemSpec {
    ItemSpec::Editable(EditableCurve { read, write })
}
