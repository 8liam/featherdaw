//! Transport controls, playhead readout and CPU meter.

use gpui::component::{Sizable as _, button::Button};
use gpui::{
    App, Context, IntoElement, ParentElement as _, Render, Styled as _, Window, assets::IconName,
    div, px,
};
use studio_core::{PPQ, PlayMode, STEPS_PER_BEAT, ticks_per_bar, ticks_per_step};
use studio_state::{
    AppState, ChangeScope, EngineEvent, ProjectEvent,
    actions::{
        StopPlayback, ToggleCountIn, ToggleMetronome, TogglePlay, ToggleRecord, ToggleSongMode,
    },
};
use studio_ui::{Lcd, theme};
use studio_utils::time_format::format_bars_steps_ticks;

use super::config::{CPU_REFRESH, CPU_WIDTH, POSITION_CHARS};
use super::types::{Cpu, Position};

pub(crate) fn transport(mode: PlayMode, playing: bool, armed: bool) -> impl IntoElement {
    let (mode, song) = match mode {
        PlayMode::Pattern => ("PAT", false),
        PlayMode::Song => ("SONG", true),
    };
    let (play_icon, play_label) = if playing {
        (IconName::Pause, "Pause")
    } else {
        (IconName::Play, "Play")
    };
    div()
        .flex()
        .items_center()
        .flex_shrink_0()
        .gap_1()
        .child(
            Button::new("play-mode")
                .small()
                .label(mode)
                .tooltip("Switch pattern / song mode")
                .toggled(song)
                .on_click(|_, window, cx| window.dispatch_action(Box::new(ToggleSongMode), cx)),
        )
        .child(
            Button::new("play")
                .small()
                .icon(play_icon)
                .tooltip(play_label)
                .toggled(playing)
                .on_click(|_, window, cx| window.dispatch_action(Box::new(TogglePlay), cx)),
        )
        .child(
            Button::new("stop")
                .small()
                .icon(IconName::Square)
                .tooltip("Stop")
                .on_click(|_, window, cx| window.dispatch_action(Box::new(StopPlayback), cx)),
        )
        .child(
            Button::new("record")
                .small()
                .icon(gpui::component::IconName::Mic)
                .tooltip("Arm recording")
                .toggled(armed)
                .on_click(|_, window, cx| window.dispatch_action(Box::new(ToggleRecord), cx)),
        )
}

pub(crate) fn metronome(enabled: bool) -> impl IntoElement {
    Button::new("metronome")
        .small()
        .label("Metro")
        .toggled(enabled)
        .tooltip("Metronome")
        .on_click(|_, window, cx| window.dispatch_action(Box::new(ToggleMetronome), cx))
}

pub(crate) fn count_in(enabled: bool) -> impl IntoElement {
    Button::new("count-in")
        .small()
        .label("Count in")
        .toggled(enabled)
        .tooltip("One-bar recording count-in")
        .on_click(|_, window, cx| window.dispatch_action(Box::new(ToggleCountIn), cx))
}

impl Position {
    pub(crate) fn new(cx: &mut Context<Self>) -> Self {
        let app = AppState::global(cx);
        let engine = app.engine.clone();
        let project = app.project.clone();
        cx.subscribe(&engine, |_, _, event, cx| {
            if matches!(event, EngineEvent::PlayheadMoved) {
                cx.notify();
            }
        })
        .detach();
        cx.subscribe(&project, |_, _, event, cx| {
            if matches!(
                event,
                ProjectEvent::Loaded | ProjectEvent::Changed(ChangeScope::Tempo | ChangeScope::All)
            ) {
                cx.notify();
            }
        })
        .detach();
        Self
    }
}

impl Render for Position {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let app = AppState::global(cx);
        let tick = app.engine.read(cx).state().playhead.0;
        let signature = app.project.read(cx).project().time_signature;
        let text = if signature.denominator == 4 {
            format_bars_steps_ticks(tick, PPQ, STEPS_PER_BEAT, u32::from(signature.numerator))
        } else {
            let bar = ticks_per_bar(signature).0;
            let step = ticks_per_step().0;
            let within_bar = tick % bar;
            format!(
                "{:03}:{:02}:{:02}",
                tick / bar + 1,
                within_bar / step + 1,
                within_bar % step
            )
        };
        Lcd::new("position", text.into()).min_chars(POSITION_CHARS)
    }
}

impl Cpu {
    pub(crate) fn new(cx: &mut Context<Self>) -> Self {
        let engine = AppState::global(cx).engine.clone();
        cx.subscribe(&engine, |this, _, event, cx| {
            if matches!(
                event,
                EngineEvent::MetersUpdated
                    | EngineEvent::PlayheadMoved
                    | EngineEvent::TransportChanged
            ) && this.refresh.is_none()
            {
                this.refresh = Some(cx.spawn(async |this, cx| {
                    cx.background_executor().timer(CPU_REFRESH).await;
                    let _ = this.update(cx, |this, cx| {
                        this.refresh = None;
                        let percent = cpu_percent(cx);
                        if this.percent != percent {
                            this.percent = percent;
                            cx.notify();
                        }
                    });
                }));
            }
        })
        .detach();
        Self {
            percent: cpu_percent(cx),
            refresh: None,
        }
    }
}

fn cpu_percent(cx: &App) -> u32 {
    let cpu = AppState::global(cx).engine.read(cx).state().cpu_load;
    (cpu * 100.0).round() as u32
}

impl Render for Cpu {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = theme(cx).colors;
        let width = CPU_WIDTH * self.percent.min(100) as f32 / 100.0;
        div()
            .w(px(CPU_WIDTH))
            .flex()
            .flex_col()
            .gap_1()
            .text_xs()
            .text_color(colors.text_muted)
            .child(format!("CPU {}%", self.percent))
            .child(
                div().w_full().h_1().bg(colors.panel).rounded_full().child(
                    div()
                        .w(px(width))
                        .h_full()
                        .rounded_full()
                        .bg(if self.percent > 100 {
                            colors.meter_high
                        } else {
                            colors.accent
                        }),
                ),
            )
    }
}
