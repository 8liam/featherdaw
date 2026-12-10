//! Transport controls, playhead readout and CPU meter.

use gpui::component::{Sizable as _, button::Button};
use gpui::{
    App, Context, IntoElement, ParentElement as _, Render, Styled as _, Window, assets::IconName,
    div, px,
};
use studio_core::{PlayMode, Tick, TimeSignature, tick_to_bar_beat};
use studio_state::{
    AppState, ChangeScope, EngineEvent, ProjectEvent,
    actions::{
        StopPlayback, ToggleCountIn, ToggleMetronome, TogglePlay, ToggleRecord, ToggleSongMode,
    },
};
use studio_ui::{Lcd, theme};

use super::config::{
    CPU_REFRESH, CPU_WIDTH, POSITION_CHARS, POSITION_HINT, SECONDS_PER_MINUTE, TIME_CHARS,
    TIME_HINT, TIME_PRECISION,
};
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
        let state = app.engine.read(cx).state();
        let signature = app.project.read(cx).project().time_signature;
        div()
            .flex()
            .gap_1()
            .child(
                Lcd::new(
                    "position",
                    format_bar_beat_tick(state.playhead, signature).into(),
                )
                .min_chars(POSITION_CHARS)
                .tooltip(POSITION_HINT),
            )
            .child(
                Lcd::new("song-time", format_song_time(state.position_seconds).into())
                    .min_chars(TIME_CHARS)
                    .tooltip(TIME_HINT),
            )
    }
}

/// Formats `tick` as `bar:beat:tick` in the signature's beats, for example
/// `001:01:000`. Bars and beats count from one, ticks from zero.
pub(crate) fn format_bar_beat_tick(tick: Tick, signature: TimeSignature) -> String {
    let position = tick_to_bar_beat(tick, signature);
    format!(
        "{:03}:{:02}:{:03}",
        position.bar + 1,
        position.beat + 1,
        position.tick
    )
}

/// Formats song seconds as `minutes:seconds.hundredths`, for example
/// `1:05.25`. Negative or invalid values show as zero.
pub(crate) fn format_song_time(seconds: f64) -> String {
    let hundredths = if seconds.is_finite() && seconds > 0.0 {
        (seconds * TIME_PRECISION as f64).floor() as u64
    } else {
        0
    };
    let whole = hundredths / TIME_PRECISION;
    format!(
        "{}:{:02}.{:02}",
        whole / SECONDS_PER_MINUTE,
        whole % SECONDS_PER_MINUTE,
        hundredths % TIME_PRECISION
    )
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

#[cfg(test)]
mod tests {
    use super::*;

    fn signature(numerator: u8, denominator: u8) -> TimeSignature {
        TimeSignature {
            numerator,
            denominator,
        }
    }

    #[test]
    fn bar_beat_tick_follows_the_signature() {
        let common = signature(4, 4);
        assert_eq!(format_bar_beat_tick(Tick(0), common), "001:01:000");
        assert_eq!(format_bar_beat_tick(Tick(95), common), "001:01:095");
        assert_eq!(format_bar_beat_tick(Tick(96), common), "001:02:000");
        assert_eq!(format_bar_beat_tick(Tick(384), common), "002:01:000");
        // An eighth-note beat is 48 ticks and a 6/8 bar is 288.
        let compound = signature(6, 8);
        assert_eq!(format_bar_beat_tick(Tick(48), compound), "001:02:000");
        assert_eq!(format_bar_beat_tick(Tick(288), compound), "002:01:000");
        assert_eq!(
            format_bar_beat_tick(Tick(383), signature(1, 1)),
            "001:01:383"
        );
    }

    #[test]
    fn song_time_shows_minutes_seconds_and_hundredths() {
        assert_eq!(format_song_time(0.0), "0:00.00");
        assert_eq!(format_song_time(65.257), "1:05.25");
        assert_eq!(format_song_time(3600.0), "60:00.00");
        assert_eq!(format_song_time(-1.0), "0:00.00");
        assert_eq!(format_song_time(f64::NAN), "0:00.00");
    }
}
