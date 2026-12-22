//! The Loop Slicer's rows: loading, cutting and dumping the loop, and its
//! waveform with slice markers to add, move and remove.

use std::path::PathBuf;

use gpui::component::Sizable as _;
use gpui::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui::{
    AnyElement, App, Bounds, Context, DispatchPhase, HitboxBehavior, InteractiveElement as _,
    IntoElement, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, ParentElement as _,
    Pixels, SharedString, Styled as _, canvas, div, px,
};
use studio_analysis::slices::config::MERGE_GAP_SECS;
use studio_analysis::slices::{BeatTempo, OnsetSlicing, SliceMode};
use studio_core::time::ticks_per_bar;
use studio_core::{PPQ, ProcessorKey};
use studio_plugin::ProcessorConfig;
use studio_plugin::builtin::{MAX_SLICES, SLICER_ID, SlicerLoop};
use studio_state::{AppState, DraggedSample};
use studio_ui::{Knob, KnobSize, SampleView, ThemeColors, TooltipExt as _};

use super::config::*;
use super::kits::{channel, hint};
use super::types::ParamEditor;
use crate::presets;

/// Slicing settings and what the pointer is doing on the waveform.
#[derive(Debug, Default)]
pub struct SlicerView {
    /// How transients are picked.
    slicing: OnsetSlicing,
    /// Slice whose settings were last opened.
    pub(super) selected: usize,
    drag: Option<MarkerDrag>,
    /// Seed of the last shuffled dump.
    seed: u64,
}

/// A marker under drag, saved on release.
#[derive(Debug, Clone, Copy)]
struct MarkerDrag {
    marker: usize,
    frame: u64,
}

/// Maps the waveform's pixels to frames of the loop.
#[derive(Debug, Clone, Copy)]
struct Scale {
    left: f32,
    width: f32,
    frames: u64,
}

impl Scale {
    fn new(bounds: Bounds<Pixels>, frames: u64) -> Self {
        Self {
            left: f32::from(bounds.origin.x) + SampleView::INSET,
            width: (f32::from(bounds.size.width) - 2.0 * SampleView::INSET).max(1.0),
            frames,
        }
    }

    /// The frame under `x`, inside the loop.
    fn frame(self, x: Pixels) -> u64 {
        let share = f64::from((f32::from(x) - self.left) / self.width).clamp(0.0, 1.0);
        ((share * self.frames as f64).round() as u64).min(self.frames.saturating_sub(1))
    }

    /// The marker near enough to `x` to grab, the nearest first.
    fn marker(self, starts: &[u64], x: Pixels) -> Option<usize> {
        let distance = |start: u64| {
            let at = self.left + self.width * share(start, self.frames);
            (at - f32::from(x)).abs()
        };
        starts
            .iter()
            .map(|start| distance(*start))
            .enumerate()
            .filter(|(_, distance)| *distance <= MARKER_GRAB)
            .min_by(|(_, a), (_, b)| a.total_cmp(b))
            .map(|(index, _)| index)
    }
}

fn share(frame: u64, frames: u64) -> f32 {
    (frame as f64 / frames.max(1) as f64) as f32
}

impl ParamEditor {
    /// The Loop Slicer's buttons and waveform, or nothing for other
    /// processors. A sample dropped on them loads as the loop.
    pub(super) fn slicer_rows(
        &self,
        config: &ProcessorConfig,
        colors: ThemeColors,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if config.processor.as_str() != SLICER_ID {
            return None;
        }
        let key = self.key;
        let layout = SlicerLoop::from_blob(&config.state.blob);
        let label = layout.as_ref().map_or_else(
            || NO_LOOP.to_owned(),
            |layout| {
                let count = layout.starts.len();
                format!("{} · {count} {SLICES_SUFFIX}", layout.file_name())
            },
        );
        let row = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_2()
            .child(
                studio_ui::button("slicer-load")
                    .small()
                    .label(LOAD_LOOP)
                    .tip(LOAD_LOOP_TOOLTIP)
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.pick_file(LOAD_LOOP, window, cx, move |path, cx| {
                            load_loop(key, path, cx);
                        });
                    })),
            )
            .children(layout.is_some().then(|| self.slicer_tools(colors, cx)))
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .text_sm()
                    .text_color(colors.text_muted)
                    .child(SharedString::from(label)),
            );
        Some(
            div()
                .id(SLICER_ROW_ID)
                .flex()
                .flex_col()
                .gap(px(GAP))
                .on_drop(cx.listener(move |_, sample: &DraggedSample, _, cx| {
                    load_loop(key, sample.path.clone(), cx);
                    cx.stop_propagation();
                }))
                .child(row)
                .children(layout.map(|layout| self.slicer_wave(layout, colors, cx)))
                .into_any_element(),
        )
    }

    /// Cutting, dumping and placing, once a loop is loaded.
    fn slicer_tools(&self, colors: ThemeColors, cx: &mut Context<Self>) -> AnyElement {
        let key = self.key;
        let slicing = self.slicer.slicing;
        let editor = cx.entity().downgrade();
        let menu = studio_ui::button("slicer-cut")
            .small()
            .label(CUT_LOOP)
            .tip(CUT_LOOP_TOOLTIP)
            .dropdown_caret(true)
            .dropdown_menu(move |menu, _, cx| {
                let tempo = beat_tempo(cx);
                let item = |label: &'static str, mode: SliceMode| {
                    PopupMenuItem::new(label).on_click(move |_, _, cx| cut(key, mode, cx))
                };
                let menu = menu
                    .item(item(CUT_TRANSIENTS, SliceMode::Onsets(slicing)))
                    .item(item(CUT_SYLLABLES, SliceMode::Syllables(slicing)))
                    .separator();
                let menu = CUT_BEATS.into_iter().fold(menu, |menu, (label, beats)| {
                    menu.item(item(label, SliceMode::Beats { beats, tempo }))
                });
                CUT_PARTS
                    .into_iter()
                    .fold(menu.separator(), |menu, (label, slices)| {
                        menu.item(item(label, SliceMode::Grid { slices }))
                    })
            });
        let (turn, release) = (editor.clone(), editor.clone());
        let sensitivity = Knob::new(SENSITIVITY_ID, slicing.sensitivity)
            .size(KnobSize::Compact)
            .label(SENSITIVITY.into())
            .value_text(|value| format!("{:.0}%", value * PERCENT).into())
            .default_value(OnsetSlicing::default().sensitivity)
            .on_change(move |value, _, cx| {
                let _ = turn.update(cx, |this, cx| this.set_sensitivity(value, cx));
            })
            .on_commit(move |value, _, cx| {
                let _ = release.update(cx, |this, cx| {
                    this.set_sensitivity(value, cx);
                    cut(key, SliceMode::Onsets(this.slicer.slicing), cx);
                });
            });
        let (turn, release) = (editor.clone(), editor);
        let range = SHORTEST_MAX_SECS - MERGE_GAP_SECS;
        let secs = move |value: f32| MERGE_GAP_SECS + f64::from(value.clamp(0.0, 1.0)) * range;
        let position = ((slicing.min_length_secs - MERGE_GAP_SECS) / range) as f32;
        let shortest = Knob::new(SHORTEST_ID, position)
            .size(KnobSize::Compact)
            .label(SHORTEST.into())
            .value_text(move |value| format!("{:.0} ms", secs(value) * 1_000.0).into())
            .default_value(0.0)
            .on_change(move |value, _, cx| {
                let _ = turn.update(cx, |this, cx| this.set_shortest(secs(value), cx));
            })
            .on_commit(move |value, _, cx| {
                let _ = release.update(cx, |this, cx| {
                    this.set_shortest(secs(value), cx);
                    cut(key, SliceMode::Onsets(this.slicer.slicing), cx);
                });
            });
        let captioned = |knob: Knob, caption: &'static str| {
            div()
                .flex()
                .items_center()
                .gap_1()
                .text_xs()
                .text_color(colors.text_muted)
                .child(knob)
                .child(caption)
        };
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_2()
            .child(menu)
            .child(captioned(sensitivity, SENSITIVITY))
            .child(captioned(shortest, SHORTEST))
            .child(
                studio_ui::button("slicer-dump")
                    .small()
                    .label(DUMP_SLICES)
                    .tip(DUMP_SLICES_TOOLTIP)
                    .on_click(move |_, _, cx| dump(key, None, cx)),
            )
            .child(
                studio_ui::button("slicer-shuffle")
                    .small()
                    .label(SHUFFLE_SLICES)
                    .tip(SHUFFLE_SLICES_TOOLTIP)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.slicer.seed = this.slicer.seed.wrapping_add(1);
                        dump(key, Some(this.slicer.seed), cx);
                    })),
            )
            .child(
                studio_ui::button("slicer-place")
                    .small()
                    .label(PLACE_SLICE)
                    .tip(PLACE_SLICE_TOOLTIP)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if let Some(channel) = channel(key, cx) {
                            presets::place_slice(channel, this.slicer.selected, cx);
                        }
                    })),
            )
            .into_any_element()
    }

    fn set_sensitivity(&mut self, value: f32, cx: &mut Context<Self>) {
        self.slicer.slicing.sensitivity = value;
        cx.notify();
    }

    fn set_shortest(&mut self, secs: f64, cx: &mut Context<Self>) {
        self.slicer.slicing.min_length_secs = secs;
        cx.notify();
    }

    /// The loop's waveform with its markers, and a layer that hears the mouse.
    fn slicer_wave(
        &self,
        layout: SlicerLoop,
        colors: ThemeColors,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let peaks = AppState::global(cx)
            .engine
            .read(cx)
            .processors()
            .controller(self.key)
            .and_then(|controller| controller.sample_overview())
            .unwrap_or_else(|| Vec::new().into());
        let mut starts = layout.starts.clone();
        if let Some(drag) = self.slicer.drag
            && let Some(start) = starts.get_mut(drag.marker)
        {
            *start = drag.frame;
        }
        let selected = self.slicer.selected.min(starts.len().saturating_sub(1));
        // A dragged marker ends the slice before it early.
        let next = starts.get(selected + 1).copied().unwrap_or(layout.frames);
        let end = layout.slice_end(selected).min(next);
        let region = starts
            .get(selected)
            .map(|start| [share(*start, layout.frames), share(end, layout.frames)]);
        let markers = starts
            .iter()
            .map(|start| share(*start, layout.frames))
            .collect();
        let editor = cx.entity().downgrade();
        let layer = canvas(
            |bounds, window, _| window.insert_hitbox(bounds, HitboxBehavior::Normal),
            move |bounds, hitbox, window, _| {
                let scale = Scale::new(bounds, layout.frames);
                let (press, motion, release) = (editor.clone(), editor.clone(), editor);
                let starts = layout.starts.clone();
                window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
                    if phase == DispatchPhase::Bubble
                        && event.button == MouseButton::Left
                        && hitbox.is_hovered_at(event.position, window)
                    {
                        cx.stop_propagation();
                        let _ = press.update(cx, |this, cx| {
                            this.press_wave(scale, &starts, event, cx);
                        });
                    }
                });
                let starts = layout.starts.clone();
                window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
                    if phase == DispatchPhase::Capture {
                        let frame = scale.frame(event.position.x);
                        let _ = motion.update(cx, |this, cx| {
                            this.drag_marker(&starts, layout.frames, frame, cx);
                        });
                    }
                });
                let starts = layout.starts.clone();
                window.on_mouse_event(move |event: &MouseUpEvent, phase, _, cx| {
                    if phase == DispatchPhase::Capture && event.button == MouseButton::Left {
                        let _ = release.update(cx, |this, cx| this.drop_marker(&starts, cx));
                    }
                });
            },
        )
        .size_full();
        let height = px(SLICER_WAVE_HEIGHT);
        div()
            .flex()
            .flex_col()
            .gap(px(CONTROL_GAP))
            .child(
                div()
                    .id(SLICER_WAVE_ID)
                    .debug_selector(|| SLICER_WAVE_ID.to_owned())
                    .relative()
                    .w_full()
                    .h(height)
                    .child(
                        SampleView::new(peaks)
                            .region(region)
                            .markers(markers)
                            .height(height),
                    )
                    .child(div().absolute().top_0().left_0().size_full().child(layer)),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(colors.text_muted)
                    .child(MARKER_HINT),
            )
            .into_any_element()
    }

    /// Alt-click removes the marker under the pointer and a plain press
    /// grabs it. Elsewhere a double-click adds one and a click opens the
    /// slice's settings.
    fn press_wave(
        &mut self,
        scale: Scale,
        starts: &[u64],
        event: &MouseDownEvent,
        cx: &mut Context<Self>,
    ) {
        let frame = scale.frame(event.position.x);
        match scale.marker(starts, event.position.x) {
            Some(marker) if event.modifiers.alt => {
                // The last marker stays: a loop has at least one slice.
                if starts.len() > 1 {
                    let mut starts = starts.to_vec();
                    starts.remove(marker);
                    self.commit_markers(&starts, cx);
                }
            }
            Some(marker) => {
                self.slicer.drag = Some(MarkerDrag {
                    marker,
                    frame: starts[marker],
                });
                self.select_slice(marker, cx);
            }
            None if event.click_count == 2 => {
                if starts.len() >= MAX_SLICES {
                    return hint(MARKERS_FULL.to_owned(), cx);
                }
                let mut starts = starts.to_vec();
                starts.push(frame);
                self.commit_markers(&starts, cx);
            }
            None => {
                let after = starts.partition_point(|start| *start <= frame);
                self.select_slice(after.saturating_sub(1), cx);
            }
        }
    }

    /// Moves the marker under drag to `frame`, between its neighbours.
    fn drag_marker(&mut self, starts: &[u64], frames: u64, frame: u64, cx: &mut Context<Self>) {
        let Some(drag) = &mut self.slicer.drag else {
            return;
        };
        let low = match drag.marker.checked_sub(1).and_then(|at| starts.get(at)) {
            Some(before) => before + 1,
            None => 0,
        };
        let high = starts.get(drag.marker + 1).copied().unwrap_or(frames);
        drag.frame = frame.min(high.saturating_sub(1)).max(low);
        cx.notify();
    }

    fn drop_marker(&mut self, starts: &[u64], cx: &mut Context<Self>) {
        let Some(drag) = self.slicer.drag.take() else {
            return;
        };
        cx.notify();
        let mut moved = starts.to_vec();
        if let Some(start) = moved.get_mut(drag.marker)
            && *start != drag.frame
        {
            *start = drag.frame;
            self.commit_markers(&moved, cx);
        }
    }

    fn commit_markers(&self, starts: &[u64], cx: &mut Context<Self>) {
        if let Some(channel) = channel(self.key, cx) {
            presets::set_markers(channel, starts, cx);
        }
    }

    /// Highlights a slice and opens the tab with its settings.
    fn select_slice(&mut self, index: usize, cx: &mut Context<Self>) {
        self.slicer.selected = index;
        self.tab = 1 + index / SLICES_PER_TAB;
        cx.notify();
    }
}

/// Beat grids follow the loop's own tempo, or the song's if it has none.
fn beat_tempo(cx: &App) -> BeatTempo {
    let project = AppState::global(cx).project.read(cx).project();
    BeatTempo::Detect {
        song_bpm: project.tempo.0,
        beats_per_bar: ticks_per_bar(project.time_signature).0 as f64 / f64::from(PPQ),
    }
}

fn load_loop(key: ProcessorKey, path: PathBuf, cx: &mut App) {
    if let Some(channel) = channel(key, cx) {
        presets::load_loop(channel, path, cx);
    }
}

fn cut(key: ProcessorKey, mode: SliceMode, cx: &mut App) {
    if let Some(channel) = channel(key, cx) {
        presets::cut_loop(channel, mode, cx);
    }
}

fn dump(key: ProcessorKey, shuffle: Option<u64>, cx: &mut App) {
    if let Some(channel) = channel(key, cx) {
        presets::dump_slices(channel, shuffle, cx);
    }
}
