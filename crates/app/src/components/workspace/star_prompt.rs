//! The one-time request for a GitHub star.

use std::sync::Arc;

use gpui::component::button::{Button, ButtonVariants as _};
use gpui::component::notification::Notification;
use gpui::component::{Icon, IconName, Sizable as _, StyledExt as _, WindowExt as _};
use gpui::{
    Anchor, Context, Image, ImageFormat, InteractiveElement as _, IntoElement as _,
    ParentElement as _, Styled as _, Window, div, img, px,
};
use studio_host_common::config::HOST_URL;
use studio_ui::theme;

use super::config::*;
use super::types::Workspace;
use crate::utils::claim_star_prompt;

/// Identifies the star request among the notifications.
pub(super) struct StarNotice;

impl Workspace {
    /// Asks for a star once the app has run for a while.
    pub(super) fn schedule_star_prompt(&self, window: &mut Window, cx: &mut Context<Self>) {
        let executor = cx.background_executor().clone();
        cx.spawn_in(window, async move |this, cx| {
            executor.timer(STAR_PROMPT_DELAY).await;
            while let Ok(false) =
                this.update_in(cx, |this, window, cx| this.try_star_prompt(window, cx))
            {
                executor.timer(STAR_PROMPT_RETRY).await;
            }
        })
        .detach();
    }

    /// Gives `false` while a dialog or a recording is in the way.
    fn try_star_prompt(&self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.take.is_some() || window.has_active_dialog(cx) {
            return false;
        }
        match claim_star_prompt() {
            Ok(true) => window.push_notification(star_notice(), cx),
            Ok(false) => {}
            // Without a saved flag it would come back, so it is not shown.
            Err(error) => tracing::warn!(%error, "could not save the star prompt flag"),
        }
        true
    }
}

fn star_notice() -> Notification {
    let logo = Arc::new(Image::from_bytes(
        ImageFormat::Png,
        STAR_PROMPT_LOGO.to_vec(),
    ));
    Notification::new()
        .id::<StarNotice>()
        .placement(Anchor::BottomRight)
        .autohide(false)
        .w(px(STAR_PROMPT_WIDTH))
        .content(move |_, _, cx| {
            let colors = theme(cx).colors;
            let text = div()
                .flex_1()
                .min_w_0()
                .child(div().font_semibold().child(STAR_PROMPT_TITLE))
                .child(
                    div()
                        .text_sm()
                        .text_color(colors.text_muted)
                        .child(STAR_PROMPT_BODY),
                );
            let dismiss = Button::new("star-dismiss")
                .small()
                .label(STAR_PROMPT_DISMISS)
                .on_click(cx.listener(|notice, _, window, cx| notice.dismiss(window, cx)));
            let open = Button::new("star-open")
                .small()
                .primary()
                .icon(Icon::new(IconName::StarFill))
                .label(STAR_PROMPT_OPEN)
                .on_click(cx.listener(|notice, _, window, cx| {
                    cx.open_url(HOST_URL);
                    notice.dismiss(window, cx);
                }));
            div()
                .flex()
                .flex_col()
                .gap_3()
                .child(
                    div()
                        .flex()
                        .gap_3()
                        .child(
                            img(logo.clone())
                                .size(px(STAR_PROMPT_LOGO_SIZE))
                                .flex_none(),
                        )
                        .child(text),
                )
                .child(
                    div()
                        .flex()
                        .justify_end()
                        .gap_2()
                        .child(
                            div()
                                .debug_selector(|| "star-dismiss".into())
                                .child(dismiss),
                        )
                        .child(div().debug_selector(|| "star-open".into()).child(open)),
                )
                .into_any_element()
        })
}
