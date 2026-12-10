//! Mixer strip list and selection.

use gpui::{
    App, AppContext as _, Context, FocusHandle, Focusable, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, StatefulInteractiveElement as _, StyleRefinement, Styled as _,
    Window, div, px,
};
use studio_core::{MAX_MIXER_TRACKS, MixerTrackIndex};
use studio_state::{AppState, ChangeScope, ProjectEvent};
use studio_ui::theme;

use super::actions::{
    LinkChannels, MoveTrackLeft, MoveTrackRight, RenameTrack, SelectAllTracks, SoloTrack,
};
use super::config::{
    CLIP_GAP, CLIP_HEIGHT, FADER_AREA, FADER_GAP, KEY_CONTEXT, STRIP_HEIGHT, STRIP_TOP, STRIP_WIDTH,
};
use super::effects::effect_column;
use super::sends::incoming_send;
use super::types::{Mixer, TrackControls, TrackMeter};

pub(in crate::mixer) mod edits;
mod meter;

impl Mixer {
    /// Creates the view.
    pub fn new(_window: &mut Window, cx: &mut Context<Self>) -> Self {
        let project = AppState::global(cx).project.clone();
        cx.subscribe(&project, |this, project, event, cx| {
            if matches!(
                event,
                ProjectEvent::Loaded | ProjectEvent::Changed(ChangeScope::Mixer | ChangeScope::All)
            ) {
                if matches!(event, ProjectEvent::Loaded)
                    || project
                        .read(cx)
                        .project()
                        .mixer_track(this.selected)
                        .is_none()
                {
                    this.set_selection(MixerTrackIndex::MASTER, false, cx);
                }
                cx.notify();
            }
        })
        .detach();
        let meters = (0..MAX_MIXER_TRACKS)
            .map(|index| cx.new(|cx| TrackMeter::new(MixerTrackIndex(index as u16), cx)))
            .collect();
        let focus_handle = cx.focus_handle();
        let mixer = cx.weak_entity();
        let strips = (0..MAX_MIXER_TRACKS)
            .map(|index| {
                cx.new(|cx| {
                    TrackControls::new(
                        MixerTrackIndex(index as u16),
                        mixer.clone(),
                        focus_handle.clone(),
                        cx,
                    )
                })
            })
            .collect();
        Self {
            focus_handle,
            selected: MixerTrackIndex::MASTER,
            all_selected: false,
            meters,
            strips,
        }
    }

    pub(crate) fn select(&mut self, index: MixerTrackIndex, cx: &mut Context<Self>) {
        self.set_selection(index, false, cx);
    }

    fn set_selection(&mut self, index: MixerTrackIndex, all: bool, cx: &mut Context<Self>) {
        if self.selected == index && self.all_selected == all {
            return;
        }
        self.selected = index;
        self.all_selected = all;
        // The effect column follows the selection.
        cx.notify();
        let project = AppState::global(cx).project.read(cx).project();
        let previous = self
            .strips
            .first()
            .map_or(MixerTrackIndex::MASTER, |strip| strip.read(cx).selected);
        // Strips that gain or lose the incoming send badge redraw too.
        let badged = |strip: MixerTrackIndex| {
            incoming_send(project, previous, strip).is_some()
                || incoming_send(project, index, strip).is_some()
        };
        let changed = self
            .strips
            .iter()
            .filter_map(|strip| {
                let strip_index = strip.read(cx).index;
                let chosen = all || strip_index == index;
                (strip.read(cx).chosen != chosen || badged(strip_index))
                    .then(|| (strip.clone(), chosen))
            })
            .collect::<Vec<_>>();
        for strip in &self.strips {
            strip.update(cx, |strip, _| strip.selected = index);
        }
        for (strip, chosen) in changed {
            strip.update(cx, |strip, cx| {
                strip.chosen = chosen;
                cx.notify();
            });
        }
    }
}

impl Focusable for Mixer {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for Mixer {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = theme(cx);
        let project = AppState::global(cx).project.read(cx).project();
        let strips = div()
            .id("mixer-strips")
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .overflow_x_scroll()
            .overflow_y_scroll()
            .children(
                self.strips
                    .iter()
                    .zip(&self.meters)
                    .take(project.mixer.tracks.len())
                    .map(|(strip, meter)| {
                        let frame = StyleRefinement::default()
                            .w(px(STRIP_WIDTH))
                            .h(px(STRIP_HEIGHT));
                        let meter_width = theme.sizes.meter_width;
                        let fader_width = theme.sizes.fader_width;
                        let height = theme.sizes.fader_height;
                        // The clip light sits right above the meter.
                        let light = px(CLIP_HEIGHT + CLIP_GAP);
                        // The meter and the controls are siblings so meter events cannot
                        // invalidate the cached controls.
                        div()
                            .relative()
                            .w(px(STRIP_WIDTH))
                            .h(px(STRIP_HEIGHT))
                            .flex_shrink_0()
                            .child(strip.clone().cached(frame))
                            .child(
                                div()
                                    .absolute()
                                    .left(
                                        (px(STRIP_WIDTH - FADER_GAP - 1.0)
                                            - meter_width
                                            - fader_width)
                                            / 2.0,
                                    )
                                    .top(px(STRIP_TOP) + (px(FADER_AREA) - height) / 2.0 - light)
                                    .child(meter.clone().cached(
                                        StyleRefinement::default().w(meter_width).h(height + light),
                                    )),
                            )
                    }),
            );
        div()
            .key_context(KEY_CONTEXT)
            .track_focus(&self.focus_handle)
            .size_full()
            .flex()
            .bg(theme.colors.panel)
            .text_color(theme.colors.text)
            .on_action(cx.listener(|this, _: &SoloTrack, _, cx| this.toggle_solo(cx)))
            .on_action(cx.listener(|this, _: &RenameTrack, window, cx| this.rename(window, cx)))
            .on_action(cx.listener(|this, _: &LinkChannels, _, cx| this.link_channels(cx)))
            .on_action(cx.listener(|this, _: &MoveTrackLeft, _, cx| this.move_track(-1, cx)))
            .on_action(cx.listener(|this, _: &MoveTrackRight, _, cx| this.move_track(1, cx)))
            .on_action(cx.listener(|this, _: &SelectAllTracks, _, cx| {
                this.set_selection(this.selected, true, cx);
            }))
            .child(strips)
            .child(effect_column(self.selected, cx))
    }
}
