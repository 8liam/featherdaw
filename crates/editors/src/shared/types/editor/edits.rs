//! Edit construction and keyboard commands.

use std::borrow::Cow;

use gpui::{App, Context, Window};
use studio_core::{
    ClipId, Edit, EditLabel, EngineCommand, HumanizeAmount, NOTE_FINE_PITCH_MAX, Note, NoteChanges,
    NoteDirection, NoteFilter, NoteId, NoteOp, Snap, SnapRound, Tick, filter_notes,
    note_change_edits, transform_notes,
};
use studio_state::{AppState, ProjectStore, types::EditTool};

use crate::piano_roll::config::{
    ARP_GATE, ARP_LABEL, CHOP_LABEL, CHOP_PATTERN_CELLS, FLIP_LABEL, GLUE_LABEL, GROUP_LABEL,
    HUMANIZE_LABEL, KEYS_PER_OCTAVE, LEGATO_LABEL, LIMIT_LABEL, LIMIT_OCTAVES,
    LIMIT_VELOCITY_PRESETS, PERCENT, QUANTIZE_LABEL, SCALE_SNAP_LABEL, STRUM_LABEL, UNGROUP_LABEL,
};
use crate::piano_roll::group::{group, ungroup};
use crate::piano_roll::interaction::{legato, quantize};
use crate::piano_roll::lane_target::LaneTarget;
use crate::shared::{
    actions::Command,
    config::*,
    snap::{cell_size, line_snap, resolved},
    types::{Change, Item, Kind},
};

use super::Editor;

pub(crate) fn apply_batch(
    store: &mut ProjectStore,
    label: &'static str,
    edits: Vec<Edit>,
    cx: &mut Context<ProjectStore>,
) -> bool {
    if edits.is_empty() {
        return false;
    }
    let edit = Edit::Batch {
        label: EditLabel(Cow::Borrowed(label)),
        edits,
    };
    if let Err(error) = store.apply(edit, cx) {
        tracing::warn!(%error, label, "editor edit failed");
        return false;
    }
    true
}

impl Editor {
    pub(in crate::shared) fn selected(&self) -> Vec<Item> {
        self.model
            .items
            .iter()
            .cloned()
            .filter(|item| self.selection.contains(&item.id()))
            .collect()
    }

    pub(in crate::shared) fn set_tool(tool: EditTool, cx: &mut App) {
        AppState::global(cx)
            .workspace
            .clone()
            .update(cx, |workspace, cx| workspace.set_tool(tool, cx));
    }

    pub(crate) fn command(
        &mut self,
        command: Command,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match command {
            Command::Playlist(command) => self.playlist_command(command, window, cx),
            Command::Tool(tool) => Self::set_tool(tool, cx),
            Command::SelectAll => {
                self.selection = self.model.items.iter().map(|item| item.id()).collect()
            }
            Command::Deselect => self.selection.clear(),
            Command::Invert => {
                self.selection = self
                    .model
                    .items
                    .iter()
                    .map(|item| item.id())
                    .filter(|id| !self.selection.contains(id))
                    .collect()
            }
            Command::Copy | Command::Cut => {
                self.clipboard = self.selected();
                if matches!(command, Command::Cut) {
                    self.apply_items(DELETE, vec![(Change::Remove, self.clipboard.clone())], cx);
                }
            }
            Command::Delete => {
                self.apply_items(DELETE, vec![(Change::Remove, self.selected())], cx)
            }
            Command::Duplicate => {
                let items = self.selected();
                let end = items
                    .iter()
                    .map(|item| item.end())
                    .max()
                    .unwrap_or(Tick::ZERO);
                let at = self.model.meter.snap(end, self.snap(), SnapRound::Ceil);
                self.paste_items(items, at, DUPLICATE, cx);
            }
            Command::Paste => {
                let at = self.current_playhead(cx).max(self.viewport.at_x(0.0));
                let at = self.model.meter.snap(at, self.snap(), SnapRound::Floor);
                self.paste_items(self.clipboard.clone(), at, PASTE, cx);
            }
            Command::Nudge(ticks, rows) => {
                let cell = cell_size(self.snap(), self.model.signature).0 as i64;
                self.nudge(ticks * cell, rows, cx);
            }
            Command::Tick(ticks) => self.nudge(ticks, 0, cx),
            Command::Row(delta) => self.select_row(delta, cx),
            Command::Mute(muted) => {
                let items = self
                    .selected()
                    .into_iter()
                    .filter(|item| item.muted() != muted)
                    .map(|item| item.with_mute(muted))
                    .collect();
                self.apply_items(MUTE, vec![(Change::Replace, items)], cx);
            }
            Command::Home => {
                Self::send(EngineCommand::SetPosition(Tick::ZERO), cx);
                self.viewport.left = 0.0;
            }
            Command::Zoom(direction) => {
                let center = self.layout.get().width() / 2.0;
                self.viewport
                    .zoom_at(center, self.viewport.scale * ZOOM_FACTOR.powf(direction));
            }
            Command::Center => {
                let center = f64::from(self.layout.get().width()) / 2.0;
                self.viewport.left =
                    (self.current_playhead(cx).0 as f64 - center / self.viewport.scale).max(0.0);
            }
            Command::ZoomSlot(slot) => {
                let center = self.layout.get().width() / 2.0;
                if let Some(scale) = MAX_ZOOM_SLOTS.get(slot) {
                    self.viewport.zoom_at(center, *scale);
                }
            }
            Command::ShowAll | Command::ShowSelection => {
                let (start, end) = if matches!(command, Command::ShowSelection) {
                    extent(self.selected().into_iter())
                } else if self.kind == Kind::PianoRoll && self.model.items.is_empty() {
                    (Tick::ZERO, self.model.pattern_end)
                } else {
                    extent(self.model.items.iter().cloned())
                };
                self.viewport.fit(start, end, self.layout.get().width());
            }
            Command::Quantize(starts) => {
                let items = quantize(self.selected(), self.snap(), self.model.signature, starts);
                self.apply_items(QUANTIZE, vec![(Change::Replace, items)], cx);
            }
            Command::Legato if self.kind == Kind::PianoRoll => {
                self.transform(LEGATO_LABEL, &NoteOp::Legato, cx)
            }
            Command::Legato => {
                let items = legato(&self.model.items, &self.selection);
                self.apply_items(LEGATO, vec![(Change::Replace, items)], cx);
            }
            Command::VelocityLane => self.velocity = !self.velocity,
            Command::ScaleRoot(root) => self.piano.scale.root = root % KEYS_PER_OCTAVE,
            Command::ScaleKind(kind) => self.piano.scale.kind = kind,
            Command::ScaleSnap => self.piano.snap_to_scale = !self.piano.snap_to_scale,
            Command::Ghosts => {
                let show = !self.settings.ghosts;
                AppState::global(cx)
                    .workspace
                    .clone()
                    .update(cx, |workspace, cx| {
                        workspace.set_ghost_notes(Some(show), None, cx)
                    });
            }
            Command::GhostChannel(channel) => {
                AppState::global(cx)
                    .workspace
                    .clone()
                    .update(cx, |workspace, cx| {
                        workspace.toggle_ghost_channel(channel, cx)
                    });
            }
            Command::RulerMode => self.ruler = self.ruler.toggled(),
            Command::Chord(chord) => self.piano.chord = chord,
            Command::Glide(glide) => self.piano.toggle_glide(glide),
            Command::NoteColor(color) => self.piano.color = color,
            Command::Lane(target) => self.show_lane(target, cx),
            Command::CycleLane => self.show_lane(self.piano.lane.next(), cx),
            Command::Strum => {
                let direction = if self.piano.strum_down {
                    NoteDirection::Down
                } else {
                    NoteDirection::Up
                };
                let op = NoteOp::Strum {
                    time: Tick(self.piano.strum_time),
                    tension: signed_share(self.piano.strum_tension),
                    velocity: signed_share(self.piano.strum_velocity),
                    direction,
                };
                self.transform(STRUM_LABEL, &op, cx);
            }
            Command::Group => {
                let notes = group(&self.model.items, &self.note_targets_selected());
                self.replace_notes(GROUP_LABEL, notes, cx);
            }
            Command::Ungroup => {
                let notes = ungroup(&self.note_targets_selected());
                self.replace_notes(UNGROUP_LABEL, notes, cx);
            }
            Command::RowWithNotes(delta) => self.select_row_with_notes(delta, cx),
            Command::QuantizeStrength(strength) => self.piano.quantize_strength = strength,
            Command::HumanizeTiming(amount) => self.piano.humanize_timing = amount,
            Command::HumanizeVelocity(amount) => self.piano.humanize_velocity = amount,
            Command::QuantizeNotes => {
                let op = NoteOp::Quantize {
                    grid: self.transform_grid(),
                    parts: self.piano.quantize_parts,
                    strength: self.piano.quantize_strength,
                    swing: self.piano.quantize_swing,
                };
                self.transform(QUANTIZE_LABEL, &op, cx);
            }
            Command::Humanize => {
                let grid = self.transform_grid().0;
                let amount = HumanizeAmount {
                    timing: Tick(grid * u64::from(self.piano.humanize_timing) / PERCENT),
                    velocity: share(self.piano.humanize_velocity),
                    pan: share(self.piano.humanize_pan),
                    fine_pitch: share(self.piano.humanize_fine) * NOTE_FINE_PITCH_MAX,
                };
                let op = NoteOp::Humanize {
                    amount,
                    seed: self.piano.seed,
                };
                self.piano.seed = self.piano.seed.wrapping_add(1);
                self.transform(HUMANIZE_LABEL, &op, cx);
            }
            Command::Chop => {
                let op = NoteOp::Chop {
                    lengths: vec![self.transform_grid()],
                };
                self.transform(CHOP_LABEL, &op, cx);
            }
            Command::ChopPattern => {
                let grid = self.transform_grid().0;
                let op = NoteOp::Chop {
                    lengths: CHOP_PATTERN_CELLS
                        .iter()
                        .map(|cells| Tick(grid * cells))
                        .collect(),
                };
                self.transform(CHOP_LABEL, &op, cx);
            }
            Command::Glue => self.transform(GLUE_LABEL, &NoteOp::Glue, cx),
            Command::QuantizeParts(parts) => self.piano.quantize_parts = parts,
            Command::QuantizeSwing(swing) => self.piano.quantize_swing = swing,
            Command::HumanizePan(amount) => self.piano.humanize_pan = amount,
            Command::HumanizeFine(amount) => self.piano.humanize_fine = amount,
            Command::StrumTime(ticks) => self.piano.strum_time = ticks,
            Command::StrumTension(tension) => self.piano.strum_tension = tension,
            Command::StrumVelocity(change) => self.piano.strum_velocity = change,
            Command::StrumDown => self.piano.strum_down = !self.piano.strum_down,
            Command::Arpeggiate => {
                let op = NoteOp::Arpeggiate {
                    step: self.transform_grid(),
                    gate: ARP_GATE,
                    direction: self.piano.arp_direction,
                    octaves: self.piano.arp_octaves,
                };
                self.transform(ARP_LABEL, &op, cx);
            }
            Command::ArpDirection(direction) => self.piano.arp_direction = direction,
            Command::ArpOctaves(octaves) => self.piano.arp_octaves = octaves,
            Command::Flip(axis) => self.transform(FLIP_LABEL, &NoteOp::Flip { axis }, cx),
            Command::SnapNotesToScale => {
                let op = NoteOp::SnapToScale {
                    scale: self.piano.scale,
                };
                self.transform(SCALE_SNAP_LABEL, &op, cx);
            }
            Command::Limit => {
                let low = (self.piano.limit_octave + 1).saturating_mul(KEYS_PER_OCTAVE);
                let high = low.saturating_add(LIMIT_OCTAVES * KEYS_PER_OCTAVE - 1);
                let (quiet, loud) = self.piano.limit_velocity;
                let op = NoteOp::Limit {
                    keys: Some((low, high.min(studio_core::MIDI_KEY_MAX))),
                    velocity: (self.piano.limit_velocity != LIMIT_VELOCITY_PRESETS[0])
                        .then(|| (share(quiet), share(loud))),
                };
                self.transform(LIMIT_LABEL, &op, cx);
            }
            Command::LimitOctave(octave) => self.piano.limit_octave = octave,
            Command::LimitVelocity(quiet, loud) => self.piano.limit_velocity = (quiet, loud),
            Command::SelectSameKeys => {
                let keys: Vec<u8> = self.selected_notes().iter().map(|note| note.key).collect();
                self.select_notes(|note| keys.contains(&note.key));
            }
            Command::SelectSameVelocity => {
                let selected = self.selected_notes();
                let quiet = selected.iter().map(|note| note.velocity).reduce(f32::min);
                let loud = selected.iter().map(|note| note.velocity).reduce(f32::max);
                if let (Some(quiet), Some(loud)) = (quiet, loud) {
                    self.select_filter(NoteFilter {
                        velocity: Some((quiet, loud)),
                        ..NoteFilter::default()
                    });
                }
            }
            Command::SelectParity(parity) => self.select_filter(NoteFilter {
                parity: Some(parity),
                ..NoteFilter::default()
            }),
        }
        self.redraw(cx);
    }

    pub(in crate::shared) fn snap(&self) -> studio_core::Snap {
        resolved(
            self.settings.snap,
            self.viewport.scale,
            self.model.signature,
        )
    }

    /// Selected notes, or every note when nothing is selected. Empty outside the piano roll.
    fn note_targets(&self) -> Vec<Note> {
        if self.kind != Kind::PianoRoll {
            return Vec::new();
        }
        let all = self.selection.is_empty();
        self.model
            .items
            .iter()
            .filter(|item| all || self.selection.contains(&item.id()))
            .filter_map(|item| match item {
                Item::Note(note) => Some(note.clone()),
                Item::Clip { .. } => None,
            })
            .collect()
    }

    /// Selected notes only. Empty outside the piano roll.
    fn note_targets_selected(&self) -> Vec<Note> {
        if self.selection.is_empty() {
            return Vec::new();
        }
        self.note_targets()
    }

    /// Adds every note that shares a group with a selected note.
    pub(in crate::shared) fn extend_groups(&mut self) {
        let groups: std::collections::BTreeSet<u32> = self
            .model
            .items
            .iter()
            .filter(|item| self.selection.contains(&item.id()))
            .filter_map(|item| match item {
                Item::Note(note) => note.expr.group,
                Item::Clip { .. } => None,
            })
            .collect();
        if groups.is_empty() {
            return;
        }
        self.selection
            .extend(self.model.items.iter().filter_map(|item| match item {
                Item::Note(note) if note.expr.group.is_some_and(|g| groups.contains(&g)) => {
                    Some(note.id.0)
                }
                _ => None,
            }));
    }

    /// Grid cell for note transforms. With snap off it follows the visible grid.
    fn transform_grid(&self) -> Tick {
        let snap = if self.settings.snap == Snap::None {
            line_snap(self.viewport.scale, self.model.signature)
        } else {
            self.snap()
        };
        cell_size(snap, self.model.signature)
    }

    /// Every note of the lane. Empty outside the piano roll.
    fn lane_notes(&self) -> Vec<Note> {
        if self.kind != Kind::PianoRoll {
            return Vec::new();
        }
        self.model
            .items
            .iter()
            .filter_map(|item| match item {
                Item::Note(note) => Some(note.clone()),
                Item::Clip { .. } => None,
            })
            .collect()
    }

    fn selected_notes(&self) -> Vec<Note> {
        self.lane_notes()
            .into_iter()
            .filter(|note| self.selection.contains(&note.id.0))
            .collect()
    }

    fn select_notes(&mut self, keep: impl Fn(&Note) -> bool) {
        self.selection = self
            .lane_notes()
            .iter()
            .filter(|note| keep(note))
            .map(|note| note.id.0)
            .collect();
    }

    fn select_filter(&mut self, filter: NoteFilter) {
        self.selection = filter_notes(&self.lane_notes(), &filter)
            .iter()
            .map(|note| note.id.0)
            .collect();
    }

    /// Runs `op` on the selected notes (or all of them) as one undo step.
    /// Notes the transform adds become the selection, with the ones it reshaped.
    fn transform(&mut self, label: &'static str, op: &NoteOp, cx: &mut Context<Self>) {
        let targets = self.note_targets();
        if targets.is_empty() {
            return;
        }
        let changes = transform_notes(&self.lane_notes(), &targets, op);
        self.apply_note_changes(label, changes, cx);
    }

    fn apply_note_changes(
        &mut self,
        label: &'static str,
        changes: NoteChanges,
        cx: &mut Context<Self>,
    ) {
        let Some(channel) = self.settings.channel else {
            return;
        };
        if changes.is_empty() {
            return;
        }
        let pattern = self.settings.pattern;
        let kept: Vec<u64> = changes.replaced.iter().map(|note| note.id.0).collect();
        let project = AppState::global(cx).project.clone();
        let added = project.update(cx, |store, cx| {
            let edits = note_change_edits(pattern, channel, changes, || store.allocate_note_id());
            let added: Vec<u64> = edits
                .iter()
                .filter_map(|edit| match edit {
                    Edit::AddNotes { notes, .. } => Some(notes.iter().map(|note| note.id.0)),
                    _ => None,
                })
                .flatten()
                .collect();
            apply_batch(store, label, edits, cx).then_some(added)
        });
        if let Some(added) = added
            && !added.is_empty()
        {
            self.selection = added.into_iter().chain(kept).collect();
        }
    }

    /// Shows the event lane on `target`. Pattern automation is only kept
    /// fresh while a channel target shows, so one is read when it is picked.
    fn show_lane(&mut self, target: LaneTarget, cx: &mut Context<Self>) {
        self.piano.lane = target;
        self.velocity = true;
        if target.automation().is_some() {
            self.refresh_model(cx);
        }
    }

    fn replace_notes(&mut self, label: &'static str, notes: Vec<Note>, cx: &mut Context<Self>) {
        let items = notes.into_iter().map(Item::Note).collect();
        self.apply_items(label, vec![(Change::Replace, items)], cx);
    }

    fn select_row(&mut self, delta: i64, cx: &mut Context<Self>) {
        let state = AppState::global(cx);
        if self.kind == Kind::Playlist {
            self.selected_row = (self.selected_row as i64 + delta)
                .clamp(0, self.model.row_count().saturating_sub(1) as i64)
                as usize;
            let layout = self.layout.get();
            if self.selected_row < self.model.row_count() {
                let top = self.model.rows[self.selected_row];
                let bottom = self.model.rows[self.selected_row + 1];
                let height = f32::from(layout.grid().size.height);
                self.viewport.scroll_y = self
                    .viewport
                    .scroll_y
                    .max(bottom - height)
                    .min(top)
                    .max(0.0);
            }
        } else {
            let project = state.project.read(cx).project();
            let Some(old) = self
                .settings
                .channel
                .and_then(|id| project.channel_index(id))
            else {
                return;
            };
            let index = (old as i64 + delta)
                .clamp(0, project.channels.len().saturating_sub(1) as i64)
                as usize;
            let id = project.channels[index].id;
            state.workspace.clone().update(cx, |workspace, cx| {
                workspace.set_selected_channels(smallvec::smallvec![id], cx)
            });
        }
    }

    /// Selects the nearest channel past the current one, in `delta`'s
    /// direction, that has notes in the pattern (FL's H and J).
    fn select_row_with_notes(&mut self, delta: i64, cx: &mut Context<Self>) {
        if self.kind != Kind::PianoRoll {
            return;
        }
        let state = AppState::global(cx);
        let project = state.project.read(cx).project();
        let Some(pattern) = project.pattern(self.settings.pattern) else {
            return;
        };
        let Some(current) = self
            .settings
            .channel
            .and_then(|id| project.channel_index(id))
        else {
            return;
        };
        let has_notes = |index: &usize| {
            pattern
                .lane(project.channels[*index].id)
                .is_some_and(|lane| !lane.notes.is_empty())
        };
        let found = if delta < 0 {
            (0..current).rev().find(has_notes)
        } else {
            (current + 1..project.channels.len()).find(has_notes)
        };
        if let Some(index) = found {
            let id = project.channels[index].id;
            state.workspace.clone().update(cx, |workspace, cx| {
                workspace.set_selected_channels(smallvec::smallvec![id], cx)
            });
        }
    }

    pub(in crate::shared) fn translated(
        &self,
        items: &[Item],
        ticks: i128,
        rows: i64,
    ) -> Vec<Item> {
        let (first, end) = extent(items.iter().cloned());
        let highest = items.iter().map(|item| item.row()).min().unwrap_or(0);
        let lowest = items.iter().map(|item| item.row()).max().unwrap_or(0);
        let ticks = ticks.clamp(-i128::from(first.0), i128::from(u64::MAX - end.0));
        let rows = rows.clamp(
            -(highest as i64),
            self.model.row_count().saturating_sub(lowest + 1) as i64,
        );
        items
            .iter()
            .filter_map(|item| {
                let start = Tick((i128::from(item.start().0) + ticks) as u64);
                let row = (item.row() as i64 + rows) as usize;
                self.model
                    .move_row(item.clone().with_time(start, item.length()), row)
            })
            .collect()
    }

    fn nudge(&mut self, ticks: i64, rows: i64, cx: &mut Context<Self>) {
        let selected = self.selected();
        let moved = self.translated(&selected, i128::from(ticks), rows);
        let changed = moved
            .into_iter()
            .zip(selected)
            .filter_map(|(item, old)| (item != old).then_some(item))
            .collect();
        self.apply_items(MOVE, vec![(Change::Replace, changed)], cx);
    }

    fn paste_items(
        &mut self,
        items: Vec<Item>,
        at: Tick,
        label: &'static str,
        cx: &mut Context<Self>,
    ) {
        let (first, _) = extent(items.iter().cloned());
        let project = AppState::global(cx).project.read(cx).project();
        let items: Vec<_> = items
            .into_iter()
            .filter_map(|item| match item {
                Item::Clip { clip, .. } => {
                    let row = project.track_index(clip.track)?;
                    match clip.source {
                        studio_core::ClipSource::Pattern { pattern, .. } => {
                            project.pattern(pattern)?;
                        }
                        studio_core::ClipSource::Audio { channel, .. } => {
                            project.channel(channel)?;
                        }
                        studio_core::ClipSource::Automation { automation, .. } => {
                            project.automation(automation)?;
                        }
                    }
                    Some(Item::Clip { clip, row })
                }
                Item::Note(_) => Some(item),
            })
            .collect();
        let moved = self.translated(&items, i128::from(at.0) - i128::from(first.0), 0);
        self.apply_items(label, vec![(Change::Add, moved)], cx);
    }

    pub(in crate::shared) fn apply_items(
        &mut self,
        label: &'static str,
        changes: Vec<(Change, Vec<Item>)>,
        cx: &mut Context<Self>,
    ) {
        if changes.iter().all(|(_, items)| items.is_empty()) {
            return;
        }
        let state = AppState::global(cx);
        let project = state.project.clone();
        let kind = self.kind;
        let pattern = self.settings.pattern;
        let channel = self.settings.channel;
        let result = project.update(cx, |store, cx| {
            let mut added = Vec::new();
            let edits: Vec<_> = changes
                .into_iter()
                .filter(|(_, items)| !items.is_empty())
                .filter_map(|(change, items)| match kind {
                    Kind::PianoRoll => {
                        let channel = channel?;
                        let notes: Vec<_> = items
                            .into_iter()
                            .filter_map(|item| match item {
                                Item::Note(note) => Some(note),
                                _ => None,
                            })
                            .collect();
                        Some(match change {
                            Change::Add => Edit::AddNotes {
                                pattern,
                                channel,
                                notes: notes
                                    .into_iter()
                                    .map(|mut note| {
                                        note.id = store.allocate_note_id();
                                        added.push(note.id.0);
                                        note
                                    })
                                    .collect(),
                            },
                            Change::Remove => Edit::RemoveNotes {
                                pattern,
                                channel,
                                ids: notes.into_iter().map(|note| NoteId(note.id.0)).collect(),
                            },
                            Change::Replace => Edit::ReplaceNotes {
                                pattern,
                                channel,
                                notes,
                            },
                        })
                    }
                    Kind::Playlist => {
                        let clips: Vec<_> = items
                            .into_iter()
                            .filter_map(|item| match item {
                                Item::Clip { clip, .. } => Some(clip),
                                _ => None,
                            })
                            .collect();
                        Some(match change {
                            Change::Add => Edit::AddClips {
                                clips: clips
                                    .into_iter()
                                    .map(|mut clip| {
                                        clip.id = store.allocate_clip_id();
                                        added.push(clip.id.0);
                                        clip
                                    })
                                    .collect(),
                            },
                            Change::Remove => Edit::RemoveClips {
                                ids: clips.into_iter().map(|clip| ClipId(clip.id.0)).collect(),
                            },
                            Change::Replace => Edit::ReplaceClips { clips },
                        })
                    }
                })
                .collect();
            apply_batch(store, label, edits, cx).then_some(added)
        });
        if let Some(added) = result
            && !added.is_empty()
        {
            self.selection = added.into_iter().collect();
        }
    }
}

/// `percent` as a share of one.
fn share(percent: u8) -> f32 {
    f32::from(percent) / PERCENT as f32
}

/// Signed `percent` as a share of one.
fn signed_share(percent: i8) -> f32 {
    f32::from(percent) / PERCENT as f32
}

fn extent(items: impl Iterator<Item = Item>) -> (Tick, Tick) {
    items.fold((Tick(u64::MAX), Tick::ZERO), |(start, end), item| {
        (start.min(item.start()), end.max(item.end()))
    })
}
