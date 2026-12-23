//! Tempo editing: whole beats and thousandths in one recess, each with its
//! own drag and steps, the tap button, and preset tempos on right-click.

use std::collections::VecDeque;
use std::time::Instant;

use gpui::component::menu::{ContextMenuExt as _, PopupMenu, PopupMenuItem};
use gpui::{
    Context, DispatchPhase, Entity, InteractiveElement as _, IntoElement, MouseButton,
    MouseUpEvent, ParentElement as _, Render, Styled as _, WeakEntity, Window, canvas, div, px,
};
use studio_core::{AutomationTarget, Bpm, Edit, EngineCommand, EngineState};
use studio_state::{AppState, ChangeScope, EngineEvent, ProjectEvent, create_automation_clip};

use crate::automation_menu::{CREATE_AUTOMATION, LINK_CONTROLLER};
use studio_ui::{Lcd, LcdStyle, ToolButton, theme};

use super::config::{
    RECESS_CORNER, ROW_HEIGHT, SECONDS_PER_MINUTE_F64, TAP, TAP_HINT_PREFIX, TAP_HISTORY, TAP_ITEM,
    TAP_MIN, TAP_TIMEOUT, TEMPO_FRACTION_CHARS, TEMPO_FRACTION_LABEL, TEMPO_LABEL, TEMPO_PRECISION,
    TEMPO_PRESET_SUFFIX, TEMPO_PRESETS, TEMPO_WHOLE_CHARS, TEMPO_WIDTH,
};

pub(crate) struct TempoDisplay {
    preview: Option<Bpm>,
    /// Tempo playing now, after tempo automation. Empty while stopped.
    live: Option<Bpm>,
    taps: TapTempo,
}

/// Tap tempo: the average gap between recent taps.
#[derive(Debug, Default)]
pub(crate) struct TapTempo {
    taps: VecDeque<Instant>,
}

impl TapTempo {
    /// Records a tap at `now` and returns the tapped tempo once there are
    /// enough taps. A pause longer than [`TAP_TIMEOUT`] starts a new count.
    pub(crate) fn tap(&mut self, now: Instant) -> Option<Bpm> {
        if self
            .taps
            .back()
            .is_some_and(|last| now.saturating_duration_since(*last) > TAP_TIMEOUT)
        {
            self.taps.clear();
        }
        if self.taps.len() == TAP_HISTORY {
            self.taps.pop_front();
        }
        self.taps.push_back(now);
        let (first, last) = (self.taps.front()?, self.taps.back()?);
        if self.taps.len() < TAP_MIN {
            return None;
        }
        let gaps = (self.taps.len() - 1) as f64;
        let beat = last.saturating_duration_since(*first).as_secs_f64() / gaps;
        (beat > 0.0).then(|| Bpm(SECONDS_PER_MINUTE_F64 / beat).clamped())
    }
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
            taps: TapTempo::default(),
        }
    }

    /// Writes `tempo` to the project as one undo step.
    fn set_tempo(tempo: Bpm, cx: &mut Context<Self>) {
        let project = AppState::global(cx).project.clone();
        project.update(cx, |store, cx| {
            if store.project().tempo != tempo
                && let Err(error) = store.apply(Edit::SetTempo { tempo }, cx)
            {
                tracing::warn!(%error, "could not set tempo");
            }
        });
    }

    /// Records a tap and sets the tempo once enough taps came in.
    fn tap(&mut self, cx: &mut Context<Self>) {
        let Some(tempo) = self.taps.tap(Instant::now()) else {
            return;
        };
        let rounded = Bpm(millibpm(tempo) as f64 / TEMPO_PRECISION as f64);
        Self::set_tempo(rounded, cx);
        let workspace = AppState::global(cx).workspace.clone();
        let hint = format!("{TAP_HINT_PREFIX}{:.3}", rounded.0);
        workspace.update(cx, |state, cx| state.set_hint(hint, cx));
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
        engine.update(cx, |engine, _| {
            engine.send(EngineCommand::SetTempo(bpm));
            engine.touch_automation(AutomationTarget::Tempo, bpm.0);
        });
        cx.notify();
    }

    fn commit(&mut self, cx: &mut Context<Self>) {
        let Some(tempo) = self.preview.take() else {
            return;
        };
        Self::set_tempo(tempo, cx);
        cx.notify();
    }

    fn digit_control(
        id: &'static str,
        label: &'static str,
        text: String,
        chars: usize,
        scale: i64,
        cx: &Context<Self>,
    ) -> Lcd {
        let drag = cx.weak_entity();
        let step = drag.clone();
        Lcd::new(id, text.into())
            .label(label)
            .style(LcdStyle::Pale)
            .flush()
            .min_chars(chars)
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
        let colors = theme(cx).colors;
        let view = cx.weak_entity();
        let menu_view = view.clone();
        div()
            .debug_selector(|| "toolbar-tempo".into())
            .relative()
            .flex()
            .flex_shrink_0()
            .items_center()
            .justify_center()
            .w(px(TEMPO_WIDTH))
            .h(px(ROW_HEIGHT))
            .rounded(px(RECESS_CORNER))
            .border_1()
            .border_color(colors.border)
            .bg(colors.pale_field)
            .child(Self::digit_control(
                "tempo-whole",
                TEMPO_LABEL,
                format!("{whole}."),
                TEMPO_WHOLE_CHARS,
                TEMPO_PRECISION,
                cx,
            ))
            .child(Self::digit_control(
                "tempo-fraction",
                TEMPO_FRACTION_LABEL,
                format!("{fraction:03}"),
                TEMPO_FRACTION_CHARS,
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
            .context_menu(move |menu, _, _| tempo_menu(menu, &menu_view))
    }
}

/// Taps the tempo. It sits apart from the digits and has their menu.
pub(crate) fn tap_button(tempo: &Entity<TempoDisplay>) -> impl IntoElement + use<> {
    let (id, icon, label) = TAP;
    let view = tempo.downgrade();
    let menu_view = view.clone();
    div()
        .child(
            ToolButton::new(id, icon, false)
                .tip(label.into())
                .on_click(move |_, _, cx| {
                    let _ = view.update(cx, TempoDisplay::tap);
                }),
        )
        .context_menu(move |menu, _, _| tempo_menu(menu, &menu_view))
}

/// Automation, controller link, tap and preset tempos.
fn tempo_menu(menu: PopupMenu, view: &WeakEntity<TempoDisplay>) -> PopupMenu {
    let tap = view.clone();
    let menu = menu
        .item(PopupMenuItem::new(CREATE_AUTOMATION).on_click(|_, _, cx| {
            create_automation_clip(AutomationTarget::Tempo, cx);
        }))
        .item(
            PopupMenuItem::new(LINK_CONTROLLER).on_click(|_, window, cx| {
                crate::link_dialog::open_link(AutomationTarget::Tempo.into(), window, cx);
            }),
        )
        .item(PopupMenuItem::new(TAP_ITEM).on_click(move |_, _, cx| {
            let _ = tap.update(cx, TempoDisplay::tap);
        }))
        .separator();
    TEMPO_PRESETS.iter().fold(menu, |menu, &bpm| {
        let view = view.clone();
        menu.item(
            PopupMenuItem::new(format!("{bpm}{TEMPO_PRESET_SUFFIX}")).on_click(move |_, _, cx| {
                let _ = view.update(cx, |_, cx| {
                    TempoDisplay::set_tempo(Bpm(f64::from(bpm)).clamped(), cx);
                });
            }),
        )
    })
}

fn live_tempo(state: &EngineState) -> Option<Bpm> {
    (state.playing || state.recording.is_some()).then_some(state.tempo)
}

fn millibpm(bpm: Bpm) -> i64 {
    (bpm.clamped().0 * TEMPO_PRECISION as f64).round() as i64
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    #[test]
    fn taps_average_their_gaps() {
        let mut taps = TapTempo::default();
        let start = Instant::now();
        assert_eq!(taps.tap(start), None, "one tap has no tempo");
        let half_second = Duration::from_millis(500);
        assert_eq!(taps.tap(start + half_second), Some(Bpm(120.0)));
        assert_eq!(taps.tap(start + half_second * 2), Some(Bpm(120.0)));
    }

    #[test]
    fn a_long_pause_starts_a_new_count() {
        let mut taps = TapTempo::default();
        let start = Instant::now();
        taps.tap(start);
        taps.tap(start + Duration::from_millis(500));
        let later = start + Duration::from_millis(500) + TAP_TIMEOUT * 2;
        assert_eq!(taps.tap(later), None);
        assert_eq!(
            taps.tap(later + Duration::from_millis(250)),
            Some(Bpm(240.0))
        );
    }

    #[test]
    fn only_recent_taps_count() {
        let mut taps = TapTempo::default();
        let start = Instant::now();
        let slow = Duration::from_secs(1);
        let mut at = start;
        for _ in 0..TAP_HISTORY {
            taps.tap(at);
            at += slow;
        }
        let fast = Duration::from_millis(500);
        let mut tempo = None;
        for _ in 0..TAP_HISTORY {
            at += fast;
            tempo = taps.tap(at);
        }
        assert_eq!(tempo, Some(Bpm(120.0)));
    }
}
