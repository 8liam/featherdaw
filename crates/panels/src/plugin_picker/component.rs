//! Plugin picker view and the edits a pick makes.

use std::borrow::Cow;

use gpui::component::WindowExt as _;
use gpui::{
    AnyElement, App, AppContext as _, Context, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, Role, SharedString, StatefulInteractiveElement as _, Styled as _,
    Window, div, px,
};
use studio_core::{
    Channel, ChannelId, Edit, EditLabel, EffectSlot, MAX_EFFECT_SLOTS, MixerTrackIndex,
};
use studio_plugin::{ProcessorConfig, ProcessorId, ProcessorKind};
use studio_state::AppState;
use studio_ui::{ControlExt as _, ThemeColors, theme};

use super::config::*;
use crate::plugin_menu::group;

/// What a pick added.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Pick {
    /// A new channel playing the instrument, now selected.
    Channel(ChannelId),
    /// An effect at the end of this mixer track.
    Effect(MixerTrackIndex),
}

/// Opens the picker in `window`.
pub fn open(window: &mut Window, cx: &mut App) {
    let view = cx.new(|_| PluginPicker { error: None });
    window.open_dialog(cx, move |dialog, _, _| {
        dialog.title(TITLE).w(px(WIDTH)).child(view.clone())
    });
}

/// Adds `processor` to the project as one undo step: an instrument as a new
/// selected channel, an effect at the end of the selected channel's mixer
/// track (master without a selection).
pub(super) fn pick(processor: &ProcessorId, cx: &mut App) -> Result<Pick, String> {
    let app = AppState::global(cx);
    let info = app
        .engine
        .read(cx)
        .processors()
        .registry()
        .get(processor)
        .map(|factory| factory.info().clone())
        .ok_or(NO_PROCESSOR)?;
    let project = app.project.clone();
    let workspace = app.workspace.clone();
    let label = |text: &'static str| EditLabel(Cow::Borrowed(text));
    match info.kind {
        ProcessorKind::Instrument => {
            let id = project.update(cx, |store, cx| {
                let index = store.project().channels.len();
                let id = store.allocate_channel_id();
                let name = format!("{} {}", info.name, index + 1);
                let channel =
                    Channel::instrument(id, name, ProcessorConfig::new(processor.clone()));
                store
                    .apply(
                        Edit::Batch {
                            label: label(ADD_INSTRUMENT),
                            edits: vec![Edit::AddChannel { channel, index }],
                        },
                        cx,
                    )
                    .map(|()| id)
                    .map_err(|error| error.to_string())
            })?;
            workspace.update(cx, |state, cx| {
                state.set_selected_channels([id].into_iter().collect(), cx);
            });
            Ok(Pick::Channel(id))
        }
        ProcessorKind::Effect => {
            let selected = workspace.read(cx).selected_channels.first().copied();
            project.update(cx, |store, cx| {
                let model = store.project();
                let track = selected
                    .and_then(|id| model.channel(id))
                    .map_or(MixerTrackIndex::MASTER, |channel| channel.mixer_track);
                let index = model
                    .mixer_track(track)
                    .map_or(0, |track| track.effects.len());
                if index >= MAX_EFFECT_SLOTS {
                    return Err(TRACK_FULL.to_owned());
                }
                let slot = EffectSlot::new(
                    store.allocate_effect_slot_id(),
                    ProcessorConfig::new(processor.clone()),
                );
                store
                    .apply(
                        Edit::Batch {
                            label: label(ADD_EFFECT),
                            edits: vec![Edit::AddEffect { track, slot, index }],
                        },
                        cx,
                    )
                    .map(|()| Pick::Effect(track))
                    .map_err(|error| error.to_string())
            })
        }
    }
}

/// The picker's lists; it shows why the last pick failed.
struct PluginPicker {
    error: Option<String>,
}

impl PluginPicker {
    /// One column of processors of `kind`: built-ins, then plugins by name.
    fn column(
        &self,
        kind: ProcessorKind,
        heading: &'static str,
        colors: ThemeColors,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let registry = AppState::global(cx)
            .engine
            .read(cx)
            .processors()
            .registry()
            .clone();
        let groups = group(&registry, kind);
        let plugins = groups
            .formats
            .into_values()
            .flat_map(|vendors| vendors.into_values().flatten());
        let entries: Vec<(ProcessorId, String)> =
            groups.builtins.into_iter().chain(plugins).collect();
        let rows = entries.into_iter().enumerate().map(|(index, (id, name))| {
            div()
                .id((SharedString::from(heading), index))
                .px_1()
                .rounded(px(studio_ui::CONTROL_CORNER))
                .truncate()
                .cursor_pointer()
                .hover(|style| style.bg(colors.hover))
                .control(Role::Button, cx)
                .aria_label(name.clone())
                .child(name)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.error = pick(&id, cx).err();
                    cx.notify();
                }))
                .into_any_element()
        });
        div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .child(div().text_color(colors.accent).pb_1().child(heading))
            .child(
                div()
                    .id(heading)
                    .h(px(LIST_HEIGHT))
                    .overflow_y_scroll()
                    .children(rows),
            )
            .into_any_element()
    }
}

impl Render for PluginPicker {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = theme(cx).colors;
        let instruments = self.column(ProcessorKind::Instrument, INSTRUMENTS, colors, cx);
        let effects = self.column(ProcessorKind::Effect, EFFECTS, colors, cx);
        div()
            .flex()
            .flex_col()
            .gap_2()
            .text_sm()
            .child(div().flex().gap_4().child(instruments).child(effects))
            .children(
                self.error
                    .clone()
                    .map(|error| div().text_color(colors.record).child(error)),
            )
    }
}
