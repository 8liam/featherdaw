//! Browser split, playlist background and floating panels.

use gpui::component::resizable::{h_resizable, resizable_panel};
use gpui::{
    AnyElement, Context, DispatchPhase, Div, InteractiveElement as _, IntoElement, MouseDownEvent,
    ParentElement as _, StyleRefinement, Styled as _, canvas, div, px,
};
use studio_core::PanelKind;
use studio_state::{AppState, PanelVisibility};
use studio_ui::{header_slot, title_bar_row};

use super::config::{BROWSER_MAX_WIDTH, BROWSER_MIN_WIDTH, SPLIT_HALF_GAP, SPLIT_ID};
use super::plugin_place::Area;
use super::types::{PanelId, Workspace};

impl Workspace {
    pub(super) fn main_area(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let panels = AppState::global(cx).workspace.read(cx).panels;
        let desk = self.desk(panels, cx);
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
                            this.browser_width = f32::from(width) - SPLIT_HALF_GAP;
                        });
                    }
                })
                .child(
                    resizable_panel()
                        .size(px(self.browser_width + SPLIT_HALF_GAP))
                        .size_range(
                            px(BROWSER_MIN_WIDTH + SPLIT_HALF_GAP)
                                ..px(BROWSER_MAX_WIDTH + SPLIT_HALF_GAP),
                        )
                        .fixed()
                        .pr(px(SPLIT_HALF_GAP))
                        .child(
                            Self::focus_on_press(PanelKind::Browser, cx)
                                .size_full()
                                .child(
                                    self.browser
                                        .clone()
                                        .cached(StyleRefinement::default().size_full()),
                                ),
                        ),
                )
                .child(resizable_panel().pl(px(SPLIT_HALF_GAP)).child(desk)),
        )
    }

    /// Wraps a panel without a frame of its own. A press on any part of it,
    /// its buttons too, gives it the focus, as on a floating panel.
    fn focus_on_press(kind: PanelKind, cx: &Context<Self>) -> Div {
        div().capture_any_mouse_down(cx.listener(move |this, _, window, cx| {
            if this.focused_panel(window, cx) != Some(kind.into()) {
                this.focus_panel(kind, window, cx);
            }
        }))
    }

    /// The playlist with the floating panels over it.
    fn desk(&self, panels: PanelVisibility, cx: &mut Context<Self>) -> AnyElement {
        let floating: Vec<_> = self
            .stack
            .iter()
            .filter_map(|id| {
                let (visible, placed) = match *id {
                    PanelId::Fixed(kind) => (panels.is_visible(kind), true),
                    PanelId::Plugin(key) => {
                        let panel = self.plugin(key)?;
                        (panel.visible, panel.placed)
                    }
                };
                let frame = self.floating(*id).filter(|_| visible)?.frame.clone();
                Some((frame, placed))
            })
            .collect();
        self.space.update(cx, |space, _| {
            let placed = floating.iter().filter(|(_, placed)| *placed);
            space.set_shown(placed.map(|(frame, _)| frame));
        });
        let floating = floating.into_iter().map(|(frame, placed)| {
            if placed {
                frame.into_any_element()
            } else {
                // Laid out for its height, and not seen before it has a place.
                div()
                    .absolute()
                    .size_full()
                    .invisible()
                    .child(frame)
                    .into_any_element()
            }
        });
        let (size, workspace) = (self.desk_size.clone(), cx.weak_entity());
        let pressed = workspace.clone();
        let probe = canvas(
            move |bounds, _, cx| {
                let area = Area {
                    width: f32::from(bounds.size.width),
                    height: f32::from(bounds.size.height),
                    ..Area::default()
                };
                if size.replace(area) != area {
                    cx.defer(move |cx| {
                        let _ = workspace.update(cx, |this, cx| this.desk_resized(cx));
                    });
                }
            },
            move |_, (), window, _| {
                // Panels hide the presses on them from what is under them.
                window.on_mouse_event(move |_: &MouseDownEvent, phase, window, cx| {
                    if phase == DispatchPhase::Capture {
                        let _ = pressed.update(cx, |this, cx| this.leave_plugin_text(window, cx));
                    }
                });
            },
        )
        .absolute()
        .size_full();
        div()
            .id("desk")
            .debug_selector(|| "desk".into())
            .relative()
            .size_full()
            .overflow_hidden()
            .children(panels.is_visible(PanelKind::Playlist).then(|| {
                // The playlist is the backdrop, not a floating panel, but it
                // gets the same title bar with its tools.
                Self::focus_on_press(PanelKind::Playlist, cx)
                    .track_focus(&self.playlist_frame)
                    .on_any_mouse_down(|_, window, _| window.prevent_default())
                    .size_full()
                    .flex()
                    .flex_col()
                    .child(
                        title_bar_row(cx)
                            .child(header_slot(self.playlist.read(cx).header_controls())),
                    )
                    .child(div().flex_1().min_h_0().child(self.playlist.clone()))
            }))
            .child(probe)
            .children(floating)
            .child(self.space.clone())
            .into_any_element()
    }
}
