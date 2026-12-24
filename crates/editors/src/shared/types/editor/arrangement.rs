//! Playlist arrangement tools: the clip, track and marker menus, make
//! unique, time markers, the ruler time selection and slip editing.

use std::borrow::Cow;

use gpui::component::menu::{PopupMenu, PopupMenuItem};
use gpui::{
    AnyElement, Bounds, Context, DismissEvent, Focusable as _, IntoElement as _,
    ParentElement as _, Pixels, Point, WeakEntity, Window, anchored, deferred, px, size,
};
use studio_core::time::{frames_per_tick, ticks_per_bar};
use studio_core::{
    ChannelKind, ChopGrid, ClipId, ClipSource, Edit, EditLabel, LoopRegion, MarkerAction,
    MarkerField, MarkerId, PlaylistTrackField, PlaylistTrackId, SnapRound, Tick, TimeMarker,
    TimeSignature, TrackMode, labels,
};
use studio_state::{AppState, audio_length};

use super::{Editor, audio_menu, edits::apply_batch};
use crate::playlist::config::*;
use crate::playlist::{OpenMenu, PlaceSource, PlaylistCommand};
use crate::shared::types::{Change, Gesture, Item, Kind, Mode, Target, pattern_length};

/// What a clip plays, without the offset, so clips can be matched by source.
fn same_source(a: ClipSource, b: ClipSource) -> bool {
    match (a, b) {
        (ClipSource::Pattern { pattern: x, .. }, ClipSource::Pattern { pattern: y, .. }) => x == y,
        (ClipSource::Audio { channel: x, .. }, ClipSource::Audio { channel: y, .. }) => x == y,
        (
            ClipSource::Automation { automation: x, .. },
            ClipSource::Automation { automation: y, .. },
        ) => x == y,
        _ => false,
    }
}

impl Editor {
    pub(crate) fn playlist_command(
        &mut self,
        command: PlaylistCommand,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.kind != Kind::Playlist {
            return;
        }
        match command {
            PlaylistCommand::MakeUnique => {
                let clips = self.selected_clip_ids();
                self.make_unique(clips, cx);
            }
            PlaylistCommand::AddMarker => {
                let at = self.current_playhead(cx);
                self.add_marker(at, cx);
            }
            PlaylistCommand::TogglePicker => {
                self.arrangement.picker_open = !self.arrangement.picker_open;
            }
        }
        self.redraw(cx);
    }

    fn selected_clip_ids(&self) -> Vec<ClipId> {
        self.selected()
            .into_iter()
            .filter_map(|item| match item {
                Item::Clip { clip, .. } => Some(clip.id),
                Item::Note(_) => None,
            })
            .collect()
    }

    /// FL Studio's "Make unique" on `clips`, as one undo step.
    pub(in crate::shared) fn make_unique(&mut self, clips: Vec<ClipId>, cx: &mut Context<Self>) {
        if clips.is_empty() {
            return;
        }
        let project = AppState::global(cx).project.clone();
        let result = project.update(cx, |store, cx| {
            store.apply_with(
                |project| {
                    let edits = studio_core::make_unique(project, &clips)?;
                    let label = EditLabel(Cow::Borrowed(labels::MAKE_UNIQUE));
                    let inverse = studio_core::apply(
                        project,
                        Edit::Batch {
                            label: label.clone(),
                            edits,
                        },
                    )?;
                    Ok::<_, studio_core::EditError>(((), Some((label, inverse))))
                },
                cx,
            )
        });
        if let Err(error) = result {
            tracing::warn!(%error, "make unique failed");
        }
    }

    /// FL Studio's clip menu "Chop": the clip, or the selection when it
    /// holds the clip, cut on every `grid` line, as one undo step. Audio
    /// offsets count frames of the loaded sample.
    pub(in crate::shared) fn chop(&mut self, clip: ClipId, grid: ChopGrid, cx: &mut Context<Self>) {
        let mut clips = self.selected_clip_ids();
        if !clips.contains(&clip) {
            clips = vec![clip];
        }
        let state = AppState::global(cx);
        let project = state.project.read(cx).project();
        let tempo = project.tempo;
        let rates: Vec<(ClipId, f64)> = clips
            .iter()
            .filter_map(|id| {
                let clip = project.clip(*id)?;
                let ClipSource::Audio { channel, .. } = clip.source else {
                    return Some((*id, 1.0));
                };
                let ChannelKind::AudioClip { sample } = project.channel(channel)?.kind else {
                    return None;
                };
                let buffer = state.samples.read(cx).buffer(sample)?;
                (buffer.sample_rate > 0).then(|| (*id, frames_per_tick(buffer.sample_rate, tempo)))
            })
            .collect();
        let store = state.project.clone();
        let result = store.update(cx, |store, cx| {
            store.apply_with(
                |project| {
                    let every = grid.ticks(project.time_signature);
                    let (mut replaced, mut added) = (Vec::new(), Vec::new());
                    for (id, rate) in &rates {
                        let clip = *project
                            .clip(*id)
                            .ok_or(studio_core::EditError::ClipNotFound(*id))?;
                        let mut pieces =
                            studio_core::chop_clip(clip, every, *rate, tempo).into_iter();
                        replaced.extend(pieces.next());
                        for mut piece in pieces {
                            piece.id = project.allocate_clip_id();
                            added.push(piece);
                        }
                    }
                    if added.is_empty() {
                        return Ok(((), None));
                    }
                    let label = EditLabel(Cow::Borrowed(CHOP_ITEM));
                    let edits = vec![
                        Edit::ReplaceClips { clips: replaced },
                        Edit::AddClips { clips: added },
                    ];
                    let inverse = studio_core::apply(
                        project,
                        Edit::Batch {
                            label: label.clone(),
                            edits,
                        },
                    )?;
                    Ok::<_, studio_core::EditError>(((), Some((label, inverse))))
                },
                cx,
            )
        });
        if let Err(error) = result {
            tracing::warn!(%error, "chop failed");
        }
    }

    /// FL Studio's clip menu "Preview": an audio clip auditions the part of
    /// its sample it plays, a pattern clip loops its pattern from the
    /// clip's offset in pattern mode. Stop ends either.
    pub(in crate::shared) fn preview_clip(clip: studio_core::Clip, cx: &mut gpui::App) {
        let state = AppState::global(cx);
        let (samples, workspace, engine) = (
            state.samples.clone(),
            state.workspace.clone(),
            state.engine.clone(),
        );
        let project = state.project.read(cx).project();
        let (tempo, signature) = (project.tempo, project.time_signature);
        match clip.source {
            ClipSource::Audio {
                channel,
                offset_frames,
                audio,
            } => {
                let Some(&ChannelKind::AudioClip { sample }) =
                    project.channel(channel).map(|channel| &channel.kind)
                else {
                    return;
                };
                let Some(buffer) = samples.read(cx).buffer(sample) else {
                    return;
                };
                let scale = frames_per_tick(buffer.sample_rate, tempo);
                let frames =
                    studio_core::stretched_frames(clip.length, scale, audio.time_ratio(tempo));
                let start = usize::try_from(offset_frames).unwrap_or(usize::MAX);
                samples.update(cx, |samples, cx| {
                    samples.preview_range(sample, start, frames.round() as usize, cx)
                });
            }
            ClipSource::Pattern { pattern, offset } => {
                let Some(found) = project.pattern(pattern) else {
                    return;
                };
                let length = pattern_length(found, signature).0.max(1);
                let at = Tick(offset.0 % length);
                workspace.update(cx, |workspace, cx| {
                    workspace.set_current_pattern(pattern, cx);
                    workspace.set_play_mode(studio_core::PlayMode::Pattern, cx);
                });
                engine.update(cx, |engine, cx| {
                    engine.send(studio_core::EngineCommand::Stop);
                    engine.send(studio_core::EngineCommand::SetPosition(at));
                    engine.play(cx);
                });
            }
            ClipSource::Automation { .. } => {}
        }
    }

    /// FL Studio's consolidate: the clip, or the selection when it holds
    /// the clip, rendered to one audio clip by the app.
    fn consolidate(&mut self, clip: ClipId, cx: &mut Context<Self>) {
        let mut clips = self.selected_clip_ids();
        if !clips.contains(&clip) {
            clips = vec![clip];
        }
        studio_state::actions::request_consolidate(clips, cx);
    }

    /// Adds a numbered time marker at `at`.
    pub(in crate::shared) fn add_marker(&mut self, at: Tick, cx: &mut Context<Self>) {
        let project = AppState::global(cx).project.clone();
        project.update(cx, |store, cx| {
            let result = store.apply_with(
                |project| {
                    let (_, edit) = studio_core::new_marker(project, at, None);
                    let inverse = studio_core::apply(project, edit)?;
                    let label = EditLabel(Cow::Borrowed(ADD_MARKER));
                    Ok::<_, studio_core::EditError>(((), Some((label, inverse))))
                },
                cx,
            );
            if let Err(error) = result {
                tracing::warn!(%error, "add marker failed");
            }
        });
    }

    fn apply_project(&self, label: &'static str, edits: Vec<Edit>, cx: &mut Context<Self>) {
        let project = AppState::global(cx).project.clone();
        project.update(cx, |store, cx| {
            apply_batch(store, label, edits, cx);
        });
    }

    /// Sets or clears the playlist time selection.
    pub(in crate::shared) fn set_loop_region(
        &mut self,
        region: Option<LoopRegion>,
        cx: &mut Context<Self>,
    ) {
        let current = AppState::global(cx)
            .project
            .read(cx)
            .project()
            .playlist
            .loop_region;
        if current != region {
            self.apply_project(TIME_SELECTION, vec![Edit::SetLoopRegion { region }], cx);
        }
    }

    /// The time selection from `marker` to the next marker, or to the end of
    /// the song when it is the last one.
    pub(in crate::shared) fn loop_to_next_marker(
        &mut self,
        marker: MarkerId,
        cx: &mut Context<Self>,
    ) {
        let project = AppState::global(cx).project.read(cx).project();
        let markers = &project.playlist.markers;
        let Some(index) = markers.iter().position(|m| m.id == marker) else {
            return;
        };
        let start = markers[index].at;
        let song_end = project
            .playlist
            .clips
            .iter()
            .map(|clip| clip.start.saturating_add(clip.length))
            .max()
            .unwrap_or(Tick::ZERO);
        let end = markers[index + 1..]
            .iter()
            .map(|m| m.at)
            .find(|at| *at > start)
            .unwrap_or(song_end);
        let region = LoopRegion::between(start, end).filter(|region| region.start == start);
        if region.is_some() {
            self.set_loop_region(region, cx);
        }
    }

    pub(in crate::shared) fn insert_track(&mut self, index: usize, cx: &mut Context<Self>) {
        let project = AppState::global(cx).project.clone();
        project.update(cx, |store, cx| {
            let result = store.apply_with(
                |project| {
                    let (_, edit) = studio_core::insert_playlist_track(project, index, None)?;
                    let inverse = studio_core::apply(project, edit)?;
                    let label = EditLabel(Cow::Borrowed(INSERT_TRACK));
                    Ok::<_, studio_core::EditError>(((), Some((label, inverse))))
                },
                cx,
            );
            if let Err(error) = result {
                tracing::warn!(%error, "insert track failed");
            }
        });
    }

    /// Inserts a copy of a track below it, with copies of its clips.
    pub(in crate::shared) fn clone_track(&mut self, id: PlaylistTrackId, cx: &mut Context<Self>) {
        let project = AppState::global(cx).project.clone();
        project.update(cx, |store, cx| {
            let result = store.apply_with(
                |project| {
                    let (_, edits) = studio_core::clone_playlist_track(project, id)?;
                    let label = EditLabel(Cow::Borrowed(CLONE_TRACK));
                    let inverse = studio_core::apply(
                        project,
                        Edit::Batch {
                            label: label.clone(),
                            edits,
                        },
                    )?;
                    Ok::<_, studio_core::EditError>(((), Some((label, inverse))))
                },
                cx,
            );
            if let Err(error) = result {
                tracing::warn!(%error, "clone track failed");
            }
        });
    }

    pub(in crate::shared) fn delete_track(&mut self, id: PlaylistTrackId, cx: &mut Context<Self>) {
        self.apply_project(DELETE_TRACK, vec![Edit::RemovePlaylistTrack { id }], cx);
    }

    pub(in crate::shared) fn set_track_mode(
        &mut self,
        id: PlaylistTrackId,
        mode: TrackMode,
        cx: &mut Context<Self>,
    ) {
        let field = PlaylistTrackField::Mode(mode);
        self.apply_project(TRACK_MODE, vec![Edit::SetPlaylistTrack { id, field }], cx);
    }

    /// Sets one setting of track `id` as its own undo step.
    pub(in crate::shared) fn set_track_field(
        &mut self,
        label: &'static str,
        id: PlaylistTrackId,
        field: PlaylistTrackField,
        cx: &mut Context<Self>,
    ) {
        self.apply_project(label, vec![Edit::SetPlaylistTrack { id, field }], cx);
    }

    /// FL Studio's "Group with above track", toggled.
    pub(in crate::shared) fn toggle_track_group(
        &mut self,
        id: PlaylistTrackId,
        cx: &mut Context<Self>,
    ) {
        let project = AppState::global(cx).project.read(cx).project();
        if let Some(track) = project.track(id) {
            let field = PlaylistTrackField::Grouped(!track.grouped);
            self.set_track_field(GROUP_TRACK, id, field, cx);
        }
    }

    /// FL Studio's "Auto name": names and colors track `id` after its first
    /// clip.
    pub(in crate::shared) fn auto_name_track(
        &mut self,
        id: PlaylistTrackId,
        cx: &mut Context<Self>,
    ) {
        let project = AppState::global(cx).project.read(cx).project();
        match studio_core::auto_name_playlist_track(project, id) {
            Ok(edits) => self.apply_project(AUTO_NAME_TRACK, edits, cx),
            Err(error) => tracing::warn!(%error, "auto name failed"),
        }
    }

    /// Selects every clip that plays the same source as `item`.
    pub(in crate::shared) fn select_similar(&mut self, item: Item) {
        let Item::Clip { clip, .. } = item else {
            return;
        };
        self.selection = self
            .model
            .items
            .iter()
            .filter(|other| {
                matches!(other, Item::Clip { clip: other, .. } if same_source(other.source, clip.source))
            })
            .map(|other| other.id())
            .collect();
    }

    /// Points `item` at another source of the same kind, keeping the offset.
    pub(in crate::shared) fn set_clip_source(
        &mut self,
        item: Item,
        source: ClipSource,
        cx: &mut Context<Self>,
    ) {
        let Item::Clip { mut clip, row } = item else {
            return;
        };
        clip.source = match (clip.source, source) {
            (ClipSource::Pattern { offset, .. }, ClipSource::Pattern { pattern, .. }) => {
                ClipSource::Pattern { pattern, offset }
            }
            (
                ClipSource::Audio {
                    offset_frames,
                    audio,
                    ..
                },
                ClipSource::Audio { channel, .. },
            ) => ClipSource::Audio {
                channel,
                offset_frames,
                audio,
            },
            (ClipSource::Automation { offset, .. }, ClipSource::Automation { automation, .. }) => {
                ClipSource::Automation { automation, offset }
            }
            _ => return,
        };
        self.apply_items(
            SET_SOURCE,
            vec![(Change::Replace, vec![Item::Clip { clip, row }])],
            cx,
        );
    }

    /// The audio clip fade handle under `position`, if any.
    pub(in crate::shared) fn fade_hit(
        &self,
        item: &Item,
        position: Point<Pixels>,
    ) -> Option<crate::playlist::fades::FadeEdge> {
        let Item::Clip { clip, .. } = item else {
            return None;
        };
        if self.kind != Kind::Playlist {
            return None;
        }
        let bounds = self
            .model
            .item_bounds(item, self.layout.get(), self.viewport);
        crate::playlist::fades::hit(clip, bounds, position)
    }

    /// Whether `position` grabs the gain handle of the audio clip `item`.
    pub(in crate::shared) fn gain_hit(&self, item: &Item, position: Point<Pixels>) -> bool {
        let Item::Clip { clip, .. } = item else {
            return false;
        };
        let bounds = self
            .model
            .item_bounds(item, self.layout.get(), self.viewport);
        self.kind == Kind::Playlist && crate::playlist::gain::hit(clip, bounds, position)
    }

    /// The channel of the audio clip whose title bar is under `position`.
    pub(in crate::shared) fn title_bar_channel(
        &self,
        item: &Item,
        position: Point<Pixels>,
    ) -> Option<studio_core::ChannelId> {
        let Item::Clip {
            clip:
                studio_core::Clip {
                    source: ClipSource::Audio { channel, .. },
                    ..
                },
            ..
        } = item
        else {
            return None;
        };
        let bounds = self
            .model
            .item_bounds(item, self.layout.get(), self.viewport);
        (self.kind == Kind::Playlist && position.y < bounds.top() + px(CAPTION_HEIGHT))
            .then_some(*channel)
    }

    /// Whether `position` lands on the type icon in `item`'s caption, which
    /// opens the clip menu.
    pub(in crate::shared) fn clip_menu_hit(&self, item: &Item, position: Point<Pixels>) -> bool {
        if self.kind != Kind::Playlist {
            return false;
        }
        let bounds = self
            .model
            .item_bounds(item, self.layout.get(), self.viewport);
        let icon = Bounds::new(bounds.origin, size(px(CLIP_ICON_ZONE), px(CAPTION_HEIGHT)));
        bounds.size.width >= px(CLIP_MENU_MIN_WIDTH) && icon.contains(&position)
    }

    /// The time marker whose flag or name is under `position` in the marker
    /// lane, or the nearest one within `MARKER_HIT` pixels.
    pub(in crate::shared) fn marker_at(
        &self,
        position: Point<Pixels>,
        cx: &gpui::App,
    ) -> Option<TimeMarker> {
        let lane = self.layout.get().marker_lane();
        if position.y < lane.top() || position.y >= lane.bottom() {
            return None;
        }
        let markers = &AppState::global(cx)
            .project
            .read(cx)
            .project()
            .playlist
            .markers;
        self.marker_cells(markers)
            .map(|(marker, cell)| {
                let beside = (cell.left() - position.x).max(position.x - cell.right());
                (marker, f32::from(beside).max(0.0))
            })
            .filter(|(_, distance)| *distance <= MARKER_HIT)
            .min_by(|(_, a), (_, b)| a.total_cmp(b))
            .map(|(marker, _)| marker.clone())
    }

    /// The selection while Ctrl+dragging the ruler from `anchor`.
    pub(in crate::shared) fn ruler_selection(
        &self,
        anchor: Tick,
        position: Point<Pixels>,
        bypass: bool,
    ) -> Option<LoopRegion> {
        LoopRegion::between(anchor, self.snapped(position, bypass, SnapRound::Nearest))
    }

    /// `item` with its content slid by the drag from `origin` to `position`.
    /// The offset never goes below zero.
    pub(in crate::shared) fn slipped(
        &self,
        item: &Item,
        origin: Point<Pixels>,
        position: Point<Pixels>,
        cx: &gpui::App,
    ) -> Item {
        let Item::Clip { mut clip, row } = *item else {
            return item.clone();
        };
        let grid = self.layout.get().grid();
        let from = self.viewport.at_x(f32::from(origin.x - grid.left()));
        let to = self.viewport.at_x(f32::from(position.x - grid.left()));
        let delta = i128::from(to.0) - i128::from(from.0);
        let slide = |offset: u64, scale: f64| -> u64 {
            let moved = offset as f64 - delta as f64 * scale;
            moved.max(0.0).round() as u64
        };
        clip.source = match clip.source {
            ClipSource::Pattern { pattern, offset } => ClipSource::Pattern {
                pattern,
                offset: Tick(slide(offset.0, 1.0)),
            },
            ClipSource::Automation { automation, offset } => ClipSource::Automation {
                automation,
                offset: Tick(slide(offset.0, 1.0)),
            },
            ClipSource::Audio {
                channel,
                offset_frames,
                audio,
            } => {
                let state = AppState::global(cx);
                let tempo = state.project.read(cx).project().tempo;
                let scale = frames_per_tick(state.engine.read(cx).sample_rate(), tempo)
                    / audio.time_ratio(tempo);
                ClipSource::Audio {
                    channel,
                    offset_frames: slide(offset_frames, scale),
                    audio,
                }
            }
        };
        Item::Clip { clip, row }
    }

    /// Shows `build`'s menu at `at` until it is dismissed.
    fn open_menu(
        &mut self,
        at: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
        build: impl FnOnce(PopupMenu, &mut Window, &mut Context<PopupMenu>) -> PopupMenu,
    ) {
        let view = PopupMenu::build(window, cx, build);
        let dismiss = cx.subscribe_in(&view, window, |editor, _, _: &DismissEvent, window, cx| {
            editor.arrangement.menu = None;
            editor.focus.focus(window, cx);
            cx.notify();
        });
        view.focus_handle(cx).focus(window, cx);
        self.arrangement.menu = Some(OpenMenu {
            at,
            view,
            _dismiss: dismiss,
        });
        cx.notify();
    }

    /// The open canvas menu, drawn above everything else.
    pub(in crate::shared) fn render_menu(&self) -> Option<AnyElement> {
        let menu = self.arrangement.menu.as_ref()?;
        Some(
            deferred(
                anchored()
                    .position(menu.at)
                    .snap_to_window_with_margin(px(CLIP_MENU_MARGIN))
                    .child(menu.view.clone()),
            )
            .with_priority(CLIP_MENU_PRIORITY)
            .into_any_element(),
        )
    }

    /// FL Studio's clip menu: edit, select source, rename, make unique,
    /// select all similar and delete.
    pub(in crate::shared) fn open_clip_menu(
        &mut self,
        item: Item,
        at: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Item::Clip { clip, .. } = item else {
            return;
        };
        let editor = cx.entity().downgrade();
        let project = AppState::global(cx).project.read(cx).project();
        let sources: Vec<(ClipSource, String)> = match clip.source {
            ClipSource::Pattern { offset, .. } => project
                .patterns
                .iter()
                .map(|p| {
                    (
                        ClipSource::Pattern {
                            pattern: p.id,
                            offset,
                        },
                        p.name.clone(),
                    )
                })
                .collect(),
            ClipSource::Audio { offset_frames, .. } => project
                .channels
                .iter()
                .filter(|c| matches!(c.kind, studio_core::ChannelKind::AudioClip { .. }))
                .map(|c| {
                    let source = ClipSource::Audio {
                        channel: c.id,
                        offset_frames,
                        audio: Default::default(),
                    };
                    (source, c.name.clone())
                })
                .collect(),
            ClipSource::Automation { offset, .. } => project
                .automation
                .iter()
                .map(|a| {
                    let source = ClipSource::Automation {
                        automation: a.id,
                        offset,
                    };
                    (source, a.name.clone())
                })
                .collect(),
        };
        let edit_label = match clip.source {
            ClipSource::Pattern { .. } => EDIT_PATTERN_ITEM,
            _ => EDIT_CLIP_ITEM,
        };
        self.open_menu(at, window, cx, move |menu, window, cx| {
            let on = |editor: &WeakEntity<Editor>,
                      run: fn(
                &mut Editor,
                Item,
                Point<Pixels>,
                &mut Window,
                &mut Context<Editor>,
            )| {
                let (editor, item) = (editor.clone(), item.clone());
                move |_: &gpui::ClickEvent, window: &mut Window, cx: &mut gpui::App| {
                    let _ =
                        editor.update(cx, |editor, cx| run(editor, item.clone(), at, window, cx));
                }
            };
            let source_editor = editor.clone();
            let source_item = item.clone();
            let chop_editor = editor.clone();
            let chop_clip = ClipId(item.id());
            let menu = if matches!(clip.source, ClipSource::Automation { .. }) {
                menu
            } else {
                menu.item(
                    PopupMenuItem::new(PREVIEW_ITEM)
                        .on_click(move |_, _, cx| Editor::preview_clip(clip, cx)),
                )
            };
            let menu = menu
                .item(
                    PopupMenuItem::new(edit_label)
                        .on_click(on(&editor, |editor, item, at, window, cx| {
                            editor.edit_clip(item, at, window, cx)
                        })),
                )
                .submenu(SELECT_SOURCE, window, cx, move |menu, _, _| {
                    sources.iter().cloned().fold(menu, |menu, (source, name)| {
                        let (editor, item) = (source_editor.clone(), source_item.clone());
                        menu.item(
                            PopupMenuItem::new(name)
                                .checked(same_source(source, clip.source))
                                .on_click(move |_, _, cx| {
                                    let _ = editor.update(cx, |editor, cx| {
                                        editor.set_clip_source(item.clone(), source, cx)
                                    });
                                }),
                        )
                    })
                });
            let menu = match clip.source {
                ClipSource::Audio { channel, .. } => {
                    let menu = menu.item(PopupMenuItem::new(CHANNEL_SETTINGS_ITEM).on_click(
                        move |_, _, cx| {
                            let workspace = AppState::global(cx).workspace.clone();
                            workspace.update(cx, |workspace, cx| {
                                workspace.open_channel_settings(channel, cx)
                            });
                        },
                    ));
                    audio_menu::submenus(menu, &editor, item.clone(), window, cx)
                }
                _ => menu,
            };
            menu.item(
                PopupMenuItem::new(RENAME_CLIP_ITEM)
                    .on_click(on(&editor, |editor, item, at, window, cx| {
                        editor.open_properties(item, at, window, cx)
                    })),
            )
            .item(
                PopupMenuItem::new(MAKE_UNIQUE).on_click(on(&editor, |editor, item, _, _, cx| {
                    editor.make_unique(vec![ClipId(item.id())], cx)
                })),
            )
            .submenu(CHOP_ITEM, window, cx, move |menu, _, _| {
                CHOP_GRIDS.iter().fold(menu, |menu, (grid, name)| {
                    let (editor, grid) = (chop_editor.clone(), *grid);
                    menu.item(PopupMenuItem::new(*name).on_click(move |_, _, cx| {
                        let _ = editor.update(cx, |editor, cx| editor.chop(chop_clip, grid, cx));
                    }))
                })
            })
            .item(
                PopupMenuItem::new(CONSOLIDATE_ITEM)
                    .on_click(on(&editor, |editor, item, _, _, cx| {
                        editor.consolidate(ClipId(item.id()), cx)
                    })),
            )
            .item(PopupMenuItem::new(SELECT_SIMILAR_ITEM).on_click(on(
                &editor,
                |editor, item, _, _, cx| {
                    editor.select_similar(item);
                    editor.redraw(cx);
                },
            )))
            .separator()
            .item(PopupMenuItem::new(DELETE_ITEM).on_click(on(
                &editor,
                |editor, item, _, _, cx| {
                    editor.apply_items(
                        crate::shared::config::DELETE,
                        vec![(Change::Remove, vec![item])],
                        cx,
                    )
                },
            )))
        });
    }

    /// The clip menu's edit entry: a pattern opens in its editor, an
    /// automation clip in the envelope editor, audio in its properties.
    fn edit_clip(
        &mut self,
        item: Item,
        at: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match item {
            Item::Clip {
                clip:
                    studio_core::Clip {
                        source: ClipSource::Pattern { pattern, .. },
                        ..
                    },
                ..
            } => Self::edit_pattern(pattern, false, None, cx),
            _ => self.open_properties(item, at, window, cx),
        }
    }

    /// FL Studio's track header menu: rename and color, track mode, insert,
    /// clone and delete.
    pub(in crate::shared) fn open_track_menu(
        &mut self,
        row: usize,
        at: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let project = AppState::global(cx).project.read(cx).project();
        let Some(track) = project.playlist.tracks.get(row) else {
            return;
        };
        let (id, mode, grouped, current_icon) = (track.id, track.mode, track.grouped, track.icon);
        let editor = cx.entity().downgrade();
        self.selected_row = row;
        self.open_menu(at, window, cx, move |menu, window, cx| {
            let run = |editor: &WeakEntity<Editor>,
                       action: fn(
                &mut Editor,
                PlaylistTrackId,
                usize,
                &mut Window,
                &mut Context<Editor>,
            )| {
                let editor = editor.clone();
                move |_: &gpui::ClickEvent, window: &mut Window, cx: &mut gpui::App| {
                    let _ = editor.update(cx, |editor, cx| action(editor, id, row, window, cx));
                }
            };
            let mode_editor = editor.clone();
            menu.item(
                PopupMenuItem::new(RENAME_TRACK_ITEM).on_click(move |_, window, cx| {
                    let _ = editor.update(cx, |editor, cx| {
                        editor.open_target(Target::Track(id), at, window, cx)
                    });
                }),
            )
            .submenu(TRACK_MODE_SUBMENU, window, cx, {
                let mode_editor = mode_editor.clone();
                move |menu, _, _| {
                    TRACK_MODES.into_iter().fold(menu, |menu, (choice, label)| {
                        let editor = mode_editor.clone();
                        menu.item(PopupMenuItem::new(label).checked(choice == mode).on_click(
                            move |_, _, cx| {
                                let _ = editor
                                    .update(cx, |editor, cx| editor.set_track_mode(id, choice, cx));
                            },
                        ))
                    })
                }
            })
            .submenu(TRACK_ICON_SUBMENU, window, cx, {
                let icon_editor = mode_editor.clone();
                move |menu, _, _| {
                    studio_ui::CHANNEL_ICON_CHOICES
                        .into_iter()
                        .fold(menu, |menu, (label, icon)| {
                            let editor = icon_editor.clone();
                            menu.item(
                                PopupMenuItem::new(label)
                                    .checked(icon == current_icon)
                                    .on_click(move |_, _, cx| {
                                        let _ = editor.update(cx, |editor, cx| {
                                            let field = PlaylistTrackField::Icon(icon);
                                            editor.set_track_field(TRACK_ICON, id, field, cx)
                                        });
                                    }),
                            )
                        })
                }
            })
            .item(
                PopupMenuItem::new(AUTO_NAME_TRACK_ITEM)
                    .on_click(run(&mode_editor, |editor, id, _, _, cx| {
                        editor.auto_name_track(id, cx)
                    })),
            )
            .item(
                PopupMenuItem::new(GROUP_TRACK_ITEM)
                    .checked(grouped)
                    .disabled(row == 0)
                    .on_click(run(&mode_editor, |editor, id, _, _, cx| {
                        editor.toggle_track_group(id, cx)
                    })),
            )
            .separator()
            .item(
                PopupMenuItem::new(INSERT_TRACK_ITEM)
                    .on_click(run(&mode_editor, |editor, _, row, _, cx| {
                        editor.insert_track(row, cx)
                    })),
            )
            .item(
                PopupMenuItem::new(CLONE_TRACK_ITEM)
                    .on_click(run(&mode_editor, |editor, id, _, _, cx| {
                        editor.clone_track(id, cx)
                    })),
            )
            .item(
                PopupMenuItem::new(DELETE_TRACK_ITEM)
                    .on_click(run(&mode_editor, |editor, id, _, _, cx| {
                        editor.delete_track(id, cx)
                    })),
            )
        });
    }

    /// The time marker menu: rename, loop to the next marker, the skip and
    /// pause actions, delete.
    pub(in crate::shared) fn open_marker_menu(
        &mut self,
        marker: MarkerId,
        at: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let editor = cx.entity().downgrade();
        let found = AppState::global(cx)
            .project
            .read(cx)
            .project()
            .playlist
            .markers
            .iter()
            .find(|m| m.id == marker)
            .map(|m| (m.action, m.signature));
        let (current, signature) = found.unwrap_or((MarkerAction::None, None));
        self.open_menu(at, window, cx, move |menu, window, cx| {
            let (rename, looped, delete) = (editor.clone(), editor.clone(), editor.clone());
            let signatures = editor.clone();
            let menu = menu
                .item(
                    PopupMenuItem::new(RENAME_MARKER_ITEM).on_click(move |_, window, cx| {
                        let _ = rename.update(cx, |editor, cx| {
                            editor.open_target(Target::Marker(marker), at, window, cx)
                        });
                    }),
                )
                .item(
                    PopupMenuItem::new(LOOP_MARKER_ITEM).on_click(move |_, _, cx| {
                        let _ =
                            looped.update(cx, |editor, cx| editor.loop_to_next_marker(marker, cx));
                    }),
                )
                .separator();
            MARKER_ACTION_ITEMS
                .into_iter()
                .fold(menu, |menu, (label, action)| {
                    let editor = editor.clone();
                    // Choosing the checked action again turns it off.
                    let next = if current == action {
                        MarkerAction::None
                    } else {
                        action
                    };
                    menu.item(
                        PopupMenuItem::new(label)
                            .checked(current == action)
                            .on_click(move |_, _, cx| {
                                let _ = editor.update(cx, |editor, cx| {
                                    let edit = Edit::SetMarker {
                                        id: marker,
                                        field: MarkerField::Action(next),
                                    };
                                    editor.apply_project(MARKER_ACTION, vec![edit], cx)
                                });
                            }),
                    )
                })
                .submenu(MARKER_SIGNATURE_SUBMENU, window, cx, move |menu, _, _| {
                    let entry = |label: String, value: Option<TimeSignature>| {
                        let editor = signatures.clone();
                        PopupMenuItem::new(label)
                            .checked(signature == value)
                            .on_click(move |_, _, cx| {
                                let _ = editor.update(cx, |editor, cx| {
                                    let edit = Edit::SetMarker {
                                        id: marker,
                                        field: MarkerField::Signature(value),
                                    };
                                    editor.apply_project(MARKER_SIGNATURE, vec![edit], cx)
                                });
                            })
                    };
                    let menu = menu.item(entry(MARKER_NO_SIGNATURE_ITEM.to_owned(), None));
                    MARKER_SIGNATURES
                        .into_iter()
                        .fold(menu, |menu, (numerator, denominator)| {
                            let value = TimeSignature {
                                numerator,
                                denominator,
                            };
                            menu.item(entry(format!("{numerator}/{denominator}"), Some(value)))
                        })
                })
                .separator()
                .item(PopupMenuItem::new(DELETE_ITEM).on_click(move |_, _, cx| {
                    let _ = delete.update(cx, |editor, cx| {
                        editor.apply_project(
                            DELETE_MARKER,
                            vec![Edit::RemoveMarker { id: marker }],
                            cx,
                        )
                    });
                }))
        });
    }
}

impl Editor {
    /// Length and source of a clip placed by Draw or Paint, from the
    /// picker's choice. `None` when the chosen source is gone.
    pub(in crate::shared) fn place_source(&self, cx: &gpui::App) -> Option<(Tick, ClipSource)> {
        let state = AppState::global(cx);
        let project = state.project.read(cx).project();
        match self.arrangement.place {
            PlaceSource::Pattern => {
                let pattern = project.pattern(self.settings.pattern)?;
                Some((
                    pattern_length(pattern, project.time_signature),
                    ClipSource::Pattern {
                        pattern: pattern.id,
                        offset: Tick::ZERO,
                    },
                ))
            }
            PlaceSource::Audio(channel) => {
                let ChannelKind::AudioClip { sample } = project.channel(channel)?.kind else {
                    return None;
                };
                let buffer = state.samples.read(cx).buffer(sample)?;
                if buffer.sample_rate == 0 || buffer.frames == 0 {
                    return None;
                }
                let length = audio_length(
                    buffer.frames,
                    frames_per_tick(buffer.sample_rate, project.tempo),
                );
                Some((
                    length,
                    ClipSource::Audio {
                        channel,
                        offset_frames: 0,
                        audio: Default::default(),
                    },
                ))
            }
            PlaceSource::Automation(automation) => {
                let envelope = project.automation.iter().find(|a| a.id == automation)?;
                let last = envelope
                    .points
                    .last()
                    .map_or(Tick::ZERO, |point| point.time);
                Some((
                    last.max(ticks_per_bar(project.time_signature)),
                    ClipSource::Automation {
                        automation,
                        offset: Tick::ZERO,
                    },
                ))
            }
        }
    }

    /// Clicks on the ruler or the marker lane the playlist handles itself: a
    /// marker's menu in the lane, and on both Ctrl+drag for the time selection and a double-click to clear it. Returns
    /// whether the press was used.
    pub(in crate::shared) fn press_ruler(
        &mut self,
        event: &gpui::MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.kind != Kind::Playlist {
            return false;
        }
        let position = event.position;
        match event.button {
            gpui::MouseButton::Right => {
                if let Some(marker) = self.marker_at(position, cx) {
                    self.open_marker_menu(marker.id, position, window, cx);
                }
                true
            }
            gpui::MouseButton::Left if event.modifiers.secondary(cx) => {
                let anchor = self.snapped(position, event.modifiers.alt, SnapRound::Nearest);
                self.gesture = Some(Gesture {
                    button: event.button,
                    origin: position,
                    last: position,
                    mode: Mode::RulerSelect { anchor },
                });
                self.redraw(cx);
                true
            }
            gpui::MouseButton::Left if event.click_count >= 2 => {
                self.set_loop_region(None, cx);
                self.redraw(cx);
                true
            }
            _ => false,
        }
    }
}

impl Editor {
    /// Picks what Draw and Paint place, from the clip picker.
    pub(crate) fn set_place(&mut self, place: PlaceSource, cx: &mut Context<Self>) {
        self.arrangement.place = place;
        cx.notify();
    }
}
