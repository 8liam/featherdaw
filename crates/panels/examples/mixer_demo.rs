//! Opens the mixer on a default project with optional simulated playback.

use std::cell::Cell;
use std::rc::Rc;
use std::time::Instant;

use gpui::component::{Sizable as _, checkbox::Checkbox};
use gpui::{
    AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, Styled as _,
    TaskExt as _, TitlebarOptions, Window, div,
};
use studio_core::{
    DEFAULT_MIXER_VOLUME, EngineCommand, EngineControl, EngineSendError, EngineState,
    MAX_MIXER_TRACKS, MixerParam, StereoPeak,
};
use studio_panels::{HintBar, Mixer};
use studio_state::{AppState, ProjectEvent};
use studio_ui::theme;

struct Demo {
    mixer: Entity<Mixer>,
    hint: Entity<HintBar>,
    simulate: Rc<Cell<bool>>,
}

impl Demo {
    fn new(simulate: Rc<Cell<bool>>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let project = AppState::global(cx).project.clone();
        cx.subscribe(&project, |_, project, event, cx| {
            if let ProjectEvent::Changed(scope) = event {
                tracing::info!(
                    ?scope,
                    history_len = project.read(cx).history_len(),
                    "project changed"
                );
            }
        })
        .detach();
        Self {
            mixer: cx.new(|cx| Mixer::new(window, cx)),
            hint: cx.new(|cx| HintBar::new(window, cx)),
            simulate,
        }
    }
}

impl Render for Demo {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = theme(cx).colors;
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(colors.background)
            .text_color(colors.text)
            .child(
                div().p_2().bg(colors.panel_header).child(
                    Checkbox::new("simulate-playback")
                        .small()
                        .label("Simulate playback")
                        .checked(self.simulate.get())
                        .on_click(cx.listener(|this, checked, _, cx| {
                            this.simulate.set(*checked);
                            tracing::info!(playing = checked, "simulate playback");
                            cx.notify();
                        })),
                ),
            )
            .child(div().flex_1().min_h_0().child(self.mixer.clone()))
            .child(self.hint.clone())
    }
}

struct MeterEngine {
    state: EngineState,
    simulate: Rc<Cell<bool>>,
    start: Instant,
    gains: [f32; MAX_MIXER_TRACKS],
    pans: [f32; MAX_MIXER_TRACKS],
    muted: [bool; MAX_MIXER_TRACKS],
    solo: [bool; MAX_MIXER_TRACKS],
}

impl EngineControl for MeterEngine {
    fn send(&mut self, command: EngineCommand) -> Result<(), EngineSendError> {
        match command {
            EngineCommand::SwapSong(song) => {
                for (index, track) in song.mixer.iter().take(MAX_MIXER_TRACKS).enumerate() {
                    self.gains[index] = track.volume;
                    self.pans[index] = track.pan;
                    self.muted[index] = track.muted;
                    self.solo[index] = track.solo;
                }
            }
            EngineCommand::SetMixerParam {
                track,
                param,
                value,
            } if usize::from(track) < MAX_MIXER_TRACKS => {
                let track = usize::from(track);
                match param {
                    MixerParam::Volume => self.gains[track] = value,
                    MixerParam::Pan => self.pans[track] = value,
                    MixerParam::Mute => self.muted[track] = value > 0.5,
                    MixerParam::Solo => self.solo[track] = value > 0.5,
                }
            }
            _ => {}
        }
        Ok(())
    }

    fn latest_state(&mut self) -> &EngineState {
        self.state.playing = self.simulate.get();
        let time = self.start.elapsed().as_secs_f32();
        let soloed = self.solo.iter().any(|&solo| solo);
        for (index, peak) in self.state.meters.iter_mut().enumerate() {
            let audible = self.state.playing
                && !self.muted[index]
                && (index == 0 || !soloed || self.solo[index]);
            *peak = if audible {
                let wave = (time * 5.0 + index as f32 * 1.4).sin();
                let gain = self.gains[index] * (0.53 + 0.42 * wave);
                let (left, right) = studio_utils::gain::pan_law(self.pans[index]);
                StereoPeak {
                    left: gain * left,
                    right: gain * right,
                }
            } else {
                StereoPeak::default()
            };
        }
        &self.state
    }

    fn collect_garbage(&mut self) -> usize {
        0
    }
}

fn main() {
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::INFO)
        .init();
    gpui::application()
        .with_assets(gpui::assets::Assets)
        .run(|cx| {
            gpui::init(cx);
            studio_ui::init(cx);
            let simulate = Rc::new(Cell::new(false));
            AppState::init(
                cx,
                Some(Box::new(MeterEngine {
                    state: EngineState::default(),
                    simulate: simulate.clone(),
                    start: Instant::now(),
                    gains: [DEFAULT_MIXER_VOLUME; MAX_MIXER_TRACKS],
                    pans: [0.0; MAX_MIXER_TRACKS],
                    muted: [false; MAX_MIXER_TRACKS],
                    solo: [false; MAX_MIXER_TRACKS],
                })),
            );
            cx.bind_keys(studio_panels::mixer::key_bindings());
            let options = gpui::WindowOptions {
                titlebar: Some(TitlebarOptions {
                    title: Some("Mixer demo".into()),
                    ..Default::default()
                }),
                ..Default::default()
            };
            gpui::open_window(options, cx, |window, cx| {
                cx.new(|cx| Demo::new(simulate, window, cx))
            })
            .detach_and_log_err(cx);
            cx.activate(true);
        });
}
