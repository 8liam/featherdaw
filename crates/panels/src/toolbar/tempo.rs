//! Tempo editing, with separate whole and fractional controls.

use gpui::component::menu::{ContextMenuExt as _, PopupMenuItem};
use gpui::{
    Context, DispatchPhase, IntoElement, MouseButton, MouseUpEvent, ParentElement as _, Render,
    Styled as _, Window, canvas, div,
};
use studio_core::{AutomationTarget, Bpm, Edit, EngineCommand, EngineState};
use studio_state::{AppState, ChangeScope, EngineEvent, ProjectEvent, create_automation_clip};

use crate::automation_menu::CREATE_AUTOMATION;
use studio_ui::{Lcd, LcdStyle};

use super::config::TEMPO_PRECISION;

pub(crate) struct TempoDisplay {
    preview: Option<Bpm>,
    /// Tempo playing now, after tempo automation. Empty while stopped.
    live: Option<Bpm>,
}

impl TempoDisplay {
    pub(crate) fn new(cx: &mut Context<Self>) -> Self {
        let project = AppState::global(cx).project.clone();
        cx.subscribe(&project, |this, _, event, cx| {
            if matches!(
                event,
                ProjectEvent::Loaded | ProjectEvent::Changed(ChangeScope::Tempo | ChangeScope::All)
            ) {
                this.preview = None;
                cx.notify();
            }
        })
        .detach();
        let engine = AppState::global(cx).engine.clone();
        cx.subscribe(&engine, |this, engine, event, cx| {
            if matches!(
                event,
                EngineEvent::PlayheadMoved | EngineEvent::TransportChanged
            ) {
                let live = live_tempo(engine.read(cx).state());
                if live.map(millibpm) != this.live.map(millibpm) {
                    this.live = live;
                    cx.notify();
                }
            }
        })
        .detach();
        let live = live_tempo(engine.read(cx).state());
        Self {
            preview: None,
            live,
        }
    }

    fn adjust(&mut self, ticks: i64, cx: &mut Context<Self>) {
        let app = AppState::global(cx);
        let tempo = self
            .preview
            .unwrap_or_else(|| app.project.read(cx).project().tempo);
        let bpm = Bpm((millibpm(tempo) + ticks) as f64 / TEMPO_PRECISION as f64).clamped();
        if bpm == tempo {
            return;
        }
        self.preview = Some(bpm);
        let engine = app.engine.clone();
        engine.update(cx, |engine, _| engine.send(EngineCommand::SetTempo(bpm)));
        cx.notify();
    }

    fn commit(&mut self, cx: &mut Context<Self>) {
        let Some(tempo) = self.preview.take() else {
            return;
        };
        let project = AppState::global(cx).project.clone();
        project.update(cx, |store, cx| {
            if store.project().tempo != tempo
                && let Err(error) = store.apply(Edit::SetTempo { tempo }, cx)
            {
                tracing::warn!(%error, "could not set tempo");
            }
        });
        cx.notify();
    }

    fn digit_control(id: &'static str, text: String, scale: i64, cx: &Context<Self>) -> Lcd {
        let drag = cx.weak_entity();
        let step = drag.clone();
        Lcd::new(id, text.into())
            .style(LcdStyle::Pale)
            .min_chars(3)
            .on_drag(move |delta, _, cx| {
                let _ = drag.update(cx, |this, cx| this.adjust(i64::from(delta) * scale, cx));
            })
            .on_step(move |delta, _, cx| {
                let _ = step.update(cx, |this, cx| {
                    this.adjust(i64::from(delta) * scale, cx);
                    this.commit(cx);
                });
            })
    }
}

impl Render for TempoDisplay {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tempo = self
            .preview
            .or(self.live)
            .unwrap_or_else(|| AppState::global(cx).project.read(cx).project().tempo);
        let tempo = millibpm(tempo);
        let whole = tempo / TEMPO_PRECISION;
        let fraction = tempo % TEMPO_PRECISION;
        let view = cx.weak_entity();
        div()
            .relative()
            .flex()
            .flex_shrink_0()
            .items_center()
            .child(Self::digit_control(
                "tempo-whole",
                format!("{whole}."),
                TEMPO_PRECISION,
                cx,
            ))
            .child(Self::digit_control(
                "tempo-fraction",
                format!("{fraction:03}"),
                1,
                cx,
            ))
            .child(
                canvas(
                    |_, _, _| (),
                    move |_, (), window, _| {
                        // The LCD emits drag deltas and edge clicks. Capture release anywhere.
                        window.on_mouse_event(move |event: &MouseUpEvent, phase, _, cx| {
                            if phase == DispatchPhase::Capture && event.button == MouseButton::Left
                            {
                                let _ = view.update(cx, Self::commit);
                            }
                        });
                    },
                )
                .absolute()
                .size_full(),
            )
            .context_menu(|menu, _, _| {
                menu.item(PopupMenuItem::new(CREATE_AUTOMATION).on_click(|_, _, cx| {
                    create_automation_clip(AutomationTarget::Tempo, cx);
                }))
            })
    }
}

fn live_tempo(state: &EngineState) -> Option<Bpm> {
    (state.playing || state.recording.is_some()).then_some(state.tempo)
}

fn millibpm(bpm: Bpm) -> i64 {
    (bpm.clamped().0 * TEMPO_PRECISION as f64).round() as i64
}
