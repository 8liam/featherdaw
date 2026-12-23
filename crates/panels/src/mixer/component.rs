//! Mixer strip list and selection.

use gpui::component::input::{InputEvent, InputState};
use gpui::{
    AnyElement, App, AppContext as _, Context, Entity, FocusHandle, Focusable,
    InteractiveElement as _, IntoElement, ParentElement as _, Pixels, Render, SharedString,
    StatefulInteractiveElement as _, StyleRefinement, Styled as _, Window, canvas, div, px,
};
use studio_core::{EffectSlotId, MAX_MIXER_TRACKS, MixerTrackIndex};
use studio_state::{AppState, ChangeScope, DraggedSample, EngineEvent, ProjectEvent};
use studio_ui::{Theme, theme};

use super::actions::{
    LinkChannels, MoveTrackLeft, MoveTrackRight, RenameTrack, SelectAllTracks, SelectNextTrack,
    SelectPreviousTrack, SoloTrack,
};
use super::config::{
    DOCK_GAP, DROP_OPACITY, EFFECTS_WIDTH, FADER_TOP, KEY_CONTEXT, LUFS_ROW_HEIGHT, METER_GAP,
    MIXER_TITLE, STRETCH_EPSILON, STRIP_BORDER, STRIP_WIDTH, TITLE_SEPARATOR,
};
use super::effects::{effect_column, effect_name, rename_slot};
use super::types::{Inspector, LoudnessReadout, Mixer, SlotRename, TrackControls, TrackMeter};
use crate::channel_rack::channel_row::{SampleTarget, assign_sample};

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
        let engine = AppState::global(cx).engine.clone();
        cx.subscribe(&engine, |_, _, event, cx| {
            if matches!(event, EngineEvent::CrashesChanged) {
                cx.notify();
            }
        })
        .detach();
        let meters = (0..MAX_MIXER_TRACKS)
            .map(|index| {
                let index = MixerTrackIndex(index as u16);
                cx.new(|cx| TrackMeter::new(index, index == MixerTrackIndex::MASTER, cx))
            })
            .collect();
        let focus_handle = cx.focus_handle();
        let mixer = cx.weak_entity();
        let strip = |index: MixerTrackIndex, cx: &mut Context<Self>| {
            let mixer = mixer.clone();
            let focus = focus_handle.clone();
            cx.new(|cx| TrackControls::new(index, mixer, focus, cx))
        };
        let strips = (0..MAX_MIXER_TRACKS)
            .map(|index| strip(MixerTrackIndex(index as u16), cx))
            .collect();
        let current_strip = strip(MixerTrackIndex::MASTER, cx);
        current_strip.update(cx, |strip, _| strip.current = true);
        let current_meter = cx.new(|cx| TrackMeter::new(MixerTrackIndex::MASTER, true, cx));
        let inspector = cx.new(|cx| Inspector::new(mixer.clone(), cx));
        let loudness = cx.new(LoudnessReadout::new);
        Self {
            focus_handle,
            selected: MixerTrackIndex::MASTER,
            all_selected: false,
            scroll: Default::default(),
            meters,
            strips,
            current_strip,
            current_meter,
            inspector_visible: true,
            slot_rename: None,
            inspector,
            fader_stretch: px(0.0),
            loudness,
            strip_width: px(STRIP_WIDTH),
        }
    }

    /// "Mixer - <selected track>", for the title bar.
    pub fn panel_title(&self, cx: &App) -> SharedString {
        let project = AppState::global(cx).project.read(cx).project();
        match project.mixer_track(self.selected) {
            Some(track) => format!("{MIXER_TITLE}{TITLE_SEPARATOR}{}", track.name).into(),
            None => MIXER_TITLE.into(),
        }
    }

    pub(crate) fn select(&mut self, index: MixerTrackIndex, cx: &mut Context<Self>) {
        self.set_selection(index, false, cx);
    }

    /// Left and Right: the track beside the selected one, scrolled into view.
    fn select_beside(&mut self, delta: i16, cx: &mut Context<Self>) {
        let project = AppState::global(cx).project.read(cx).project();
        let last = project.mixer.tracks.len().saturating_sub(1);
        let index = self.selected.0.saturating_add_signed(delta);
        let index = index.min(u16::try_from(last).unwrap_or(u16::MAX));
        self.select(MixerTrackIndex(index), cx);
        // The master is docked and not in the scrolled list.
        if let Some(insert) = usize::from(index).checked_sub(1) {
            self.scroll.scroll_to_item(insert);
        }
    }

    pub(in crate::mixer) fn set_selection(
        &mut self,
        index: MixerTrackIndex,
        all: bool,
        cx: &mut Context<Self>,
    ) {
        if self.selected == index && self.all_selected == all {
            return;
        }
        self.selected = index;
        self.all_selected = all;
        // The effect column and the title follow the selection.
        cx.notify();
        // Every send switch depends on the selected track, so all strips redraw.
        for strip in &self.strips {
            strip.update(cx, |strip, cx| {
                strip.selected = index;
                strip.chosen = all || strip.index == index;
                cx.notify();
            });
        }
        self.current_strip.update(cx, |strip, cx| {
            strip.set_index(index, cx);
            strip.selected = index;
        });
        self.current_meter
            .update(cx, |meter, cx| meter.set_index(index, cx));
    }

    /// Sets the width of every strip.
    pub(in crate::mixer) fn set_strip_width(&mut self, width: Pixels, cx: &mut Context<Self>) {
        if self.strip_width != width {
            self.strip_width = width;
            cx.notify();
        }
    }

    /// Shows or hides the track inspector.
    pub(in crate::mixer) fn toggle_inspector(&mut self, cx: &mut Context<Self>) {
        self.inspector_visible = !self.inspector_visible;
        cx.notify();
    }

    /// Turns an effect slot's name into a text field. Enter or leaving the
    /// field saves it; an empty name restores the processor's.
    pub(in crate::mixer) fn start_slot_rename(
        &mut self,
        slot: EffectSlotId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let project = AppState::global(cx).project.read(cx).project();
        let Some(effect) = project.effect(slot) else {
            return;
        };
        let registry = AppState::global(cx)
            .engine
            .read(cx)
            .processors()
            .registry()
            .clone();
        let name = effect
            .name
            .clone()
            .unwrap_or_else(|| effect_name(&registry, &effect.processor.processor));
        let input = cx.new(|cx| {
            let mut input = InputState::new(window, cx);
            input.set_value(name, window, cx);
            input.select_all(window, cx);
            input.focus(window, cx);
            input
        });
        let subscription = cx.subscribe_in(&input, window, |this, input, event, window, cx| {
            let enter = matches!(event, InputEvent::PressEnter { .. });
            if (enter || matches!(event, InputEvent::Blur))
                && let Some(rename) = this.slot_rename.take()
            {
                rename_slot(rename.slot, input, cx);
                if enter {
                    this.focus_handle.focus(window, cx);
                }
                cx.notify();
            }
        });
        self.slot_rename = Some(SlotRename {
            slot,
            input,
            _subscription: subscription,
        });
        cx.notify();
    }

    /// Grows or shrinks every fader so the strips fill `space`, the height
    /// of the strip area, but never below the theme fader height.
    fn fit_faders(&mut self, space: Pixels, palette: &Theme, cx: &mut Context<Self>) {
        let stretch = (space - TrackControls::height(palette, px(0.0))).max(px(0.0));
        if (stretch - self.fader_stretch).abs() < px(STRETCH_EPSILON) {
            return;
        }
        self.fader_stretch = stretch;
        for strip in self.strips.iter().chain([&self.current_strip]) {
            strip.update(cx, |strip, cx| {
                strip.fader_stretch = stretch;
                cx.notify();
            });
        }
        for meter in self.meters.iter().chain([&self.current_meter]) {
            meter.update(cx, |meter, cx| {
                meter.fader_stretch = stretch;
                cx.notify();
            });
        }
        cx.notify();
    }

    /// One strip with its meter laid over it. The meter and the controls are
    /// siblings so meter events cannot invalidate the cached controls.
    ///
    /// A browser sample dropped on the strip becomes a new sampler channel
    /// routed to `index`, as FL routes content dropped on a mixer track.
    fn strip(
        index: MixerTrackIndex,
        strip: &Entity<TrackControls>,
        meter: &Entity<TrackMeter>,
        palette: &Theme,
        (width, stretch): (Pixels, Pixels),
    ) -> AnyElement {
        let height = TrackControls::height(palette, stretch);
        let frame = StyleRefinement::default().w(width).h(height);
        let (fader_width, meter_width) = (palette.sizes.fader_width, palette.sizes.meter_width);
        // The controls leave this room beside their fader.
        let fader_left = (width - px(STRIP_BORDER + METER_GAP) - fader_width - meter_width) / 2.0;
        div()
            .id(("mixer-strip-drop", usize::from(index.0)))
            .debug_selector(move || format!("mixer-strip-{index}", index = index.0))
            .relative()
            .w(width)
            .h(height)
            .flex_shrink_0()
            .drag_over::<DraggedSample>(|style, _, _, _| style.opacity(DROP_OPACITY))
            .on_drop(move |sample: &DraggedSample, _, cx| {
                assign_sample(
                    SampleTarget::NewChannel {
                        mixer_track: Some(index),
                    },
                    sample.path.clone(),
                    sample.name.clone(),
                    cx,
                );
                cx.stop_propagation();
            })
            .child(strip.clone().cached(frame))
            .child(
                div()
                    .debug_selector(move || format!("mixer-meter-{index}", index = index.0))
                    .absolute()
                    .left(fader_left + fader_width + px(METER_GAP))
                    .top(px(FADER_TOP))
                    .child(
                        meter.clone().cached(
                            StyleRefinement::default()
                                .w(meter_width)
                                .h(palette.sizes.fader_height + stretch),
                        ),
                    ),
            )
            .into_any_element()
    }
}

impl Mixer {
    /// The inspector of the selected track. A rename field types into an
    /// input the cache would not follow, so it is drawn fresh meanwhile.
    fn inspector(&self, cx: &mut Context<Self>) -> AnyElement {
        let colors = theme(cx).colors;
        let body = if self.slot_rename.is_some() {
            div()
                .flex_1()
                .min_h_0()
                .child(effect_column(
                    self.selected,
                    self.slot_rename.as_ref(),
                    cx.weak_entity(),
                    cx,
                ))
                .into_any_element()
        } else {
            let selected = self.selected;
            self.inspector
                .update(cx, |inspector, cx| inspector.show(selected, cx));
            self.inspector
                .clone()
                .cached(StyleRefinement::default().flex_1().min_h_0().w_full())
                .into_any_element()
        };
        div()
            .flex_none()
            .w(px(EFFECTS_WIDTH))
            .h_full()
            .flex()
            .flex_col()
            .border_l_1()
            .border_color(colors.border)
            .child(
                self.loudness.clone().cached(
                    StyleRefinement::default()
                        .flex_none()
                        .w_full()
                        .h(px(LUFS_ROW_HEIGHT)),
                ),
            )
            .child(body)
            .into_any_element()
    }
}

impl Focusable for Mixer {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for Mixer {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = *theme(cx);
        let project = AppState::global(cx).project.read(cx).project();
        let count = project.mixer.tracks.len();
        let stretch = (self.strip_width, self.fader_stretch);
        let mixer = cx.weak_entity();
        // Measures the strip area after layout; a new height refits the
        // faders on the next frame.
        let measure = canvas(
            move |bounds, _, cx| {
                let space = bounds.size.height;
                cx.defer(move |cx| {
                    let _ = mixer.update(cx, |mixer, cx| mixer.fit_faders(space, &palette, cx));
                });
            },
            |_, (), _, _| {},
        )
        .absolute()
        .size_full();
        let master = self
            .strips
            .first()
            .zip(self.meters.first())
            .map(|(strip, meter)| {
                Self::strip(MixerTrackIndex::MASTER, strip, meter, &palette, stretch)
            });
        let dock = div()
            .id("mixer-dock")
            .flex_none()
            .h_full()
            .flex()
            .overflow_y_scroll()
            .children(master)
            .child(Self::strip(
                self.selected,
                &self.current_strip,
                &self.current_meter,
                &palette,
                stretch,
            ));
        let inserts = div()
            .id("mixer-strips")
            .relative()
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .overflow_x_scroll()
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .children(
                self.strips
                    .iter()
                    .zip(&self.meters)
                    .take(count)
                    .enumerate()
                    .skip(1)
                    .map(|(index, (strip, meter))| {
                        let index = MixerTrackIndex(index as u16);
                        Self::strip(index, strip, meter, &palette, stretch)
                    }),
            )
            .child(measure);
        div()
            .id("mixer")
            .key_context(KEY_CONTEXT)
            .role(gpui::Role::Group)
            .aria_label(MIXER_TITLE)
            .track_focus(&self.focus_handle)
            .size_full()
            .flex()
            .bg(palette.colors.panel)
            .text_color(palette.colors.text)
            .on_action(cx.listener(|this, _: &SelectPreviousTrack, _, cx| {
                this.select_beside(-1, cx);
            }))
            .on_action(cx.listener(|this, _: &SelectNextTrack, _, cx| this.select_beside(1, cx)))
            .on_action(cx.listener(|this, _: &SoloTrack, _, cx| this.toggle_solo(cx)))
            .on_action(cx.listener(|this, _: &RenameTrack, window, cx| this.rename(window, cx)))
            .on_action(cx.listener(|this, _: &LinkChannels, _, cx| this.link_channels(cx)))
            .on_action(cx.listener(|this, _: &MoveTrackLeft, _, cx| this.move_track(-1, cx)))
            .on_action(cx.listener(|this, _: &MoveTrackRight, _, cx| this.move_track(1, cx)))
            .on_action(cx.listener(|this, _: &SelectAllTracks, _, cx| {
                this.set_selection(this.selected, true, cx);
            }))
            .child(dock)
            .child(
                div()
                    .flex_none()
                    .w(px(DOCK_GAP))
                    .h_full()
                    .bg(palette.colors.background),
            )
            .child(inserts)
            .children(self.inspector_visible.then(|| self.inspector(cx)))
    }
}
