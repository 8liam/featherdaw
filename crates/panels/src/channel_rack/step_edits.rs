//! Step gestures and keyboard editing.

use gpui::{App, Context, DispatchPhase, MouseButton, MouseUpEvent, WeakEntity, Window};
use studio_core::rack::{FillEvery, StepTransform, fill_steps, transform_steps};
use studio_core::time::{step_to_tick, ticks_per_step};
use studio_core::{ChannelId, Edit, Note, Pattern, Project, Tick};
use studio_state::AppState;
use studio_state::steps::{lane_key, plain_lane, step_cell, step_shift};

use super::super::config::*;
use super::super::step_grid::pattern_steps;
use super::super::types::{
    ChannelRack, StepGesture, apply, batch, clamp_note, edit_project, hint, root_key, select,
};

impl ChannelRack {
    pub(in crate::channel_rack) fn start_step(
        &mut self,
        channel: ChannelId,
        step: u32,
        paint: bool,
        button: MouseButton,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        window.focus(&self.focus_handle, cx);
        if !self.selection.1.contains(&channel) {
            select([channel].into_iter().collect(), cx);
        }
        // A step pressed elsewhere takes over from the keyboard.
        self.step_cursor = self.step_cursor.filter(|cursor| *cursor == step);
        self.gesture = Some(StepGesture {
            pattern: self.selection.0,
            channel,
            button,
            paint,
            steps: step..=step,
        });
        cx.notify();
    }

    /// The first selected channel and, for a lane of plain steps, whether the
    /// step under the cursor is on.
    fn cursor_step(&self, step: u32, cx: &App) -> Option<(ChannelId, Option<bool>)> {
        let channel = *self.selection.1.first()?;
        let project = AppState::global(cx).project.read(cx).project();
        let notes = lane_notes(project.pattern(self.selection.0)?, channel);
        let on = plain_lane(notes).then(|| notes.iter().any(|note| step_cell(note) == Some(step)));
        Some((channel, on))
    }

    /// Names the step under the cursor in the hint bar.
    fn hint_step(&self, step: u32, cx: &mut Context<Self>) {
        if let Some((_, Some(on))) = self.cursor_step(step, cx) {
            let state = if on { STEP_IS_ON } else { STEP_IS_OFF };
            hint(format!("{STEP_CURSOR_HINT} {}: {state}", step + 1), cx);
        }
    }

    /// Shows the step cursor, then moves it. It selects a channel when none is.
    pub(super) fn move_step_cursor(&mut self, delta: i32, cx: &mut Context<Self>) {
        if self.selection.1.is_empty() {
            self.select_adjacent(1, cx);
        }
        let last = self.steps(cx).saturating_sub(1);
        let step = self
            .step_cursor
            .map_or(0, |step| step.saturating_add_signed(delta).min(last));
        self.step_cursor = Some(step);
        self.hint_step(step, cx);
        cx.notify();
    }

    /// Turns the step under the cursor on or off. A lane with a melody opens
    /// in the piano roll, as a click on it does. Without a cursor the key is
    /// left to the workspace.
    pub(super) fn toggle_step(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((step, (channel, on))) = self
            .step_cursor
            .and_then(|step| Some((step, self.cursor_step(step, cx)?)))
        else {
            cx.propagate();
            return;
        };
        match on {
            Some(on) => {
                self.start_step(channel, step, !on, MouseButton::Left, window, cx);
                self.finish_step(cx);
                self.hint_step(step, cx);
            }
            None => {
                let workspace = AppState::global(cx).workspace.clone();
                workspace.update(cx, |state, cx| state.toggle_piano_roll(channel, cx));
            }
        }
    }

    /// Hides the step cursor. Without one the key is left to the workspace.
    pub(super) fn leave_steps(&mut self, cx: &mut Context<Self>) {
        if self.step_cursor.take().is_some() {
            cx.notify();
        } else {
            cx.propagate();
        }
    }

    pub(in crate::channel_rack) fn extend_step(
        &mut self,
        channel: ChannelId,
        step: u32,
        button: MouseButton,
        cx: &mut Context<Self>,
    ) {
        if let Some(gesture) = &mut self.gesture
            && gesture.channel == channel
            && gesture.button == button
            && !gesture.steps.contains(&step)
        {
            gesture.steps = step.min(*gesture.steps.start())..=step.max(*gesture.steps.end());
            cx.notify();
        }
    }

    pub(super) fn track_step_release(rack: &WeakEntity<Self>, window: &mut Window) {
        let rack = rack.clone();
        window.on_mouse_event(move |event: &MouseUpEvent, phase, _, cx| {
            if phase == DispatchPhase::Capture {
                let _ = rack.update(cx, |this, cx| {
                    if event.button == MouseButton::Left {
                        this.stop_preview(cx);
                    }
                    if this
                        .gesture
                        .as_ref()
                        .is_some_and(|gesture| gesture.button == event.button)
                    {
                        this.finish_step(cx);
                    }
                });
            }
        });
    }

    fn finish_step(&mut self, cx: &mut Context<Self>) {
        let Some(gesture) = self.gesture.take() else {
            return;
        };
        edit_project(cx, |store, cx| {
            let song = store.project();
            let Some(pattern) = song.pattern(gesture.pattern) else {
                return Ok(());
            };
            let Some(channel) = song.channel(gesture.channel) else {
                return Ok(());
            };
            let notes = lane_notes(pattern, channel.id);
            let root = lane_key(notes, root_key(&channel.kind));
            if !plain_lane(notes) {
                return Ok(());
            }
            let max = pattern_steps(pattern, song.time_signature).saturating_sub(1);
            let end = (*gesture.steps.end()).min(max);
            let steps = *gesture.steps.start()..=end;
            if gesture.paint {
                let enabled = notes.iter().filter_map(step_cell).collect::<Vec<_>>();
                let notes = steps
                    .filter(|step| enabled.binary_search(step).is_err())
                    .map(|step| Note {
                        id: store.allocate_note_id(),
                        start: step_to_tick(u64::from(step)),
                        length: ticks_per_step(),
                        key: root,
                        velocity: STEP_VELOCITY,
                        pan: 0.0,
                        muted: false,
                        expr: Default::default(),
                    })
                    .collect::<Vec<_>>();
                if !notes.is_empty() {
                    store.apply(
                        batch(
                            PAINT_STEPS,
                            vec![Edit::AddNotes {
                                pattern: gesture.pattern,
                                channel: gesture.channel,
                                notes,
                            }],
                        ),
                        cx,
                    )?;
                }
            } else {
                let ids = notes
                    .iter()
                    .filter(|note| step_cell(note).is_some_and(|step| steps.contains(&step)))
                    .map(|note| note.id)
                    .collect::<Vec<_>>();
                if !ids.is_empty() {
                    store.apply(
                        batch(
                            ERASE_STEPS,
                            vec![Edit::RemoveNotes {
                                pattern: gesture.pattern,
                                channel: gesture.channel,
                                ids,
                            }],
                        ),
                        cx,
                    )?;
                }
            }
            Ok(())
        });
        cx.notify();
    }

    pub(super) fn copy_steps(&mut self, cut: bool, cx: &mut Context<Self>) {
        let song = AppState::global(cx).project.read(cx).project();
        let Some(pattern) = song.pattern(self.selection.0) else {
            return;
        };
        let channels = self.step_lanes(song, pattern);
        if channels.is_empty() {
            return;
        }
        self.clipboard = channels
            .iter()
            .map(|(_, _, notes)| notes.to_vec())
            .collect();
        if cut {
            let edits = channels
                .into_iter()
                .filter(|(_, _, notes)| !notes.is_empty())
                .map(|(channel, _, notes)| Edit::RemoveNotes {
                    pattern: pattern.id,
                    channel,
                    ids: notes.iter().map(|note| note.id).collect(),
                })
                .collect::<Vec<_>>();
            if !edits.is_empty() {
                apply(batch(CUT_STEPS, edits), cx);
            }
        }
    }

    pub(super) fn paste_steps(&mut self, cx: &mut Context<Self>) {
        if self.clipboard.is_empty() {
            return;
        }
        edit_project(cx, |store, cx| {
            let project = store.project();
            let Some(pattern) = project.pattern(self.selection.0) else {
                return Ok(());
            };
            let max =
                u64::from(pattern_steps(pattern, project.time_signature)) * ticks_per_step().0;
            let targets = self.step_lanes(project, pattern);
            let pattern = pattern.id;
            let mut edits = Vec::new();
            let mut pending = Vec::new();
            for (index, (channel, root, notes)) in targets.into_iter().enumerate() {
                let source = if self.clipboard.len() == 1 { 0 } else { index };
                let Some(copied) = self.clipboard.get(source) else {
                    break;
                };
                let ids = notes.iter().map(|note| note.id).collect::<Vec<_>>();
                if !ids.is_empty() {
                    edits.push(Edit::RemoveNotes {
                        pattern,
                        channel,
                        ids,
                    });
                }
                let notes = copied
                    .iter()
                    .filter(|note| note.start.0 < max)
                    .cloned()
                    .collect::<Vec<_>>();
                pending.push((channel, root, notes));
            }
            for (channel, root, mut notes) in pending {
                for note in &mut notes {
                    note.id = store.allocate_note_id();
                    note.key = root;
                    clamp_note(note);
                }
                if !notes.is_empty() {
                    edits.push(Edit::AddNotes {
                        pattern,
                        channel,
                        notes,
                    });
                }
            }
            if !edits.is_empty() {
                store.apply(batch(PASTE_STEPS, edits), cx)?;
            }
            Ok(())
        });
    }

    pub(super) fn shift_steps(&mut self, delta: i64, cx: &mut Context<Self>) {
        let song = AppState::global(cx).project.read(cx).project();
        let Some(pattern) = song.pattern(self.selection.0) else {
            return;
        };
        let length = i64::from(pattern_steps(pattern, song.time_signature));
        if length <= 1 {
            return;
        }
        let edits = self
            .step_lanes(song, pattern)
            .into_iter()
            .filter(|(_, _, notes)| !notes.is_empty())
            .map(|(channel, _, notes)| {
                let notes = notes
                    .iter()
                    .filter_map(|note| {
                        let step = i64::from(step_cell(note)?);
                        let mut note = note.clone();
                        note.start = step_to_tick((step + delta).rem_euclid(length) as u64)
                            .saturating_add(Tick(step_shift(&note)));
                        clamp_note(&mut note);
                        Some(note)
                    })
                    .collect();
                Edit::ReplaceNotes {
                    pattern: pattern.id,
                    channel,
                    notes,
                }
            })
            .collect::<Vec<_>>();
        if !edits.is_empty() {
            apply(batch(SHIFT_STEPS, edits), cx);
        }
    }

    /// FL's "Fill each N steps" from step `offset` on every selected
    /// channel, as one undo step.
    pub(super) fn fill_selected(&mut self, every: u32, offset: u32, cx: &mut Context<Self>) {
        let Some(every) = FillEvery::new(every) else {
            return;
        };
        let pattern = self.selection.0;
        let channels = self.selection.1.clone();
        if channels.is_empty() {
            return;
        }
        edit_project(cx, |store, cx| {
            let edits = store.plan_with(|project| {
                let mut edits = Vec::new();
                for channel in channels.iter().copied() {
                    edits.extend(fill_steps(
                        project,
                        pattern,
                        channel,
                        every,
                        offset,
                        STEP_VELOCITY,
                    )?);
                }
                Ok(edits)
            })?;
            if !edits.is_empty() {
                store.apply(batch(FILL_STEPS, edits), cx)?;
            }
            Ok(())
        });
    }

    /// Reverses or randomizes the steps of every selected channel, inside
    /// each channel's loop, as one undo step.
    pub(in crate::channel_rack) fn transform_selected(
        &mut self,
        transform: StepTransform,
        cx: &mut Context<Self>,
    ) {
        let pattern = self.selection.0;
        let channels = self.selection.1.clone();
        if channels.is_empty() {
            return;
        }
        let label = match transform {
            StepTransform::Randomize { .. } => RANDOMIZE_STEPS,
            StepTransform::Shift(_) => SHIFT_STEPS,
            StepTransform::Reverse => REVERSE_STEPS,
        };
        edit_project(cx, |store, cx| {
            let edits = store.plan_with(|project| {
                let mut edits = Vec::new();
                for channel in channels.iter().copied() {
                    let lane = project
                        .pattern(pattern)
                        .and_then(|pattern| pattern.lane(channel))
                        .map_or(&[][..], |lane| lane.notes.as_slice());
                    if plain_lane(lane) {
                        edits.extend(transform_steps(project, pattern, channel, transform, None)?);
                    }
                }
                Ok(edits)
            })?;
            if !edits.is_empty() {
                store.apply(batch(label, edits), cx)?;
            }
            Ok(())
        });
    }

    fn step_lanes<'a>(
        &self,
        song: &'a Project,
        pattern: &'a Pattern,
    ) -> Vec<(ChannelId, u8, &'a [Note])> {
        let length = u64::from(pattern_steps(pattern, song.time_signature)) * ticks_per_step().0;
        song.channels
            .iter()
            .filter(|channel| self.selection.1.contains(&channel.id))
            .filter_map(|channel| {
                let root = root_key(&channel.kind);
                let notes = lane_notes(pattern, channel.id);
                let visible = &notes[..notes.partition_point(|note| note.start.0 < length)];
                plain_lane(notes).then_some((channel.id, lane_key(notes, root), visible))
            })
            .collect()
    }
}

fn lane_notes(pattern: &Pattern, channel: ChannelId) -> &[Note] {
    pattern.lane(channel).map_or(&[], |lane| &lane.notes)
}
