//! Opens the ChannelRack on its own with demo state.

use gpui::{
    AppContext as _, Context, Entity, Focusable as _, IntoElement, ParentElement as _, Render,
    Styled as _, TaskExt as _, Window, div,
};
use studio_panels::{ChannelRack, channel_rack};
use studio_state::{AppState, ProjectEvent};

struct Demo {
    rack: Entity<ChannelRack>,
}

impl Demo {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let rack = cx.new(|cx| ChannelRack::new(window, cx));
        window.focus(&rack.focus_handle(cx), cx);
        let state = AppState::global(cx);
        let project = state.project.clone();
        let workspace = state.workspace.clone();
        cx.subscribe(&project, |_, _, event, _| {
            if let ProjectEvent::Changed(scope) = event {
                tracing::info!(?scope, "project edit");
            }
        })
        .detach();
        cx.observe(&workspace, |_, _, cx| cx.notify()).detach();
        Self { rack }
    }
}

impl Render for Demo {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = studio_ui::theme(cx);
        let hint = AppState::global(cx).workspace.read(cx).hint.clone();
        div()
            .size_full()
            .flex()
            .flex_col()
            .child(div().flex_1().min_h_0().child(self.rack.clone()))
            .child(
                div()
                    .h(palette.sizes.hint_bar_height)
                    .bg(palette.colors.panel_header)
                    .text_color(palette.colors.text_muted)
                    .text_xs()
                    .child(hint),
            )
    }
}

fn main() {
    tracing_subscriber::fmt::init();
    gpui::application()
        .with_assets(gpui::assets::Assets)
        .run(|cx| {
            gpui::init(cx);
            studio_ui::init(cx);
            studio_state::AppState::init_demo(cx);
            cx.bind_keys(channel_rack::key_bindings());
            gpui::open_window(gpui::WindowOptions::default(), cx, |window, cx| {
                window.set_window_title("FeatherDAW Channel rack");
                let demo = cx.new(|cx| Demo::new(window, cx));
                let demo = studio_ui::TooltipHost::mount(demo, window, cx);
                cx.new(|cx| gpui::component::Root::new(demo, window, cx))
            })
            .detach_and_log_err(cx);
            cx.activate(true);
        });
}
