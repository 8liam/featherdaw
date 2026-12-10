//! The effect chain of the selected mixer track.

use std::rc::Rc;
use std::sync::Arc;

use gpui::component::{
    Disableable as _, IconName, Sizable as _,
    button::{Button, ButtonVariants as _},
    menu::DropdownMenu as _,
};
use gpui::{
    AnyElement, App, InteractiveElement as _, IntoElement, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _, div, prelude::FluentBuilder as _, px,
};
use studio_core::{Edit, EffectField, EffectSlot, MAX_EFFECT_SLOTS, MixerTrackIndex, ProcessorKey};
use studio_plugin::{ProcessorConfig, ProcessorId, ProcessorKind, Registry};
use studio_state::AppState;
use studio_ui::{Knob, ThemeColors, theme};

use super::component::edits::apply_edit;
use super::config::*;
use crate::param_editor::ParamEditor;
use crate::plugin_menu::{OnPick, add_processors, missing_name};

/// Slot list for `index`: one row per effect, then "add", then empty slots.
pub(super) fn effect_column(index: MixerTrackIndex, cx: &App) -> AnyElement {
    let colors = theme(cx).colors;
    let app = AppState::global(cx);
    let Some(track) = app.project.read(cx).project().mixer_track(index) else {
        return div().into_any_element();
    };
    let registry = app.engine.read(cx).processors().registry().clone();
    let count = track.effects.len();
    let rows = (0..MAX_EFFECT_SLOTS)
        .map(|position| match track.effects.get(position) {
            Some(slot) => {
                let name = effect_name(&registry, &slot.processor.processor);
                let title = format!("{}: {name}", track.name);
                effect_row(slot, name, title, position, count, colors)
            }
            None if position == count => add_row(index, position, &registry),
            None => empty_row(colors),
        })
        .collect::<Vec<_>>();
    div()
        .id("mixer-effects")
        .flex_none()
        .w(px(EFFECTS_WIDTH))
        .h_full()
        .flex()
        .flex_col()
        .gap_1()
        .p_1()
        .overflow_y_scroll()
        .border_l_1()
        .border_color(colors.border)
        .bg(colors.panel)
        .child(
            div()
                .flex_shrink_0()
                .text_xs()
                .truncate()
                .text_color(colors.text_muted)
                .child(format!("{EFFECTS_TITLE}: {}", track.name)),
        )
        .children(rows.into_iter().map(|row| div().flex_shrink_0().child(row)))
        .child(super::sends::send_section(index, cx))
        .into_any_element()
}

fn effect_name(registry: &Registry, id: &ProcessorId) -> String {
    registry
        .get(id)
        .map_or_else(|| missing_name(id), |factory| factory.info().name.clone())
}

fn effect_row(
    slot: &EffectSlot,
    name: String,
    title: String,
    position: usize,
    count: usize,
    colors: ThemeColors,
) -> AnyElement {
    let id = slot.id;
    let enabled = slot.enabled;
    let edit = move |field| Edit::SetEffect { id, field };
    let bypass = edit(EffectField::Enabled(!enabled));
    div()
        .id(("effect", id.0 as usize))
        .h(px(EFFECT_ROW_HEIGHT))
        .flex()
        .items_center()
        .gap_1()
        .child(
            Button::new("enabled")
                .xsmall()
                .label(if enabled {
                    ENABLED_LABEL
                } else {
                    BYPASSED_LABEL
                })
                .tooltip(if enabled { ENABLED_HINT } else { BYPASSED_HINT })
                .toggled(enabled)
                .on_click(move |_, _, cx| {
                    apply_edit(bypass.clone(), cx);
                }),
        )
        .child(
            div()
                .flex_none()
                .w(px(SLOT_NUMBER_WIDTH))
                .text_xs()
                .text_color(colors.text_muted)
                .child((position + 1).to_string()),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .when(!enabled, |name| name.opacity(BYPASSED_OPACITY))
                .child(
                    Button::new("name")
                        .xsmall()
                        .ghost()
                        .w_full()
                        .label(name)
                        .tooltip(title.clone())
                        .on_click(move |_, window, cx| {
                            ParamEditor::open(ProcessorKey::Effect(id), title.clone(), window, cx);
                        }),
                ),
        )
        .child(
            Knob::new("mix", slot.mix)
                .default_value(1.0)
                .label(MIX_LABEL.into())
                .on_commit(move |value, _, cx| {
                    apply_edit(edit(EffectField::Mix(value.clamp(0.0, 1.0))), cx);
                }),
        )
        .child(move_button(
            "up",
            IconName::ChevronUp,
            MOVE_UP_LABEL,
            position.checked_sub(1),
            id,
        ))
        .child(move_button(
            "down",
            IconName::ChevronDown,
            MOVE_DOWN_LABEL,
            (position + 1 < count).then_some(position + 1),
            id,
        ))
        .child(
            Button::new("remove")
                .xsmall()
                .ghost()
                .icon(IconName::Close)
                .tooltip(REMOVE_EFFECT_LABEL)
                .on_click(move |_, _, cx| {
                    apply_edit(Edit::RemoveEffect { id }, cx);
                }),
        )
        .into_any_element()
}

fn move_button(
    element: &'static str,
    icon: IconName,
    tooltip: &'static str,
    to: Option<usize>,
    id: studio_core::EffectSlotId,
) -> impl IntoElement {
    Button::new(element)
        .xsmall()
        .ghost()
        .icon(icon)
        .tooltip(tooltip)
        .disabled(to.is_none())
        .on_click(move |_, _, cx| {
            if let Some(to) = to {
                apply_edit(Edit::MoveEffect { id, to }, cx);
            }
        })
}

fn add_row(index: MixerTrackIndex, position: usize, registry: &Arc<Registry>) -> AnyElement {
    let registry = Arc::clone(registry);
    Button::new("add-effect")
        .xsmall()
        .w_full()
        .icon(IconName::Plus)
        .label(ADD_EFFECT_LABEL)
        .dropdown_menu(move |menu, window, cx| {
            let on_pick: OnPick = Rc::new(move |id, _, _, cx| add_effect(index, id, position, cx));
            add_processors(menu, &registry, ProcessorKind::Effect, on_pick, window, cx)
        })
        .into_any_element()
}

fn empty_row(colors: ThemeColors) -> AnyElement {
    div()
        .h(px(EFFECT_ROW_HEIGHT))
        .flex()
        .items_center()
        .px_1()
        .text_xs()
        .text_color(colors.text_muted)
        .border_1()
        .border_color(colors.border)
        .rounded_sm()
        .child(EMPTY_SLOT_LABEL)
        .into_any_element()
}

fn add_effect(track: MixerTrackIndex, processor: ProcessorId, index: usize, cx: &mut App) {
    let project = AppState::global(cx).project.clone();
    let result = project.update(cx, |store, cx| {
        let id = store.allocate_effect_slot_id();
        let slot = EffectSlot::new(id, ProcessorConfig::new(processor));
        store.apply(Edit::AddEffect { track, slot, index }, cx)
    });
    if let Err(error) = result {
        tracing::warn!(%error, "adding an effect failed");
    }
}
