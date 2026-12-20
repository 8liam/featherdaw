//! Opens the Browser on its own with demo state.

use gpui::{
    AppContext as _, Context, Entity, Focusable as _, IntoElement, ParentElement as _, Render,
    Styled as _, TaskExt as _, Window, div,
};
use studio_panels::{Browser, browser};
use studio_state::AppState;

struct Demo {
    browser: Entity<Browser>,
}

impl Demo {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let browser = cx.new(|cx| Browser::new(window, cx));
        window.focus(&browser.focus_handle(cx), cx);
        let workspace = AppState::global(cx).workspace.clone();
        cx.observe(&workspace, |_, _, cx| cx.notify()).detach();
        Self { browser }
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
            .child(div().flex_1().min_h_0().child(self.browser.clone()))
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
            cx.bind_keys(browser::key_bindings());
            gpui::open_window(gpui::WindowOptions::default(), cx, |window, cx| {
                window.set_window_title("openstudio Browser");
                let demo = cx.new(|cx| Demo::new(window, cx));
                let demo = studio_ui::TooltipHost::mount(demo, window, cx);
                cx.new(|cx| gpui::component::Root::new(demo, window, cx))
            })
            .detach_and_log_err(cx);
            cx.activate(true);
        });
}
