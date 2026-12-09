//! Tempo editing, with separate whole and fractional controls.

use gpui::component::menu::{ContextMenuExt as _, PopupMenuItem};
use gpui::{
    Context, DispatchPhase, IntoElement, MouseButton, MouseUpEvent, ParentElement as _, Render,
    Styled as _, Window, canvas, div,
};
use studio_core::{AutomationTarget, Bpm, Edit, EngineCommand};
use studio_state::{AppState, ChangeScope, ProjectEvent, create_automation_clip};

use crate::automation_menu::CREATE_AUTOMATION;
use studio_ui::Lcd;

use super::config::TEMPO_PRECISION;

pub(crate) struct TempoDisplay {
    preview: Option<Bpm>,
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
        Self { preview: None }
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

fn millibpm(bpm: Bpm) -> i64 {
    (bpm.clamped().0 * TEMPO_PRECISION as f64).round() as i64
}
