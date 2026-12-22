//! Settings window state.

use gpui::component::input::{InputState, TextareaState};
use gpui::component::select::SelectState;
use gpui::{Entity, SharedString, Subscription};
use studio_state::SettingsTab;

use studio_state::RecordFilter;

pub(super) type Choice = Entity<SelectState<Vec<SharedString>>>;

/// Values the user changes before pressing Apply, plus the shown tab.
pub(super) struct Draft {
    pub(super) tab: SettingsTab,
    pub(super) recording: RecordFilter,
    pub(super) midi_all: bool,
    pub(super) midi_selected: Vec<String>,
    pub(super) debug_overlay: bool,
}

/// Audio device choices and the label of each "System default" row.
pub(super) struct Devices {
    /// Recording offset in milliseconds.
    pub(super) latency: Entity<InputState>,
    pub(super) output: Choice,
    pub(super) input: Choice,
    pub(super) rate: Choice,
    pub(super) buffer: Choice,
    pub(super) output_default: SharedString,
    pub(super) input_default: SharedString,
}

/// Project tab fields.
pub(super) struct ProjectFields {
    pub(super) tempo: Entity<InputState>,
    pub(super) numerator: Choice,
    pub(super) denominator: Choice,
    pub(super) mpe_mode: Choice,
    pub(super) mpe_members: Choice,
    pub(super) mpe_bend_range: Choice,
}

/// Info tab fields.
pub(super) struct InfoFields {
    pub(super) title: Entity<InputState>,
    pub(super) genre: Entity<InputState>,
    pub(super) author: Entity<InputState>,
    pub(super) text: Entity<TextareaState>,
}

/// Appearance tab field, with what keeps it and the shown theme in step.
pub(super) struct ThemeField {
    pub(super) choice: Choice,
    pub(super) _subscriptions: [Subscription; 2],
}

/// Every input of the window. Entities are cheap handles, so it clones.
#[derive(Clone)]
pub(super) struct Fields {
    pub(super) devices: std::rc::Rc<Devices>,
    pub(super) project: std::rc::Rc<ProjectFields>,
    pub(super) info: std::rc::Rc<InfoFields>,
    pub(super) autosave: Choice,
    pub(super) count_in_bars: Choice,
    pub(super) theme: std::rc::Rc<ThemeField>,
    /// MIDI port ids and names, with gone ports kept.
    pub(super) ports: std::rc::Rc<Vec<(String, String)>>,
}
