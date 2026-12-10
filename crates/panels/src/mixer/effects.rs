//! Track inspector: the effect slots, output and sends of the selected track.

use std::rc::Rc;
use std::sync::Arc;

use gpui::component::{
    Sizable as _,
    button::{Button, ButtonVariants as _},
    menu::{DropdownMenu as _, PopupMenu, PopupMenuItem},
    tooltip::Tooltip,
};
use gpui::{
    AnyElement, App, InteractiveElement as _, IntoElement, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _, Window, div, prelude::FluentBuilder as _, px,
};
use studio_core::{
    Edit, EffectField, EffectSlot, EffectSlotId, MAX_EFFECT_SLOTS, MixerTrackIndex, ProcessorKey,
};
use studio_plugin::{ProcessorConfig, ProcessorId, ProcessorKind, Registry};
use studio_state::AppState;
use studio_ui::{FlGlyph, FlIcon, Knob, KnobSize, ThemeColors, theme};

use super::component::edits::apply_edit;
use super::config::*;
use super::strip::route_control;
use crate::param_editor::ParamEditor;
use crate::plugin_menu::{OnPick, add_processors, missing_name};

/// Ten slots, then the output picker and the sends of `index`.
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
            None => empty_row(index, position, count, &registry, colors),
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
        .children(rows.into_iter().map(|row| div().flex_shrink_0().child(row)))
        .child(
            div()
                .flex_shrink_0()
                .flex()
                .items_center()
                .gap(px(SLOT_GAP))
                .pt_1()
                .child(
                    div()
                        .flex_none()
                        .text_xs()
                        .text_color(colors.text_muted)
                        .child(OUTPUT_LABEL),
                )
                .child(div().flex_1().child(route_control(index, track.route_to))),
        )
        .child(super::sends::send_section(index, cx))
        .into_any_element()
}

fn effect_name(registry: &Registry, id: &ProcessorId) -> String {
    registry
        .get(id)
        .map_or_else(|| missing_name(id), |factory| factory.info().name.clone())
}

/// A slot row frame: menu arrow, then the caller's content.
fn slot_frame(colors: ThemeColors) -> gpui::Div {
    div()
        .h(px(SLOT_HEIGHT))
        .flex()
        .items_center()
        .gap(px(SLOT_GAP))
        .px_1()
        .rounded_sm()
        .bg(colors.panel_header)
}

/// The slot's right-pointing menu arrow.
fn slot_menu(
    id: impl Into<gpui::ElementId>,
    colors: ThemeColors,
    menu: impl Fn(PopupMenu, &mut Window, &mut gpui::Context<PopupMenu>) -> PopupMenu + 'static,
) -> impl IntoElement {
    Button::new(id)
        .ghost()
        .xsmall()
        .size(px(SLOT_MENU_SIZE))
        .tooltip(SLOT_MENU)
        .child(
            FlGlyph::new(FlIcon::MenuTriangle)
                .size(px(SLOT_GLYPH_SIZE))
                .color(colors.text),
        )
        .dropdown_menu(menu)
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
    let open = title.clone();
    let menu = move |menu: PopupMenu, _: &mut Window, _: &mut gpui::Context<PopupMenu>| {
        let open = open.clone();
        let menu = menu.item(PopupMenuItem::new(OPEN_EDITOR_LABEL).on_click(
            move |_, window, cx| {
                ParamEditor::open(ProcessorKey::Effect(id), open.clone(), window, cx);
            },
        ));
        let menu = move_item(menu, MOVE_UP_LABEL, position.checked_sub(1), id);
        let menu = move_item(
            menu,
            MOVE_DOWN_LABEL,
            (position + 1 < count).then_some(position + 1),
            id,
        );
        menu.separator().item(
            PopupMenuItem::new(REMOVE_EFFECT_LABEL).on_click(move |_, _, cx| {
                apply_edit(Edit::RemoveEffect { id }, cx);
            }),
        )
    };
    slot_frame(colors)
        .id(("effect", id.0 as usize))
        .child(slot_menu("menu", colors, menu))
        .child(
            div()
                .id("name")
                .flex_1()
                .min_w_0()
                .truncate()
                .text_xs()
                .cursor_pointer()
                .when(!enabled, |name| name.opacity(BYPASSED_OPACITY))
                .tooltip({
                    let title = title.clone();
                    move |window, cx| Tooltip::new(title.clone()).build(window, cx)
                })
                .on_click(move |_, window, cx| {
                    ParamEditor::open(ProcessorKey::Effect(id), title.clone(), window, cx);
                })
                .child(name),
        )
        .child(
            Knob::new("mix", slot.mix)
                .default_value(1.0)
                .size(KnobSize::Compact)
                .label(MIX_LABEL.into())
                .on_commit(move |value, _, cx| {
                    apply_edit(edit(EffectField::Mix(value.clamp(0.0, 1.0))), cx);
                }),
        )
        .child(
            div()
                .id("enabled")
                .flex_none()
                .size(px(SLOT_LED_SIZE))
                .rounded_full()
                .border_1()
                .border_color(colors.border)
                .bg(if enabled {
                    colors.led_on
                } else {
                    colors.led_off
                })
                .cursor_pointer()
                .tooltip(move |window, cx| {
                    Tooltip::new(if enabled { ENABLED_HINT } else { BYPASSED_HINT })
                        .build(window, cx)
                })
                .on_click(move |_, _, cx| {
                    apply_edit(bypass.clone(), cx);
                }),
        )
        .into_any_element()
}

fn move_item(
    menu: PopupMenu,
    label: &'static str,
    to: Option<usize>,
    id: EffectSlotId,
) -> PopupMenu {
    menu.item(
        PopupMenuItem::new(label)
            .disabled(to.is_none())
            .on_click(move |_, _, cx| {
                if let Some(to) = to {
                    apply_edit(Edit::MoveEffect { id, to }, cx);
                }
            }),
    )
}

/// An empty slot: italic grey "Slot N". Its menu adds an effect after the
/// last filled slot, since the chain has no gaps.
fn empty_row(
    index: MixerTrackIndex,
    position: usize,
    count: usize,
    registry: &Arc<Registry>,
    colors: ThemeColors,
) -> AnyElement {
    let registry = Arc::clone(registry);
    let menu = move |menu: PopupMenu, window: &mut Window, cx: &mut gpui::Context<PopupMenu>| {
        let on_pick: OnPick = Rc::new(move |id, _, _, cx| add_effect(index, id, count, cx));
        add_processors(menu, &registry, ProcessorKind::Effect, on_pick, window, cx)
    };
    slot_frame(colors)
        .id(("empty-slot", position))
        .child(slot_menu("menu", colors, menu))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .text_xs()
                .italic()
                .text_color(colors.text_muted)
                .child(format!("{SLOT_PREFIX} {}", position + 1)),
        )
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
