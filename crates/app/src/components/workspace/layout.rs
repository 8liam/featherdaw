//! Browser split, playlist background and floating panels.

use gpui::component::resizable::{h_resizable, resizable_panel};
use gpui::{
    AnyElement, Context, InteractiveElement as _, IntoElement, ParentElement as _, Styled as _,
    div, px,
};
use studio_core::PanelKind;
use studio_state::{AppState, PanelVisibility};

use super::config::{BROWSER_MAX_WIDTH, BROWSER_MIN_WIDTH, SPLIT_ID};
use super::types::Workspace;

impl Workspace {
    pub(super) fn main_area(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let panels = AppState::global(cx).workspace.read(cx).panels;
        let desk = self.desk(panels);
        let area = div().flex_1().min_h_0().w_full();
        if !panels.browser {
            return area.child(desk);
        }
        let workspace = cx.weak_entity();
        area.child(
            h_resizable(SPLIT_ID)
                .with_state(&self.split)
                .on_resize(move |state, _, cx| {
                    let width = state.read(cx).sizes().first().copied();
                    if let Some(width) = width {
                        let _ = workspace.update(cx, |this, _| {
                            this.browser_width = f32::from(width);
                        });
                    }
                })
                .child(
                    resizable_panel()
                        .size(px(self.browser_width))
                        .size_range(px(BROWSER_MIN_WIDTH)..px(BROWSER_MAX_WIDTH))
                        .fixed()
                        .child(self.browser.clone()),
                )
                .child(resizable_panel().child(desk)),
        )
    }

    /// The playlist with the floating panels over it.
    fn desk(&self, panels: PanelVisibility) -> AnyElement {
        let floating = self.stack.iter().filter_map(|kind| {
            panels
                .is_visible(*kind)
                .then(|| self.floating(*kind))
                .flatten()
                .map(|floating| floating.frame.clone())
        });
        div()
            .id("desk")
            .debug_selector(|| "desk".into())
            .relative()
            .size_full()
            .overflow_hidden()
            .children(
                panels
                    .is_visible(PanelKind::Playlist)
                    .then(|| div().size_full().child(self.playlist.clone())),
            )
            .children(floating)
            .into_any_element()
    }
}
