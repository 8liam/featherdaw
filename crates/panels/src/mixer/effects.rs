//! Track inspector: the effect slots, output and sends of the selected track.

use std::rc::Rc;
use std::sync::Arc;
use studio_ui::{ControlExt as _, TooltipExt as _};

use gpui::component::{
    Sizable as _,
    button::ButtonVariants as _,
    input::{Input, InputState},
    menu::{DropdownMenu as _, PopupMenu, PopupMenuItem},
};
use gpui::{
    AnyElement, App, AppContext as _, Context, Entity, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, Role, SharedString, StatefulInteractiveElement as _, Styled as _,
    WeakEntity, Window, div, prelude::FluentBuilder as _, px,
};
use studio_core::{
    AutomationTarget, Edit, EffectField, EffectSlot, EffectSlotId, MAX_EFFECT_SLOTS,
    MixerTrackIndex, ProcessorKey, SlotAutomation,
};
use studio_plugin::{ProcessorConfig, ProcessorId, ProcessorKind, Registry};
use studio_state::{AppState, ProjectEvent, create_automation_clip};
use studio_ui::{FlGlyph, FlIcon, Knob, KnobSize, ThemeColors, theme};

use super::component::edits::apply_edit;
use super::config::*;
use super::strip::route_control;
use super::types::{Inspector, Mixer, SlotRename};
use crate::automation_menu::{
    CREATE_AUTOMATION, CREATE_ENABLED_AUTOMATION, automation_action, link_action,
};
use crate::param_editor::ParamEditor;
use crate::plugin_menu::{OnPick, add_processors, missing_name};
use crate::plugin_sandbox::{crash_badge, sandbox_items};

impl Inspector {
    pub(super) fn new(mixer: WeakEntity<Mixer>, cx: &mut Context<Self>) -> Self {
        let app = AppState::global(cx);
        let (project, engine) = (app.project.clone(), app.engine.clone());
        Self {
            index: MixerTrackIndex::MASTER,
            mixer,
            _subscriptions: [
                cx.subscribe(&project, |_, _, _: &ProjectEvent, cx| cx.notify()),
                // Notifies on transport and registry changes, not per frame.
                cx.observe(&engine, |_, _, cx| cx.notify()),
            ],
        }
    }

    /// Shows `index`, re-rendering only when it changed.
    pub(super) fn show(&mut self, index: MixerTrackIndex, cx: &mut Context<Self>) {
        if self.index != index {
            self.index = index;
            cx.notify();
        }
    }
}

impl Render for Inspector {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        effect_column(self.index, None, self.mixer.clone(), cx)
    }
}

/// The title of the editor of slot `id`: the track, then the effect.
pub fn effect_title(id: EffectSlotId, cx: &App) -> Option<String> {
    let app = AppState::global(cx);
    let tracks = &app.project.read(cx).project().mixer.tracks;
    let (track, slot) = tracks.iter().find_map(|track| {
        let slot = track.effects.iter().find(|slot| slot.id == id)?;
        Some((track, slot))
    })?;
    let name = slot.name.clone().unwrap_or_else(|| {
        let registry = app.engine.read(cx).processors().registry();
        effect_name(registry, &slot.processor.processor)
    });
    Some(format!("{}: {name}", track.name))
}

/// Ten slots, then the output picker and the sends of `index`. `rename` is
/// the slot whose name is being edited, if any.
pub(super) fn effect_column(
    index: MixerTrackIndex,
    rename: Option<&SlotRename>,
    mixer: WeakEntity<Mixer>,
    cx: &App,
) -> AnyElement {
    let colors = theme(cx).colors;
    let app = AppState::global(cx);
    let Some(track) = app.project.read(cx).project().mixer_track(index) else {
        return div().into_any_element();
    };
    let target_name = app
        .project
        .read(cx)
        .project()
        .mixer_track(track.route_to)
        .map(|target| target.name.clone())
        .unwrap_or_default();
    let registry = app.engine.read(cx).processors().registry().clone();
    let count = track.effects.len();
    let rows = (0..MAX_EFFECT_SLOTS)
        .map(|position| match track.effects.get(position) {
            Some(slot) => {
                let name = slot
                    .name
                    .clone()
                    .unwrap_or_else(|| effect_name(&registry, &slot.processor.processor));
                let title = format!("{}: {name}", track.name);
                let row = SlotRow {
                    slot,
                    name,
                    title,
                    position,
                    count,
                    rename: rename
                        .filter(|rename| rename.slot == slot.id)
                        .map(|rename| rename.input.clone()),
                };
                effect_row(row, &registry, mixer.clone(), cx)
            }
            None => empty_row(index, position, count, &registry, colors),
        })
        .collect::<Vec<_>>();
    div()
        .id("mixer-effects")
        .flex_none()
        .w_full()
        .h_full()
        .flex()
        .flex_col()
        .gap(px(SLOT_GAP))
        .p_1()
        .overflow_y_scroll()
        .border_t_1()
        .border_color(colors.border)
        .bg(colors.panel)
        .children(rows.into_iter().map(|row| div().flex_shrink_0().child(row)))
        .child(
            div()
                .flex_shrink_0()
                .h(px(OUTPUT_HEIGHT))
                .flex()
                .items_center()
                .gap(px(SLOT_CONTROL_GAP))
                .child(
                    div()
                        .flex_none()
                        .text_xs()
                        .text_color(colors.text_muted)
                        .child(OUTPUT_LABEL),
                )
                .child(
                    div()
                        .flex_1()
                        .child(route_control(index, track.route_to, &target_name)),
                ),
        )
        .child(super::sends::send_section(index, cx))
        .child(super::inputs::input_section(index, mixer, cx))
        .into_any_element()
}

pub(super) fn effect_name(registry: &Registry, id: &ProcessorId) -> String {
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
        .gap(px(SLOT_CONTROL_GAP))
        .px_1()
        .rounded(px(studio_ui::CONTROL_CORNER))
        .bg(colors.panel_header)
}

/// The slot's right-pointing menu arrow.
fn slot_menu(
    id: impl Into<gpui::ElementId>,
    colors: ThemeColors,
    menu: impl Fn(PopupMenu, &mut Window, &mut gpui::Context<PopupMenu>) -> PopupMenu + 'static,
) -> impl IntoElement {
    studio_ui::button(id)
        .ghost()
        .xsmall()
        .size(px(SLOT_MENU_SIZE))
        .tip(SLOT_MENU)
        .child(
            FlGlyph::new(FlIcon::MenuTriangle)
                .size(px(SLOT_GLYPH_SIZE))
                .color(colors.text),
        )
        .dropdown_menu(menu)
}

/// What one filled slot row shows.
struct SlotRow<'a> {
    slot: &'a EffectSlot,
    name: String,
    title: String,
    position: usize,
    count: usize,
    /// The name field, while this slot is being renamed.
    rename: Option<Entity<InputState>>,
}

fn effect_row(
    row: SlotRow<'_>,
    registry: &Arc<Registry>,
    mixer: WeakEntity<Mixer>,
    cx: &App,
) -> AnyElement {
    let colors = theme(cx).colors;
    let SlotRow {
        slot,
        name,
        title,
        position,
        count,
        rename,
    } = row;
    let id = slot.id;
    let enabled = slot.enabled;
    let named = slot.name.is_some();
    let edit = move |field| Edit::SetEffect { id, field };
    let bypass = edit(EffectField::Enabled(!enabled));
    let open = title.clone();
    let registry = Arc::clone(registry);
    let menu = move |menu: PopupMenu, window: &mut Window, cx: &mut gpui::Context<PopupMenu>| {
        let open = open.clone();
        let menu = menu.item(
            PopupMenuItem::new(OPEN_EDITOR_LABEL).on_click(move |_, _, cx| {
                ParamEditor::open(ProcessorKey::Effect(id), open.clone(), cx);
            }),
        );
        let registry = Arc::clone(&registry);
        let menu = menu.submenu(REPLACE_EFFECT_LABEL, window, cx, move |menu, window, cx| {
            let on_pick: OnPick = Rc::new(move |processor, _, _, cx| replace(id, processor, cx));
            add_processors(menu, &registry, ProcessorKind::Effect, on_pick, window, cx)
        });
        let rename = mixer.clone();
        let menu = menu.item(PopupMenuItem::new(RENAME_EFFECT_LABEL).on_click(
            move |_, window, cx| {
                let _ = rename.update(cx, |mixer, cx| mixer.start_slot_rename(id, window, cx));
            },
        ));
        let menu = if named {
            menu.item(
                PopupMenuItem::new(RESET_EFFECT_NAME_LABEL).on_click(move |_, _, cx| {
                    apply_edit(edit(EffectField::Name(None)), cx);
                }),
            )
        } else {
            menu
        };
        let menu = menu.item(PopupMenuItem::new(CREATE_ENABLED_AUTOMATION).on_click(
            move |_, _, cx| {
                create_automation_clip(
                    AutomationTarget::EffectSlot {
                        slot: id,
                        param: SlotAutomation::Enabled,
                    },
                    cx,
                );
            },
        ));
        let menu = sandbox_items(menu, ProcessorKey::Effect(id), window, cx);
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
    let label: AnyElement = match rename {
        Some(input) => div()
            .flex_1()
            .min_w_0()
            .child(Input::new(&input).xsmall())
            .into_any_element(),
        None => slot_name(id, name.clone(), title, enabled, cx),
    };
    let dragged = DraggedSlot {
        id,
        name: name.into(),
    };
    let mix_text = (slot.mix < 1.0).then(|| format!("{:.0}%", slot.mix * PERCENT));
    slot_frame(colors)
        .id(("effect", id.0 as usize))
        .drag_over::<DraggedSlot>(move |style, _, _, _| style.bg(colors.selected))
        .on_drop(move |dragged: &DraggedSlot, _, cx| {
            if dragged.id != id {
                apply_edit(
                    Edit::MoveEffect {
                        id: dragged.id,
                        to: position,
                    },
                    cx,
                );
            }
        })
        .child(slot_menu("menu", colors, menu))
        .child(
            div()
                .id("grip")
                .flex_none()
                .cursor_grab()
                .tip(DRAG_SLOT_HINT)
                .on_drag(dragged, |dragged, _, _, cx| cx.new(|_| dragged.clone()))
                .child(
                    FlGlyph::new(FlIcon::FxSlot)
                        .size(px(SLOT_GLYPH_SIZE))
                        .color(colors.text_muted),
                ),
        )
        .child(label)
        .children(crash_badge(ProcessorKey::Effect(id), cx))
        .children(mix_text.map(|text| {
            div()
                .flex_none()
                .text_xs()
                .text_color(colors.text_muted)
                .child(text)
        }))
        .child(
            Knob::new("mix", slot.mix)
                .default_value(1.0)
                .size(KnobSize::Compact)
                .label(MIX_LABEL.into())
                .on_commit(move |value, _, cx| {
                    let mix = value.clamp(0.0, 1.0);
                    capture(id, SlotAutomation::Mix, f64::from(mix), cx);
                    apply_edit(edit(EffectField::Mix(mix)), cx);
                })
                .context_action(automation_action(
                    CREATE_AUTOMATION,
                    AutomationTarget::EffectSlot {
                        slot: id,
                        param: SlotAutomation::Mix,
                    },
                ))
                .context_action(link_action(AutomationTarget::EffectSlot {
                    slot: id,
                    param: SlotAutomation::Mix,
                })),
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
                .tip(if enabled { ENABLED_HINT } else { BYPASSED_HINT })
                .control(Role::Switch, cx)
                .aria_toggled(enabled.into())
                .on_click(move |_, _, cx| {
                    let on = f64::from(u8::from(!enabled));
                    capture(id, SlotAutomation::Enabled, on, cx);
                    apply_edit(bypass.clone(), cx);
                }),
        )
        .into_any_element()
}

/// Keeps a slot change for automation recording and as the last tweaked
/// control.
fn capture(slot: EffectSlotId, param: SlotAutomation, plain: f64, cx: &mut App) {
    let engine = AppState::global(cx).engine.clone();
    engine.update(cx, |engine, _| {
        engine.touch_automation(AutomationTarget::EffectSlot { slot, param }, plain);
    });
}

/// The slot name: a click opens the effect's editor.
fn slot_name(id: EffectSlotId, name: String, title: String, enabled: bool, cx: &App) -> AnyElement {
    div()
        .id("name")
        .flex_1()
        .min_w_0()
        .truncate()
        .text_xs()
        .cursor_pointer()
        .when(!enabled, |name| name.opacity(BYPASSED_OPACITY))
        .tip(title.clone())
        .control(Role::Button, cx)
        .on_click(move |_, _, cx| {
            ParamEditor::open(ProcessorKey::Effect(id), title.clone(), cx);
        })
        .child(name)
        .into_any_element()
}

/// An effect slot being dragged to another place in the chain.
#[derive(Clone)]
pub(crate) struct DraggedSlot {
    id: EffectSlotId,
    name: SharedString,
}

impl Render for DraggedSlot {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = theme(cx).colors;
        div()
            .px_2()
            .py_1()
            .rounded(px(studio_ui::CONTROL_CORNER))
            .text_xs()
            .bg(colors.panel_header)
            .border_1()
            .border_color(colors.accent)
            .text_color(colors.text)
            .child(self.name.clone())
    }
}

/// Swaps the slot's processor for `processor`, starting from its defaults.
fn replace(id: EffectSlotId, processor: ProcessorId, cx: &mut App) {
    apply_edit(
        Edit::SetProcessor {
            target: ProcessorKey::Effect(id),
            config: ProcessorConfig::new(processor),
        },
        cx,
    );
}

/// Saves the name typed into `input`; an empty name restores the
/// processor's name.
pub(super) fn rename_slot(id: EffectSlotId, input: &Entity<InputState>, cx: &mut App) {
    let typed = input.read(cx).value();
    let name = typed.trim();
    let name = (!name.is_empty()).then(|| name.to_owned());
    let project = AppState::global(cx).project.read(cx).project();
    if project.effect(id).is_some_and(|slot| slot.name != name) {
        apply_edit(
            Edit::SetEffect {
                id,
                field: EffectField::Name(name),
            },
            cx,
        );
    }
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
        .drag_over::<DraggedSlot>(move |style, _, _, _| style.bg(colors.selected))
        .on_drop(move |dragged: &DraggedSlot, _, cx| {
            // The chain has no gaps: a drop past the end moves to the end.
            if let Some(to) = count.checked_sub(1) {
                apply_edit(Edit::MoveEffect { id: dragged.id, to }, cx);
            }
        })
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
