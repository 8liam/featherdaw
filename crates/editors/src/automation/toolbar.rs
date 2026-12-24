//! The envelope editor's tool rows: target and links, segment shapes,
//! snap and clipboard, and the LFO tool. Every change is one undo step.

use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, Context, ElementId, InteractiveElement as _, IntoElement, ParentElement as _, Role,
    SharedString, Stateful, StatefulInteractiveElement as _, Styled as _, div, px,
};
use studio_core::{
    AutomationTarget, ControllerLink, CurveShape, LfoFill, LinkSource, LinkTarget, Project,
    fill_lfo,
};
use studio_state::{AppState, automation_source, open_link_dialog};
use studio_ui::{ControlExt as _, ThemeColors, theme};

use super::config::*;
use super::model;
use super::types::AutomationEditor;

/// Moves one LFO setting to its next option.
type Step = fn(&mut AutomationEditor);

/// A clickable label, lit when `active`.
fn chip(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    active: bool,
    colors: ThemeColors,
) -> Stateful<gpui::Div> {
    let label = label.into();
    div()
        .id(id)
        .control_in(Role::Button, colors)
        .aria_label(label.clone())
        .px_2()
        .py_1()
        .rounded(px(studio_ui::CONTROL_CORNER))
        .cursor_pointer()
        .text_xs()
        .bg(if active { colors.accent } else { colors.panel })
        .when(active, |this| this.text_color(colors.border))
        .child(label)
}

/// How a hardware link reads in the link view: "CC 7 ch 2".
fn describe(link: &ControllerLink) -> String {
    let source = match link.source {
        LinkSource::Cc => format!("{CC_PREFIX} {}", link.cc),
        LinkSource::Note => format!("{NOTE_PREFIX} {}", link.cc),
        LinkSource::PitchBend => PITCH_BEND.to_owned(),
    };
    match link.midi_channel {
        Some(channel) => format!("{source} {MIDI_CHANNEL_PREFIX} {}", channel + 1),
        None => source,
    }
}

/// Hardware links and internal controllers that drive `target`.
fn links_to(project: &Project, target: AutomationTarget) -> Vec<String> {
    let hardware = project
        .controller_links
        .iter()
        .filter(|link| link.target == LinkTarget::Value(target))
        .map(describe);
    let internal = project
        .controllers
        .iter()
        .filter(|controller| controller.targets.iter().any(|link| link.target == target))
        .map(|controller| controller.name.clone());
    hardware.chain(internal).collect()
}

/// The next index of an option list, wrapping.
fn next(index: usize, len: usize) -> usize {
    (index + 1) % len.max(1)
}

impl AutomationEditor {
    fn target(&self, cx: &gpui::App) -> Option<AutomationTarget> {
        let project = AppState::global(cx).project.read(cx).project();
        project
            .automation(self.id)
            .map(|automation| automation.target)
    }

    /// The target's name and what links to it, with the button that opens
    /// "Link to controller" for it.
    pub(super) fn target_row(&self, cx: &mut Context<Self>) -> AnyElement {
        let colors = theme(cx).colors;
        let app = AppState::global(cx);
        let project = app.project.read(cx).project();
        let Some(automation) = project.automation(self.id) else {
            return div().into_any_element();
        };
        let target = automation.target;
        let name = automation_source(project, app.engine.read(cx).processors(), target)
            .map_or_else(|| automation.name.clone(), |(name, _)| name);
        let links = links_to(project, target);
        let linked = if links.is_empty() {
            NOT_LINKED.to_owned()
        } else {
            links.join(LINK_SEPARATOR)
        };
        div()
            .flex()
            .items_center()
            .gap_2()
            .text_xs()
            .child(format!("{TARGET_LABEL}: {name}"))
            .child(
                div()
                    .text_color(colors.text_muted)
                    .child(format!("{LINKS_LABEL}: {linked}")),
            )
            .child(
                chip((TOOL_ID, LINK_TOOL), LINK_BUTTON, false, colors).on_click(cx.listener(
                    move |_, _, window, cx| {
                        open_link_dialog(LinkTarget::Value(target), window, cx);
                    },
                )),
            )
            .into_any_element()
    }

    /// Segment shape buttons for the selected points.
    pub(super) fn shape_row(&self, cx: &mut Context<Self>) -> AnyElement {
        let colors = theme(cx).colors;
        let points = self.points(cx).unwrap_or_default();
        let shapes: Vec<CurveShape> = self
            .selected
            .iter()
            .filter_map(|index| points.get(*index))
            .map(|point| point.shape)
            .collect();
        let buttons = SHAPES.iter().enumerate().map(|(index, (option, label))| {
            let option = *option;
            let active = !shapes.is_empty() && shapes.iter().all(|shape| *shape == option);
            chip((SHAPE_ID, index), *label, active, colors)
                .aria_toggled(active.into())
                .on_click(cx.listener(move |editor, _, _, cx| editor.set_shape(option, cx)))
        });
        div()
            .flex()
            .items_center()
            .gap_2()
            .child(div().text_xs().child(SHAPE_LABEL))
            .children(buttons)
            .when(shapes.is_empty(), |this| {
                this.child(
                    div()
                        .text_xs()
                        .text_color(colors.text_muted)
                        .child(NO_SELECTION),
                )
            })
            .into_any_element()
    }

    /// Snap, clipboard and "init from current value".
    pub(super) fn tool_row(&self, cx: &mut Context<Self>) -> AnyElement {
        let colors = theme(cx).colors;
        div()
            .flex()
            .items_center()
            .gap_2()
            .child(
                chip((TOOL_ID, SNAP_TOOL), SNAP_LABEL, self.snap, colors)
                    .aria_toggled(self.snap.into())
                    .on_click(cx.listener(|editor, _, _, cx| {
                        editor.snap = !editor.snap;
                        cx.notify();
                    })),
            )
            .child(
                chip((TOOL_ID, COPY_TOOL), COPY_LABEL, false, colors)
                    .on_click(cx.listener(|editor, _, _, cx| editor.copy(cx))),
            )
            .child(
                chip((TOOL_ID, PASTE_TOOL), PASTE_LABEL, false, colors)
                    .on_click(cx.listener(|editor, _, _, cx| editor.paste(cx))),
            )
            .child(
                chip((TOOL_ID, DELETE_TOOL), DELETE_LABEL, false, colors)
                    .on_click(cx.listener(|editor, _, _, cx| editor.delete_selection(cx))),
            )
            .child(
                chip((TOOL_ID, INIT_TOOL), INIT_LABEL, false, colors)
                    .on_click(cx.listener(|editor, _, _, cx| editor.init_current(cx))),
            )
            .into_any_element()
    }

    /// The LFO tool: click a setting to step through its options.
    pub(super) fn lfo_row(&self, cx: &mut Context<Self>) -> AnyElement {
        let colors = theme(cx).colors;
        let lfo = self.lfo;
        let settings: [(String, Step); LFO_SETTINGS] = [
            (LFO_SHAPES[lfo.shape].1.to_owned(), |editor| {
                editor.lfo.shape = next(editor.lfo.shape, LFO_SHAPES.len());
            }),
            (
                format!("{RATE_LABEL} {}", LFO_RATES[lfo.rate].1),
                |editor| {
                    editor.lfo.rate = next(editor.lfo.rate, LFO_RATES.len());
                },
            ),
            (
                format!("{AMPLITUDE_LABEL} {}", LFO_AMPLITUDES[lfo.amplitude]),
                |editor| editor.lfo.amplitude = next(editor.lfo.amplitude, LFO_AMPLITUDES.len()),
            ),
            (
                format!("{PHASE_LABEL} {}", LFO_PHASES[lfo.phase]),
                |editor| {
                    editor.lfo.phase = next(editor.lfo.phase, LFO_PHASES.len());
                },
            ),
            (
                format!("{TENSION_LABEL} {}", LFO_TENSIONS[lfo.tension]),
                |editor| editor.lfo.tension = next(editor.lfo.tension, LFO_TENSIONS.len()),
            ),
        ];
        let chips = settings
            .into_iter()
            .enumerate()
            .map(|(index, (label, step))| {
                chip((LFO_ID, index), label, false, colors).on_click(cx.listener(
                    move |editor, _, _, cx| {
                        step(editor);
                        cx.notify();
                    },
                ))
            });
        div()
            .flex()
            .items_center()
            .gap_2()
            .child(div().text_xs().child(LFO_LABEL))
            .children(chips)
            .child(
                chip((LFO_ID, LFO_SETTINGS), LFO_APPLY, true, colors)
                    .on_click(cx.listener(|editor, _, _, cx| editor.apply_lfo(cx))),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(colors.text_muted)
                    .child(LFO_APPLY_HINT),
            )
            .into_any_element()
    }

    pub(super) fn set_shape(&mut self, shape: CurveShape, cx: &mut Context<Self>) {
        let Some(mut points) = self.points(cx) else {
            return;
        };
        for index in &self.selected {
            if let Some(point) = points.get_mut(*index) {
                point.shape = shape;
            }
        }
        self.commit(points, cx);
    }

    pub(super) fn copy(&mut self, cx: &mut Context<Self>) {
        if let Some(points) = self.points(cx) {
            self.clipboard = model::copy_selection(&points, &self.selected);
        }
    }

    pub(super) fn paste(&mut self, cx: &mut Context<Self>) {
        let Some(points) = self.points(cx) else {
            return;
        };
        if self.clipboard.is_empty() {
            return;
        }
        let (pasted, selected) = model::paste(&points, &self.clipboard, self.cursor);
        self.selected = selected;
        self.commit(pasted, cx);
    }

    pub(super) fn delete_selection(&mut self, cx: &mut Context<Self>) {
        let Some(mut points) = self.points(cx) else {
            return;
        };
        if model::remove_selection(&mut points, &self.selected) {
            self.selected.clear();
            self.commit(points, cx);
        }
    }

    /// Holds the target's current value over the clip, as FL's "init from
    /// current value".
    pub(super) fn init_current(&mut self, cx: &mut Context<Self>) {
        let (Some(points), Some(target)) = (self.points(cx), self.target(cx)) else {
            return;
        };
        let app = AppState::global(cx);
        let project = app.project.read(cx).project();
        let source = automation_source(project, app.engine.read(cx).processors(), target);
        let Some((_, value)) = source else {
            let workspace = app.workspace.clone();
            workspace.update(cx, |state, cx| {
                state.set_hint(INIT_UNAVAILABLE.to_owned(), cx)
            });
            return;
        };
        self.selected.clear();
        let flat = model::flat_at(&points, value, Self::bar(cx));
        self.commit(flat, cx);
    }

    pub(super) fn apply_lfo(&mut self, cx: &mut Context<Self>) {
        let Some(points) = self.points(cx) else {
            return;
        };
        let (start, end) = model::fill_range(&points, &self.selected, Self::bar(cx));
        let lfo = LfoFill {
            shape: LFO_SHAPES[self.lfo.shape].0,
            rate: LFO_RATES[self.lfo.rate].0,
            amplitude: LFO_AMPLITUDES[self.lfo.amplitude],
            center: model::middle_value(&points, start, end),
            phase: LFO_PHASES[self.lfo.phase],
            tension: LFO_TENSIONS[self.lfo.tension],
        };
        let filled = fill_lfo(&points, start, end, &lfo);
        self.selected = filled
            .iter()
            .enumerate()
            .filter(|(_, point)| point.time >= start && point.time <= end)
            .map(|(index, _)| index)
            .collect();
        self.commit(filled, cx);
    }
}
