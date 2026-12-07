//! Browser and playlist split.

use gpui::component::resizable::{h_resizable, resizable_panel};
use gpui::{IntoElement, ParentElement as _, Styled as _, div, px};
use studio_core::DEFAULT_BROWSER_WIDTH;

use super::config::SPLIT_ID;
use super::types::Workspace;

impl Workspace {
    pub(crate) fn main_area(&self) -> impl IntoElement {
        div().flex_1().min_h_0().child(
            h_resizable(SPLIT_ID)
                .child(
                    resizable_panel()
                        .size(px(DEFAULT_BROWSER_WIDTH))
                        .fixed()
                        .child(self.browser.clone()),
                )
                .child(resizable_panel().child(self.playlist.clone())),
        )
    }
}
