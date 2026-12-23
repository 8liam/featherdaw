//! Channel rack types and shared edit helpers.

use std::borrow::Cow;
use std::collections::HashMap;
use std::ops::RangeInclusive;

use gpui::component::input::InputState;
use gpui::{
    App, Context, Entity, FocusHandle, MouseButton, ScrollHandle, SharedString, Subscription,
};
use studio_core::config::{CHANNEL_VOLUME_MAX, DEFAULT_CHANNEL_VOLUME};
use studio_core::{ChannelId, ChannelKind, Edit, EditLabel, Note, PatternId};
use studio_state::{AppState, ChannelSelection, ProjectStore, StateError};

use super::channel_row::RowViews;
use super::config::{
    GRAPH_ACCENT, GRAPH_FINE_PITCH, GRAPH_MOD_X, GRAPH_MOD_Y, GRAPH_NOTE, GRAPH_PAN, GRAPH_RELEASE,
    GRAPH_SHIFT, GRAPH_SLIDE, GRAPH_VELOCITY, MIDI_MAX,
};
use super::graph::GraphLane;

pub(super) type WorkspaceSelection = (PatternId, ChannelSelection);

/// The channel rack and step sequencer.
pub struct ChannelRack {
    pub(super) focus_handle: FocusHandle,
    pub(super) selection: WorkspaceSelection,
    pub(super) gesture: Option<StepGesture>,
    pub(super) rename: Option<(ChannelId, Entity<InputState>, Subscription)>,
    pub(super) views: HashMap<ChannelId, RowViews>,
    pub(super) grid_revision: u64,
    /// Step the keyboard edits, on the first selected channel.
    pub(super) step_cursor: Option<u32>,
    /// Scrolls to the channel the arrow keys select.
    pub(super) reveal: studio_ui::Reveal,
    /// Sideways scroll position of the steps, shared by every row.
    pub(super) steps_scroll: ScrollHandle,
    pub(super) clipboard: Vec<Vec<Note>>,
    pub(super) solo: Option<Solo>,
    /// Graph editor visibility and target.
    pub(super) graph: GraphView,
    /// The graph editor lane, made when first shown.
    pub(super) graph_lane: Option<Entity<GraphLane>>,
    /// Channel index and key of a Ctrl+click preview that is sounding.
    pub(super) preview: Option<(u32, u8)>,
    /// The color last picked from the channel menu, for F3 in the rename field.
    pub(super) last_color: Option<studio_core::Rgb>,
    /// Display filter: the rack shows only channels in this group. `None`
    /// shows every channel.
    pub(super) filter: Option<RackFilter>,
    /// The filter group being renamed in the title bar and its name field.
    pub(super) group_rename: Option<(SharedString, Entity<InputState>, Subscription)>,
    pub(super) _subscriptions: Vec<Subscription>,
}

/// A rack display filter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RackFilter {
    /// Channels with no group.
    Unsorted,
    /// Channels in this group.
    Group(SharedString),
}

impl RackFilter {
    /// Whether a channel in `group` passes.
    pub fn shows(&self, group: Option<&str>) -> bool {
        match self {
            Self::Unsorted => group.is_none(),
            Self::Group(name) => group == Some(name.as_ref()),
        }
    }
}

/// Which step value the graph editor shows and edits.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum GraphTarget {
    /// Step key around the channel's root key, -1 to 1 of
    /// `GRAPH_NOTE_RANGE` semitones.
    Note,
    /// Note velocity, 0 to 1.
    #[default]
    Velocity,
    /// Note pan, -1 to 1.
    Pan,
    /// Note-off velocity, 0 to 1.
    Release,
    /// Modulation X (FL: filter cutoff), 0 to 1.
    ModX,
    /// Modulation Y (FL: filter resonance), 0 to 1.
    ModY,
    /// Fine pitch as a share of the largest detune, -1 to 1.
    FinePitch,
    /// Start delay inside the step as a share of a step, 0 to 1.
    Shift,
    /// Slide (FL's slide note) on or off.
    Slide,
    /// Accent on or off.
    Accent,
}

impl GraphTarget {
    /// Every target, in menu order.
    pub const ALL: [Self; 10] = [
        Self::Note,
        Self::Velocity,
        Self::Pan,
        Self::Release,
        Self::ModX,
        Self::ModY,
        Self::FinePitch,
        Self::Shift,
        Self::Slide,
        Self::Accent,
    ];

    /// Menu label.
    pub fn label(self) -> &'static str {
        match self {
            Self::Velocity => GRAPH_VELOCITY,
            Self::Pan => GRAPH_PAN,
            Self::Release => GRAPH_RELEASE,
            Self::ModX => GRAPH_MOD_X,
            Self::ModY => GRAPH_MOD_Y,
            Self::FinePitch => GRAPH_FINE_PITCH,
            Self::Shift => GRAPH_SHIFT,
            Self::Note => GRAPH_NOTE,
            Self::Slide => GRAPH_SLIDE,
            Self::Accent => GRAPH_ACCENT,
        }
    }

    /// Whether values run from -1 to 1 around a center line.
    pub fn bipolar(self) -> bool {
        matches!(self, Self::Note | Self::Pan | Self::FinePitch)
    }

    /// Whether each bar is a switch, on at full height and off at none.
    pub fn toggle(self) -> bool {
        matches!(self, Self::Slide | Self::Accent)
    }
}

/// Graph editor state of the rack.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct GraphView {
    /// Shown under the first selected channel.
    pub visible: bool,
    /// The value it edits.
    pub target: GraphTarget,
}

pub(super) struct StepGesture {
    pub(super) pattern: PatternId,
    pub(super) channel: ChannelId,
    pub(super) button: MouseButton,
    pub(super) paint: bool,
    pub(super) steps: RangeInclusive<u32>,
}

pub(super) struct Solo {
    pub(super) channel: ChannelId,
    pub(super) mutes: Vec<(ChannelId, bool)>,
}

pub(super) fn hint(message: impl std::fmt::Display, cx: &mut App) {
    let workspace = AppState::global(cx).workspace.clone();
    workspace.update(cx, |state, cx| state.set_hint(message.to_string(), cx));
}

pub(super) fn apply(edit: Edit, cx: &mut App) -> bool {
    edit_project(cx, move |store, cx| store.apply(edit, cx))
}

pub(super) fn edit_project(
    cx: &mut App,
    edit: impl FnOnce(&mut ProjectStore, &mut Context<ProjectStore>) -> Result<(), StateError>,
) -> bool {
    let project = AppState::global(cx).project.clone();
    match project.update(cx, edit) {
        Ok(()) => true,
        Err(error) => {
            hint(error, cx);
            false
        }
    }
}

pub(super) fn batch(label: &'static str, edits: Vec<Edit>) -> Edit {
    Edit::Batch {
        label: EditLabel(Cow::Borrowed(label)),
        edits,
    }
}

pub(super) fn select(channels: ChannelSelection, cx: &mut App) {
    let workspace = AppState::global(cx).workspace.clone();
    workspace.update(cx, move |state, cx| {
        state.set_selected_channels(channels, cx)
    });
}

pub(super) fn root_key(kind: &ChannelKind) -> u8 {
    studio_core::rack::channel_root_key(kind)
}

pub(super) fn pan(value: f32) -> f32 {
    if value.is_finite() {
        value.clamp(-1.0, 1.0)
    } else {
        0.0
    }
}

pub(super) fn volume(value: f32) -> f32 {
    if value.is_finite() {
        value.clamp(0.0, CHANNEL_VOLUME_MAX)
    } else {
        DEFAULT_CHANNEL_VOLUME
    }
}

pub(super) fn clamp_note(note: &mut Note) {
    note.key = note.key.min(MIDI_MAX);
    note.velocity = if note.velocity.is_finite() {
        note.velocity.clamp(0.0, 1.0)
    } else {
        0.0
    };
    note.pan = pan(note.pan);
}
