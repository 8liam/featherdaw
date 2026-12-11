//! Playlist view identities and clip painting metrics.

use super::ruler::TimeStep;

pub(crate) const KEY_CONTEXT: &str = "Playlist";
pub(crate) const TYPING_CONTEXT: &str = "Playlist TypingPiano";
/// Opens the selected clip's properties.
pub(crate) const CLIP_PROPERTIES_KEY: &str = "f2";

/// Inset of the clip body from the clip edges.
pub(super) const CLIP_INSET: f32 = 4.0;
/// Height of the clip caption strip that holds the name.
pub(super) const CAPTION_HEIGHT: f32 = 15.0;
/// Width of the clip outline.
pub(super) const CLIP_EDGE: f32 = 1.0;
/// Opacity of the clip outline.
pub(super) const CLIP_EDGE_ALPHA: f32 = 0.7;
/// Opacity of the dark strip behind the caption.
pub(super) const CAPTION_SHADE_ALPHA: f32 = 0.22;
/// Thinnest miniature note.
pub(super) const MINI_NOTE_MIN_HEIGHT: f32 = 2.0;
/// Thickest miniature note.
pub(super) const MINI_NOTE_MAX_HEIGHT: f32 = 4.0;
/// Largest screen gap, in pixels, between miniature notes that merge into one quad.
pub(super) const MINI_MERGE_GAP: f32 = 1.0;
/// Upper bound on miniature notes drawn per clip.
pub(super) const MAX_MINI_NOTES: usize = 512;
/// Opacity of miniature notes and waveforms.
pub(super) const INK_ALPHA: f32 = 0.92;
/// Opacity of miniature notes and waveforms in a muted clip.
pub(super) const MUTED_INK_ALPHA: f32 = 0.45;
/// Opacity of a muted clip face.
pub(super) const MUTED_ALPHA: f32 = 0.52;
/// Opacity of a clip face.
pub(super) const OVERVIEW_ALPHA: f32 = 0.86;
/// Width of the envelope line in an automation clip.
pub(super) const ENVELOPE_WIDTH: f32 = 1.5;
/// Horizontal distance between envelope samples, in pixels.
pub(super) const ENVELOPE_STEP: f32 = 2.0;

/// Narrowest gap, in pixels, between song time marks on the ruler.
pub(super) const MIN_TIME_MARK_PX: f64 = 56.0;
pub(super) const SECONDS_PER_MINUTE: u64 = 60;
/// Song time ruler steps, finest first.
pub(super) const TIME_STEPS: [TimeStep; 15] = [
    TimeStep {
        seconds: 0.1,
        decimals: 1,
    },
    TimeStep {
        seconds: 0.25,
        decimals: 2,
    },
    TimeStep {
        seconds: 0.5,
        decimals: 1,
    },
    TimeStep {
        seconds: 1.0,
        decimals: 0,
    },
    TimeStep {
        seconds: 2.0,
        decimals: 0,
    },
    TimeStep {
        seconds: 5.0,
        decimals: 0,
    },
    TimeStep {
        seconds: 10.0,
        decimals: 0,
    },
    TimeStep {
        seconds: 15.0,
        decimals: 0,
    },
    TimeStep {
        seconds: 30.0,
        decimals: 0,
    },
    TimeStep {
        seconds: 60.0,
        decimals: 0,
    },
    TimeStep {
        seconds: 120.0,
        decimals: 0,
    },
    TimeStep {
        seconds: 300.0,
        decimals: 0,
    },
    TimeStep {
        seconds: 600.0,
        decimals: 0,
    },
    TimeStep {
        seconds: 1800.0,
        decimals: 0,
    },
    TimeStep {
        seconds: 3600.0,
        decimals: 0,
    },
];
pub(crate) const RULER_BUTTON_ID: &str = "playlist-ruler-time";
pub(crate) const RULER_TIME_LABEL: &str = "Time";
pub(crate) const RULER_TOOLTIP: &str = "Show minutes and seconds in the ruler";
/// Clips whose drawing data one editor keeps before starting over.
pub(super) const MAX_CACHED_CLIPS: usize = 4096;
/// Widest envelope, in samples, cached whole. Wider clips sample what is visible.
pub(super) const MAX_ENVELOPE_SAMPLES: usize = 8192;
/// Widest waveform, in pixel columns, cached whole.
pub(super) const MAX_WAVE_COLUMNS: usize = 8192;
/// Waveform lanes drawn: left and right.
pub(super) const MAX_WAVE_LANES: usize = 2;
/// Thinnest waveform mark, in pixels.
pub(super) const WAVE_MIN_MARK: f32 = 1.0;

/// Clip type tabs of the picker: glyph and tooltip.
pub(crate) const PICKER_TAB_AUDIO: &str = "Audio clips";
pub(crate) const PICKER_TAB_AUTOMATION: &str = "Automation clips";
pub(crate) const PICKER_TAB_PATTERNS: &str = "Patterns";
pub(super) const PICKER_TAB_STATE: &str = "clip-picker-tab";
pub(super) const PICKER_SCROLL_STATE: &str = "pattern-picker-scroll";
pub(super) const PICKER_LIST_ID: &str = "clip-picker-list";
/// Width of the color bar at the left of a picker row.
pub(super) const PICKER_BAR_WIDTH: f32 = 3.0;
pub(super) const PICKER_TAB_GAP: f32 = 2.0;
pub(super) const PICKER_TAB_PADDING: f32 = 3.0;
