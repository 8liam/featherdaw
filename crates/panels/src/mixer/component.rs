//! Mixer strip list and selection.

use gpui::{
    App, AppContext as _, Context, FocusHandle, Focusable, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, StatefulInteractiveElement as _, Styled as _, Window, div,
};
use studio_core::{MAX_MIXER_TRACKS, MixerTrackIndex};
use studio_state::{AppState, ChangeScope, ProjectEvent};
use studio_ui::theme;

use super::actions::{
    LinkChannels, MoveTrackLeft, MoveTrackRight, RenameTrack, SelectAllTracks, SoloTrack,
};
use super::config::KEY_CONTEXT;
use super::types::{Mixer, TrackMeter};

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
                    this.selected = MixerTrackIndex::MASTER;
                    this.all_selected = false;
                }
                cx.notify();
            }
        })
        .detach();
        let meters = (0..MAX_MIXER_TRACKS)
            .map(|index| cx.new(|cx| TrackMeter::new(MixerTrackIndex(index as u16), cx)))
            .collect();
        Self {
            focus_handle: cx.focus_handle(),
            selected: MixerTrackIndex::MASTER,
            all_selected: false,
            meters,
        }
    }

    pub(crate) fn select(&mut self, index: MixerTrackIndex, cx: &mut Context<Self>) {
        if self.selected != index || self.all_selected {
            self.selected = index;
            self.all_selected = false;
            cx.notify();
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
        div()
            .id("mixer-strips")
            .key_context(KEY_CONTEXT)
            .track_focus(&self.focus_handle)
            .size_full()
            .flex()
            .overflow_x_scroll()
            .overflow_y_scroll()
            .bg(theme.colors.panel)
            .text_color(theme.colors.text)
            .on_action(cx.listener(|this, _: &SoloTrack, _, cx| this.toggle_solo(cx)))
            .on_action(cx.listener(|this, _: &RenameTrack, window, cx| this.rename(window, cx)))
            .on_action(cx.listener(|this, _: &LinkChannels, _, cx| this.link_channels(cx)))
            .on_action(cx.listener(|this, _: &MoveTrackLeft, _, cx| this.move_track(-1, cx)))
            .on_action(cx.listener(|this, _: &MoveTrackRight, _, cx| this.move_track(1, cx)))
            .on_action(cx.listener(|this, _: &SelectAllTracks, _, cx| {
                this.all_selected = true;
                cx.notify();
            }))
            .children(
                project
                    .mixer
                    .tracks
                    .iter()
                    .zip(&self.meters)
                    .enumerate()
                    .map(|(index, (track, meter))| {
                        self.strip(MixerTrackIndex(index as u16), track, meter, cx)
                    }),
            )
    }
}
