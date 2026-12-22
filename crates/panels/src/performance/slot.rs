//! Track columns, slots and scene buttons.

use gpui::component::menu::ContextMenuExt as _;
use gpui::{
    Context, Div, InteractiveElement as _, IntoElement, MouseButton, ParentElement as _,
    SharedString, Stateful, StatefulInteractiveElement as _, Styled as _, div,
    prelude::FluentBuilder as _, px, relative,
};
use studio_core::audio::LaunchTarget;
use studio_core::{LaunchMode, MAX_LAUNCH_SCENES, PlaylistTrackId};
use studio_plugin::builtin::note_name;
use studio_ui::{FlGlyph, FlIcon, ThemeColors, TooltipExt as _, theme};

use super::config::*;
use super::slot_menu::slot_menu;
use super::types::{Cell, CellSlot, Column, Performance};

impl Performance {
    /// The scene buttons and "Stop all", beside the tracks.
    pub(super) fn render_scenes(&self, enabled: bool, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = theme(cx).colors;
        let scenes: Vec<_> = (0..MAX_LAUNCH_SCENES)
            .map(|scene| {
                button(("scene", usize::from(scene)), SLOT_HEIGHT, &colors)
                    .debug_selector(move || format!("performance-scene-{scene}"))
                    .when(!enabled, |button| button.opacity(OFF_OPACITY))
                    .tip(SCENE_HINT)
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, _, cx| {
                            this.press(LaunchTarget::Scene(scene), cx);
                        }),
                    )
                    .child(glyph(FlIcon::Play, &colors))
                    .child(format!("{SCENE} {}", scene + 1))
            })
            .collect();
        div()
            .flex()
            .flex_none()
            .flex_col()
            .gap(px(GAP))
            .w(px(SCENE_WIDTH))
            .child(div().h(px(TRACK_HEIGHT)))
            .children(scenes)
            .child(
                button("stop-all", STOP_HEIGHT, &colors)
                    .debug_selector(|| "performance-stop-all".into())
                    .on_click(cx.listener(|this, _, _, cx| this.stop(None, cx)))
                    .child(glyph(FlIcon::Stop, &colors))
                    .child(STOP_ALL),
            )
    }

    /// One track: its name, a slot per scene and a stop button.
    pub(super) fn render_column(
        &self,
        column: Column,
        enabled: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let colors = theme(cx).colors;
        let track = column.track;
        let cells: Vec<_> = (0..MAX_LAUNCH_SCENES)
            .zip(column.cells)
            .map(|(scene, cell)| {
                self.render_cell(track, scene, cell, enabled, cx)
                    .into_any_element()
            })
            .collect();
        div()
            .id(("performance-track", track.0 as usize))
            .flex()
            .flex_none()
            .flex_col()
            .gap(px(GAP))
            .w(px(COLUMN_WIDTH))
            .mr(px(GAP))
            .child(
                div()
                    .h(px(TRACK_HEIGHT))
                    .px(px(CELL_PADDING))
                    .flex()
                    .items_center()
                    .border_b(px(OUTLINE))
                    .border_color(column.color)
                    .text_size(px(NAME_SIZE))
                    .child(div().truncate().child(column.name)),
            )
            .children(cells)
            .child(
                button("stop-track", STOP_HEIGHT, &colors)
                    .debug_selector(move || format!("performance-stop-{}", track.0))
                    .when(column.stopping, |button| button.border_color(colors.accent))
                    .tip(STOP_TRACK_HINT)
                    .on_click(cx.listener(move |this, _, _, cx| this.stop(Some(track), cx)))
                    .child(FlGlyph::new(FlIcon::Stop).size(px(GLYPH_SIZE)).color(
                        if column.playing {
                            colors.accent
                        } else {
                            colors.text_muted
                        },
                    )),
            )
    }

    fn render_cell(
        &self,
        track: PlaylistTrackId,
        scene: u8,
        cell: Cell,
        enabled: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let colors = theme(cx).colors;
        let color = cell.slot.as_ref().and_then(|slot| slot.color);
        let face = color.unwrap_or(colors.tool_face);
        let outline = if cell.progress.is_some() {
            colors.led_on
        } else if cell.queued {
            colors.accent
        } else {
            colors.border
        };
        let ink = if color.is_some() {
            colors.ink_on(face)
        } else {
            colors.text
        };
        let filled = cell.slot.is_some();
        div()
            .id(("slot", usize::from(scene)))
            .debug_selector(move || format!("performance-slot-{}-{scene}", track.0))
            .relative()
            .flex_none()
            .h(px(SLOT_HEIGHT))
            .w_full()
            .overflow_hidden()
            .rounded(px(CORNER))
            .border(px(OUTLINE))
            .border_color(outline)
            .when(cell.queued, |slot| slot.border_dashed())
            .bg(if filled { face } else { colors.step_off })
            .text_color(ink)
            .hover(|slot| slot.border_color(colors.accent_hover))
            .when(!enabled, |slot| slot.opacity(OFF_OPACITY))
            .cursor_pointer()
            .tip(if filled { SLOT_HINT } else { EMPTY_HINT })
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _, _, cx| this.press_cell(track, scene, cx)),
            )
            .children(cell.slot.map(slot_text))
            .children(cell.progress.map(|progress| {
                div()
                    .debug_selector(move || format!("performance-progress-{}-{scene}", track.0))
                    .absolute()
                    .left_0()
                    .bottom_0()
                    .h(px(PROGRESS_HEIGHT))
                    .w(relative(progress))
                    .bg(ink)
            }))
            .context_menu(move |menu, window, cx| slot_menu(menu, track, scene, window, cx))
    }
}

/// The clip name over the slot's mode and MIDI key.
fn slot_text(slot: CellSlot) -> impl IntoElement {
    let mode = MODE_LABELS
        .into_iter()
        .find_map(|(mode, label)| (mode == slot.mode).then_some(label))
        // Trigger is what an unmarked slot does.
        .filter(|_| slot.mode != LaunchMode::Trigger);
    div()
        .size_full()
        .px(px(CELL_PADDING))
        .flex()
        .flex_col()
        .child(div().truncate().text_size(px(NAME_SIZE)).child(slot.name))
        .child(
            div()
                .flex()
                .justify_between()
                .text_size(px(DETAIL_SIZE))
                .child(SharedString::from(mode.unwrap_or_default()))
                .children(slot.key.map(note_name)),
        )
}

/// A flat button of the grid.
fn button(id: impl Into<gpui::ElementId>, height: f32, colors: &ThemeColors) -> Stateful<Div> {
    let hover = colors.hover;
    div()
        .id(id)
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .gap(px(GAP))
        .h(px(height))
        .w_full()
        .rounded(px(CORNER))
        .border(px(OUTLINE))
        .border_color(colors.border)
        .bg(colors.tool_face)
        .text_size(px(NAME_SIZE))
        .cursor_pointer()
        .hover(move |button| button.bg(hover))
}

fn glyph(icon: FlIcon, colors: &ThemeColors) -> FlGlyph {
    FlGlyph::new(icon)
        .size(px(GLYPH_SIZE))
        .color(colors.text_muted)
}
