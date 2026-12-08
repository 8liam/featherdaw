//! Playlist view identities and clip painting metrics.

pub(crate) const KEY_CONTEXT: &str = "Playlist";
pub(crate) const TYPING_CONTEXT: &str = "Playlist TypingPiano";
/// Frames an audio file may run past a whole tick and still end on it.
pub(super) const LOOP_ROUNDING_FRAMES: f64 = 1.0;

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
