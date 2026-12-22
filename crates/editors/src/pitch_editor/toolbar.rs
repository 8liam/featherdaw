//! Buttons, the scale menu and the knobs.

use std::rc::Rc;

use gpui::component::button::Button;
use gpui::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui::component::{Disableable as _, Sizable as _};
use gpui::{
    AnyElement, Context, IntoElement, ParentElement as _, Styled as _, div, prelude::*, px,
};
use studio_core::Scale;
use studio_media::pitch::{AMOUNT_MAX, FORMANT_MAX, NoteChange, PitchNote, TRANSITION_MS_MAX};
use studio_ui::{Knob, KnobSize, TooltipExt as _};

use super::actions::{Redo, Undo};
use super::config::*;
use super::types::PitchEditor;
use crate::piano_roll::config::{KEYS_PER_OCTAVE, NOTE_NAMES};
use crate::piano_roll::scale::{ScaleKind, kind_label, label};

/// How a knob's 0 to 1 maps to its value.
#[derive(Debug, Clone, Copy)]
struct Range {
    min: f32,
    max: f32,
    /// Value a reset gives.
    rest: f32,
}

const SHARE: Range = Range {
    min: 0.0,
    max: 1.0,
    rest: 0.0,
};
const AMOUNT: Range = Range {
    min: 0.0,
    max: AMOUNT_MAX,
    rest: 1.0,
};
const SEMITONES: Range = Range {
    min: -FORMANT_MAX,
    max: FORMANT_MAX,
    rest: 0.0,
};
const DECIBELS: Range = Range {
    min: -GAIN_KNOB_DB,
    max: GAIN_KNOB_DB,
    rest: 0.0,
};
const MILLISECONDS: Range = Range {
    min: 0.0,
    max: TRANSITION_MS_MAX,
    rest: studio_media::pitch::TRANSITION_MS_DEFAULT,
};

impl Range {
    fn position(self, value: f32) -> f32 {
        ((value - self.min) / (self.max - self.min)).clamp(0.0, 1.0)
    }

    fn value(self, position: f32) -> f32 {
        self.min + position.clamp(0.0, 1.0) * (self.max - self.min)
    }
}

fn percent(value: f32) -> String {
    format!("{:.0}%", value * PERCENT)
}

fn semitones(value: f32) -> String {
    format!("{value:+.1} st")
}

fn decibels(value: f32) -> String {
    format!("{value:+.1} dB")
}

fn milliseconds(value: f32) -> String {
    format!("{value:.0} ms")
}

type Turn = fn(&mut PitchEditor, f32, bool, &mut Context<PitchEditor>);

/// A knob that turns notes as it moves: `turn` gets the value and whether
/// the knob was let go.
fn knob(
    spec: ToolSpec,
    range: Range,
    value: f32,
    text: fn(f32) -> String,
    turn: Turn,
    cx: &mut Context<PitchEditor>,
) -> AnyElement {
    let colors = studio_ui::theme(cx).colors;
    let (id, name, tip) = spec;
    let handler = |commit: bool, cx: &mut Context<PitchEditor>| {
        let editor = cx.weak_entity();
        move |position: f32, _: &mut gpui::Window, cx: &mut gpui::App| {
            let value = range.value(position);
            let _ = editor.update(cx, |this, cx| turn(this, value, commit, cx));
        }
    };
    div()
        .flex()
        .items_center()
        .gap(px(GAP))
        .text_xs()
        .text_color(colors.text_muted)
        .child(name)
        .child(
            Knob::new(id, range.position(value))
                .size(KnobSize::Compact)
                .label(tip.into())
                .default_value(range.position(range.rest))
                .bipolar(range.min < 0.0)
                .value_text(move |position| text(range.value(position)).into())
                .on_change(handler(false, cx))
                .on_commit(handler(true, cx)),
        )
        .into_any_element()
}

impl PitchEditor {
    fn tool(
        &self,
        spec: ToolSpec,
        enabled: bool,
        run: impl Fn(&mut Self, &mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) -> Button {
        let (id, label, tooltip) = spec;
        let action: Option<Rc<dyn gpui::Action>> = match spec {
            UNDO => Some(Rc::new(Undo)),
            REDO => Some(Rc::new(Redo)),
            _ => None,
        };
        studio_ui::button(id)
            .xsmall()
            .label(label)
            .action_tip(tooltip, action)
            .disabled(!enabled)
            .on_click(cx.listener(move |this, _, _, cx| run(this, cx)))
    }

    /// The scale notes snap and correct to.
    fn scale_menu(&self, scale: Scale, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let editor = cx.weak_entity();
        studio_ui::button(SCALE_ID)
            .xsmall()
            .label(label(scale))
            .tip(SCALE_TIP)
            .dropdown_caret(true)
            .dropdown_menu(move |menu, window, cx| {
                let item = |name: &'static str, choice: Scale| {
                    let editor = editor.clone();
                    PopupMenuItem::new(name)
                        .checked(choice == scale)
                        .on_click(move |_, _, cx| {
                            let _ = editor.update(cx, |this, cx| this.set_scale(choice, cx));
                        })
                };
                let menu = ScaleKind::ALL.into_iter().fold(menu, |menu, kind| {
                    menu.item(item(kind_label(kind), Scale { kind, ..scale }))
                });
                let roots: Vec<PopupMenuItem> = (0..KEYS_PER_OCTAVE)
                    .map(|root| item(NOTE_NAMES[usize::from(root)], Scale { root, ..scale }))
                    .collect();
                let roots = std::cell::RefCell::new(roots);
                menu.submenu(ROOT_MENU, window, cx, move |menu, _, _| {
                    roots
                        .take()
                        .into_iter()
                        .fold(menu, |menu, root| menu.item(root))
                })
            })
    }

    pub(super) fn set_scale(&mut self, scale: Scale, cx: &mut Context<Self>) {
        self.turn_settings(true, cx, |settings| settings.scale = scale);
    }

    /// The knobs of the selected notes, showing the first one's values.
    fn note_knobs(&self, note: &PitchNote, all: f32, cx: &mut Context<Self>) -> [AnyElement; 5] {
        [
            knob(
                CORRECTION,
                SHARE,
                note.correction.unwrap_or(all),
                percent,
                |this, value, commit, cx| {
                    let correction = Some(value);
                    this.turn_notes(
                        NoteChange {
                            correction,
                            ..NoteChange::default()
                        },
                        commit,
                        cx,
                    );
                },
                cx,
            ),
            knob(
                DRIFT,
                AMOUNT,
                note.drift,
                percent,
                |this, value, commit, cx| {
                    let drift = Some(value);
                    this.turn_notes(
                        NoteChange {
                            drift,
                            ..NoteChange::default()
                        },
                        commit,
                        cx,
                    );
                },
                cx,
            ),
            knob(
                VIBRATO,
                AMOUNT,
                note.vibrato,
                percent,
                |this, value, commit, cx| {
                    let vibrato = Some(value);
                    this.turn_notes(
                        NoteChange {
                            vibrato,
                            ..NoteChange::default()
                        },
                        commit,
                        cx,
                    );
                },
                cx,
            ),
            knob(
                FORMANT,
                SEMITONES,
                note.formant,
                semitones,
                |this, value, commit, cx| {
                    let formant = Some(value);
                    this.turn_notes(
                        NoteChange {
                            formant,
                            ..NoteChange::default()
                        },
                        commit,
                        cx,
                    );
                },
                cx,
            ),
            knob(
                GAIN,
                DECIBELS,
                note.gain_db,
                decibels,
                |this, value, commit, cx| {
                    let gain_db = Some(value);
                    this.turn_notes(
                        NoteChange {
                            gain_db,
                            ..NoteChange::default()
                        },
                        commit,
                        cx,
                    );
                },
                cx,
            ),
        ]
    }

    pub(super) fn toolbar(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(voice) = self.voice.as_ref() else {
            return div().into_any_element();
        };
        let doc = &voice.doc;
        let settings = doc.settings;
        let first = self.selection.first().copied();
        let single = first.filter(|_| self.selection.len() == 1);
        let note = first.and_then(|index| doc.notes.get(index));
        let joins = self.selection.len() > 1 || single.is_some_and(|at| at + 1 < doc.notes.len());
        let gap = || div().w(px(GROUP_GAP)).flex_shrink_0();
        let (undo, redo) = (!voice.undo.is_empty(), !voice.redo.is_empty());
        let (sung, edited) = (!doc.notes.is_empty(), doc.is_edited());
        div()
            .id(TOOLBAR_ID)
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(GAP))
            .child(self.tool(UNDO, undo, |this, cx| this.undo(cx), cx))
            .child(self.tool(REDO, redo, |this, cx| this.redo(cx), cx))
            .child(gap())
            .child(self.scale_menu(settings.scale, cx))
            .child(knob(
                ALL_CORRECTION,
                SHARE,
                settings.correction,
                percent,
                |this, value, commit, cx| {
                    this.turn_settings(commit, cx, |settings| settings.correction = value);
                },
                cx,
            ))
            .child(knob(
                TRANSITION,
                MILLISECONDS,
                settings.transition_ms,
                milliseconds,
                |this, value, commit, cx| {
                    this.turn_settings(commit, cx, |settings| settings.transition_ms = value);
                },
                cx,
            ))
            .child(gap())
            // Before the knobs of the selected notes, which come and go, so a
            // selection moves none of these.
            .child(self.tool(LISTEN, !self.busy, |this, cx| this.listen(cx), cx))
            .child(self.tool(TO_NOTES, sung, |this, cx| this.export_pattern(cx), cx))
            .child(
                self.tool(
                    RENDER,
                    edited && !self.busy,
                    |this, cx| this.render_to_project(cx),
                    cx,
                )
                .debug_selector(|| RENDER.0.into()),
            )
            .child(gap())
            .child(self.tool(
                SPLIT,
                single.is_some(),
                |this, cx| {
                    if let Some(&index) = this.selection.first() {
                        this.split(index, None, cx);
                    }
                },
                cx,
            ))
            .child(self.tool(JOIN, joins, |this, cx| this.join(cx), cx))
            .child(self.tool(RESET, note.is_some(), |this, cx| this.reset(cx), cx))
            .children(
                note.map(|note| self.note_knobs(note, settings.correction, cx))
                    .into_iter()
                    .flatten(),
            )
            .into_any_element()
    }
}
