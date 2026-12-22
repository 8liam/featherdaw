//! Editor command dispatch and binding definitions.

use studio_core::{FlipAxis, Glide, NoteColor, NoteDirection, Parity, QuantizeParts};
use studio_state::EditTool;

use crate::piano_roll::chord::ChordKind;
use crate::piano_roll::lane_target::LaneTarget;
use crate::piano_roll::scale::ScaleKind;
use crate::playlist::PlaylistCommand;

#[derive(Clone, Copy)]
pub(crate) enum Command {
    Tool(EditTool),
    Delete,
    SelectAll,
    Deselect,
    Duplicate,
    Copy,
    Cut,
    Paste,
    Nudge(i64, i64),
    Row(i64),
    Mute(bool),
    Invert,
    Home,
    Zoom(f64),
    Center,
    ZoomSlot(usize),
    ShowAll,
    ShowSelection,
    Tick(i64),
    Quantize(bool),
    Legato,
    VelocityLane,
    ScaleRoot(u8),
    ScaleKind(ScaleKind),
    ScaleSnap,
    Ghosts,
    /// Show or hide one channel's ghost notes.
    GhostChannel(studio_core::ChannelId),
    RulerMode,
    QuantizeStrength(u8),
    QuantizeNotes,
    HumanizeTiming(u8),
    HumanizeVelocity(u8),
    Humanize,
    Chop,
    Glue,
    Chord(Option<ChordKind>),
    /// Toggle a glide draw mode.
    Glide(Glide),
    /// Color group for drawn notes.
    NoteColor(NoteColor),
    /// Show this property in the event lane.
    Lane(LaneTarget),
    /// Show the next property in the event lane.
    CycleLane,
    /// Strum the selected chords.
    Strum,
    /// Which note times quantize moves.
    QuantizeParts(QuantizeParts),
    /// Quantize swing, in percent.
    QuantizeSwing(u8),
    /// Largest humanize pan change, in percent.
    HumanizePan(u8),
    /// Largest humanize fine pitch change, in percent of the range.
    HumanizeFine(u8),
    /// Chop into the 3-3-2 figure of grid cells.
    ChopPattern,
    /// Delay of the last strummed note, in ticks.
    StrumTime(u64),
    /// Strum curve, in signed percent.
    StrumTension(i8),
    /// Strum velocity change, in signed percent.
    StrumVelocity(i8),
    /// Toggle downward strums.
    StrumDown,
    /// Turn chords into arpeggios.
    Arpeggiate,
    /// Arpeggio key order.
    ArpDirection(NoteDirection),
    /// Octaves an arpeggio climbs.
    ArpOctaves(u8),
    /// Mirror notes in time or pitch.
    Flip(FlipAxis),
    /// Move notes onto the scale.
    SnapNotesToScale,
    /// Fold keys and clamp velocities into the limit ranges.
    Limit,
    /// Lowest octave of the key limit.
    LimitOctave(u8),
    /// Velocity limit, in percent.
    LimitVelocity(u8, u8),
    /// Select every note on a key the selection uses.
    SelectSameKeys,
    /// Select every note inside the selection's velocity range.
    SelectSameVelocity,
    /// Select notes on odd or even starts.
    SelectParity(Parity),
    /// Group the selected notes (FL: Shift+G).
    Group,
    /// Ungroup the selected notes (FL: Alt+G).
    Ungroup,
    /// Select the nearest channel above (negative) or below that has notes in the pattern.
    RowWithNotes(i64),
    /// A playlist-only command.
    Playlist(PlaylistCommand),
}

macro_rules! define_actions {
    ($namespace:ident; $($action:ident => $key:tt $(| $alias:literal)? $(+ $typing:literal)? => $command:expr),+ $(,)?) => {
        use gpui::{Context, Div, InteractiveElement as _, KeyBinding};
        use studio_state::EditTool;
        use crate::shared::{actions::Command, types::Editor};

        gpui::actions!($namespace, [$($action),+]);

        pub(crate) use super::types::editor_context;

        /// Key bindings in the editor's focus context.
        pub fn key_bindings() -> Vec<KeyBinding> {
            let normal = concat!(stringify!($namespace), " && !Input");
            let letter = concat!(stringify!($namespace), " && !Input && !TypingPiano");
            let typing = concat!(stringify!($namespace), " && !Input && TypingPiano");
            let mut bindings = Vec::new();
            $(
                define_actions!(@binding bindings, $action, $key, normal, letter, typing $(, $typing)?);
                // macOS reports Shift+digit as the shifted symbol without Shift.
                $(bindings.push(KeyBinding::new($alias, $action, Some(normal)));)?
            )+
            bindings
        }

        pub(crate) fn listen(element: Div, cx: &mut Context<Editor>) -> Div {
            element
                $(.on_action(cx.listener(|editor, _: &$action, window, cx| {
                    editor.command($command, window, cx);
                    cx.stop_propagation();
                })))+
        }
    };
    (@binding $bindings:ident, $action:ident, $key:tt, $normal:ident, $letter:ident, $typing:ident, $modified:literal) => {
        $bindings.push(KeyBinding::new(define_actions!(@key $key), $action, Some($letter)));
        $bindings.push(KeyBinding::new($modified, $action, Some($typing)));
    };
    (@binding $bindings:ident, $action:ident, $key:tt, $normal:ident, $letter:ident, $typing:ident) => {
        $bindings.push(KeyBinding::new(define_actions!(@key $key), $action, Some($normal)));
    };
    (@key [$key:literal]) => { studio_ui::primary_shortcut!($key) };
    (@key $key:literal) => { $key };
}

pub(crate) use define_actions;
