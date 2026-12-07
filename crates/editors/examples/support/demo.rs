//! Shared demo shell and edit counter.

use gpui::component::input::{Input, InputState};
use gpui::{
    AnyView, App, AppContext as _, Bounds, Context, Entity, IntoElement, ParentElement as _,
    Render, Styled as _, Subscription, TaskExt as _, Window, WindowBounds, WindowOptions, canvas,
    div, px, size,
};
use studio_editors::{PianoRoll, Playlist};
use studio_state::{AppState, ProjectEvent};

#[path = "fixtures.rs"]
mod fixtures;

const WINDOW_WIDTH: f32 = 1280.0;
const WINDOW_HEIGHT: f32 = 840.0;
const INPUT_WIDTH: f32 = 252.0;
const INPUT_HINT: &str = "Type here to test editor shortcuts";
const STRESS_FLAG: &str = "--stress";

#[allow(dead_code, reason = "each example uses one variant")]
#[derive(Clone, Copy)]
pub enum Demo {
    Playlist,
    PianoRoll,
}

struct DemoView {
    editor: AnyView,
    input: Entity<InputState>,
    _counter: Subscription,
}

impl DemoView {
    fn new(demo: Demo, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let editor = match demo {
            Demo::Playlist => {
                let view = cx.new(|cx| Playlist::new(window, cx));
                let (id, peaks) = fixtures::waveform(cx);
                view.update(cx, |playlist, cx| {
                    playlist.set_waveform_peaks(id, peaks, cx)
                });
                view.into()
            }
            Demo::PianoRoll => cx.new(|cx| PianoRoll::new(window, cx)).into(),
        };
        let input = cx.new(|cx| InputState::new(window, cx).placeholder(INPUT_HINT));
        let project = AppState::global(cx).project.clone();
        let mut count = 0;
        let counter = cx.subscribe(&project, move |_, _, event, _| {
            if let ProjectEvent::Changed(scope) = event {
                count += 1;
                tracing::debug!(edit_count = count, ?scope, "demo project edit");
            }
        });
        Self {
            editor,
            input,
            _counter: counter,
        }
    }
}

impl Render for DemoView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = studio_ui::theme(cx).colors;
        div()
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .bg(colors.background)
            .text_color(colors.text)
            .child(
                div()
                    .w(px(INPUT_WIDTH))
                    .p_2()
                    .child(Input::new(&self.input)),
            )
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .overflow_hidden()
                    .child(self.editor.clone()),
            )
            .children(tracing::enabled!(tracing::Level::TRACE).then(|| {
                canvas(|_, _, _| (), |_, (), _, _| tracing::trace!("demo frame"))
                    .absolute()
                    .size_full()
            }))
    }
}

pub fn run(demo: Demo) {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| {
                tracing_subscriber::EnvFilter::new(
                    "studio_editors=debug,playlist_demo=debug,piano_roll_demo=debug,warn",
                )
            }),
        )
        .init();
    let stress = std::env::args().any(|arg| arg == STRESS_FLAG);
    gpui::application()
        .with_assets(gpui::assets::Assets)
        .run(move |cx| start(demo, stress, cx));
}

fn start(demo: Demo, stress: bool, cx: &mut App) {
    gpui::init(cx);
    studio_ui::init(cx);
    AppState::init_demo(cx);
    fixtures::seed(demo, stress, cx);
    let bounds = Bounds::centered(None, size(px(WINDOW_WIDTH), px(WINDOW_HEIGHT)), cx);
    gpui::open_window(
        WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            ..Default::default()
        },
        cx,
        move |window, cx| cx.new(|cx| DemoView::new(demo, window, cx)),
    )
    .detach_and_log_err(cx);
    cx.activate(true);
}
