//! gpui tests for the playlist arrangement tools: clip, track and marker
//! menus, make unique, time markers, the ruler time selection, slip, the
//! clip picker and "Edit patterns in".

use gpui::{
    Entity, Modifiers, MouseButton, MouseDownEvent, Pixels, Point, TestAppContext,
    VisualTestContext, point, px,
};
use studio_core::{
    Automation, AutomationPoint, AutomationTarget, ChannelAutomation, Clip, ClipSource, CurveShape,
    Edit, LoopRegion, PanelKind, Tick, TrackMode,
};
use studio_state::steps::PatternEditTarget;
use studio_state::{AppState, EditTool, ProjectStore};

use super::tests::{count_items, double_click, init, mute_switch, position};
use super::{Editor, Kind};
use crate::playlist::PlaceSource;
use crate::playlist::config::MARKER_NAME_INSET;

fn playlist(
    cx: &mut TestAppContext,
) -> (Entity<ProjectStore>, Entity<Editor>, &mut VisualTestContext) {
    let project = init(cx);
    let (editor, cx) = cx.add_window_view(|window, cx| Editor::new(Kind::Playlist, window, cx));
    (project, editor, cx)
}

/// Draws a clip at the start of track `row` and returns it.
fn place_clip(editor: &Entity<Editor>, row: usize, cx: &mut VisualTestContext) -> Option<Clip> {
    let place = position(editor, 0, row, cx);
    cx.simulate_click(place, Modifiers::default());
    cx.update(|_, cx| {
        editor
            .read(cx)
            .model
            .items
            .iter()
            .find_map(|item| match item {
                super::Item::Clip { clip, row: at } if *at == row => Some(*clip),
                _ => None,
            })
    })
}

/// A point on the time ruler above `tick`.
fn ruler(editor: &Entity<Editor>, tick: u64, cx: &mut VisualTestContext) -> Point<Pixels> {
    cx.update(|_, cx| {
        let this = editor.read(cx);
        let ruler = this.layout.get().ruler_bounds();
        point(
            ruler.left() + px(this.viewport.x(Tick(tick))),
            ruler.center().y,
        )
    })
}

/// A point in the marker lane under `tick` on the ruler.
fn marker_lane(editor: &Entity<Editor>, tick: u64, cx: &mut VisualTestContext) -> Point<Pixels> {
    cx.update(|_, cx| {
        let this = editor.read(cx);
        let lane = this.layout.get().marker_lane();
        point(
            lane.left() + px(this.viewport.x(Tick(tick))),
            lane.center().y,
        )
    })
}

fn right_click(at: Point<Pixels>, cx: &mut VisualTestContext) {
    cx.simulate_mouse_down(at, MouseButton::Right, Modifiers::default());
    cx.simulate_mouse_up(at, MouseButton::Right, Modifiers::default());
}

fn has_menu(editor: &Entity<Editor>, cx: &mut VisualTestContext) -> bool {
    cx.update(|_, cx| editor.read(cx).arrangement.menu.is_some())
}

fn secondary(cx: &mut VisualTestContext) -> Modifiers {
    cx.update(|_, cx| Modifiers::secondary_key(cx))
}

#[gpui::test]
fn make_unique_markers_and_picker_toggle_keys(cx: &mut TestAppContext) {
    let (project, editor, cx) = playlist(cx);
    let clip = place_clip(&editor, 0, cx).expect("clip placed");
    let patterns = cx.update(|_, cx| project.read(cx).project().patterns.len());

    cx.simulate_keystrokes("secondary-a secondary-shift-v");
    cx.update(|_, cx| {
        let project = project.read(cx).project();
        assert_eq!(project.patterns.len(), patterns + 1);
        let moved = project.clip(clip.id).map(|clip| clip.source);
        assert_ne!(moved, Some(clip.source));
    });

    cx.simulate_keystrokes("alt-t alt-t");
    cx.update(|_, cx| {
        let markers = &project.read(cx).project().playlist.markers;
        assert_eq!(markers.len(), 2);
        assert_ne!(markers[0].name, markers[1].name);
    });

    cx.update(|_, cx| assert!(editor.read(cx).arrangement.picker_open));
    cx.simulate_keystrokes("alt-p");
    cx.update(|_, cx| assert!(!editor.read(cx).arrangement.picker_open));
}

#[gpui::test]
fn ctrl_dragging_the_ruler_sets_the_time_selection(cx: &mut TestAppContext) {
    let (project, editor, cx) = playlist(cx);
    let _ = position(&editor, 0, 0, cx);
    let from = ruler(&editor, 96, cx);
    let to = ruler(&editor, 384, cx);
    let control = secondary(cx);
    cx.simulate_mouse_down(from, MouseButton::Left, control);
    cx.simulate_mouse_move(to, MouseButton::Left, control);
    cx.simulate_mouse_up(to, MouseButton::Left, control);
    let region = cx.update(|_, cx| project.read(cx).project().playlist.loop_region);
    assert_eq!(region, LoopRegion::between(Tick(96), Tick(384)));

    let clear = ruler(&editor, 200, cx);
    cx.simulate_event(MouseDownEvent {
        button: MouseButton::Left,
        position: clear,
        modifiers: Modifiers::default(),
        click_count: 2,
        first_mouse: false,
    });
    cx.simulate_mouse_up(clear, MouseButton::Left, Modifiers::default());
    cx.update(|_, cx| assert_eq!(project.read(cx).project().playlist.loop_region, None));
}

#[gpui::test]
fn marker_menu_and_loop_to_next_marker(cx: &mut TestAppContext) {
    let (project, editor, cx) = playlist(cx);
    let _ = position(&editor, 0, 0, cx);
    cx.update(|_, cx| {
        editor.update(cx, |editor, cx| {
            editor.add_marker(Tick(192), cx);
            editor.add_marker(Tick(576), cx);
        })
    });
    let first = cx.update(|_, cx| project.read(cx).project().playlist.markers[0].id);
    let above = ruler(&editor, 192, cx);
    right_click(above, cx);
    assert!(
        !has_menu(&editor, cx),
        "the ruler over a marker has no menu"
    );
    let on_name = marker_lane(&editor, 192, cx) + point(px(MARKER_NAME_INSET), px(0.0));
    right_click(on_name, cx);
    assert!(has_menu(&editor, cx));

    cx.update(|_, cx| editor.update(cx, |editor, cx| editor.loop_to_next_marker(first, cx)));
    let region = cx.update(|_, cx| project.read(cx).project().playlist.loop_region);
    assert_eq!(region, LoopRegion::between(Tick(192), Tick(576)));
}

#[gpui::test]
fn track_header_menu_and_track_actions(cx: &mut TestAppContext) {
    let (project, editor, cx) = playlist(cx);
    place_clip(&editor, 0, cx);
    let header = cx.update(|_, cx| {
        let this = editor.read(cx);
        let grid = this.layout.get().grid();
        point(grid.left() - px(40.0), super::tests::at(this, 0, 0).y)
    });
    cx.simulate_mouse_down(header, MouseButton::Right, Modifiers::default());
    cx.simulate_mouse_up(header, MouseButton::Right, Modifiers::default());
    assert!(has_menu(&editor, cx));

    let (tracks, first) = cx.update(|_, cx| {
        let tracks = &project.read(cx).project().playlist.tracks;
        (tracks.len(), tracks[0].id)
    });
    cx.update(|_, cx| {
        editor.update(cx, |editor, cx| {
            editor.set_track_mode(first, TrackMode::Audio, cx);
            editor.clone_track(first, cx);
            editor.insert_track(0, cx);
        })
    });
    cx.update(|_, cx| {
        let project = project.read(cx).project();
        let tracks = &project.playlist.tracks;
        assert_eq!(tracks[1].id, first);
        assert_eq!(tracks[1].mode, TrackMode::Audio);
        assert_eq!(tracks[2].mode, TrackMode::Audio);
        assert_eq!(tracks[2].name, tracks[1].name);
        let copied = project
            .playlist
            .clips
            .iter()
            .filter(|clip| clip.track == tracks[2].id)
            .count();
        assert_eq!(copied, 1);
    });
    let grown = cx.update(|_, cx| project.read(cx).project().playlist.tracks.len());
    assert_eq!(grown, tracks + 2);
    cx.update(|_, cx| editor.update(cx, |editor, cx| editor.delete_track(first, cx)));
    let shrunk = cx.update(|_, cx| project.read(cx).project().playlist.tracks.len());
    assert_eq!(shrunk, tracks + 1);
}

#[gpui::test]
fn clip_menu_glyph_opens_the_menu_and_its_actions_apply(cx: &mut TestAppContext) {
    let (project, editor, cx) = playlist(cx);
    let clip = place_clip(&editor, 0, cx).expect("clip placed");
    let glyph = cx.update(|_, cx| {
        let this = editor.read(cx);
        let item = this.model.items[0].clone();
        let bounds = this
            .model
            .item_bounds(&item, this.layout.get(), this.viewport);
        bounds.origin + point(px(4.0), px(4.0))
    });
    cx.simulate_click(glyph, Modifiers::default());
    assert!(has_menu(&editor, cx));
    assert_eq!(count_items(&editor, cx), 1);

    let second = place_clip(&editor, 1, cx).expect("second clip placed");
    cx.update(|_, cx| {
        editor.update(cx, |editor, _| {
            let item = editor.model.items[0].clone();
            editor.select_similar(item);
        })
    });
    cx.update(|_, cx| {
        let selection = &editor.read(cx).selection;
        assert!(selection.contains(&clip.id.0) && selection.contains(&second.id.0));
    });

    let other = cx.update(|_, cx| {
        project.update(cx, |store, cx| {
            let mut pattern = store.project().patterns[0].clone();
            pattern.id = store.allocate_pattern_id();
            let id = pattern.id;
            store
                .apply(Edit::AddPattern { pattern, index: 1 }, cx)
                .expect("pattern added");
            id
        })
    });
    cx.update(|_, cx| {
        editor.update(cx, |editor, cx| {
            let item = editor.model.items[0].clone();
            editor.set_clip_source(
                item,
                ClipSource::Pattern {
                    pattern: other,
                    offset: Tick::ZERO,
                },
                cx,
            );
        })
    });
    cx.update(|_, cx| {
        let source = project
            .read(cx)
            .project()
            .clip(clip.id)
            .map(|clip| clip.source);
        assert_eq!(
            source,
            Some(ClipSource::Pattern {
                pattern: other,
                offset: Tick::ZERO
            })
        );
    });
}

#[gpui::test]
fn slip_tool_slides_clip_content(cx: &mut TestAppContext) {
    let (project, editor, cx) = playlist(cx);
    let clip = place_clip(&editor, 0, cx).expect("clip placed");
    cx.simulate_keystrokes("s");
    cx.update(|_, cx| assert_eq!(AppState::global(cx).workspace.read(cx).tool, EditTool::Slip));
    let from = position(&editor, 192, 0, cx);
    let to = position(&editor, 96, 0, cx);
    let plain = Modifiers::default();
    cx.simulate_mouse_down(from, MouseButton::Left, plain);
    cx.simulate_mouse_move(to, MouseButton::Left, plain);
    cx.simulate_mouse_up(to, MouseButton::Left, plain);
    cx.update(|_, cx| {
        let slipped = project.read(cx).project().clip(clip.id).copied();
        let slipped = slipped.expect("clip kept");
        assert_eq!((slipped.start, slipped.length), (clip.start, clip.length));
        assert!(matches!(
            slipped.source,
            ClipSource::Pattern { offset, .. } if offset > Tick::ZERO
        ));
    });
}

#[gpui::test]
fn picker_choice_sets_what_draw_places(cx: &mut TestAppContext) {
    let (project, editor, cx) = playlist(cx);
    let _ = position(&editor, 0, 0, cx);
    let automation = cx.update(|_, cx| {
        project.update(cx, |store, cx| {
            let channel = store.project().channels[0].id;
            let id = store.allocate_automation_id();
            let envelope = Automation {
                id,
                name: "Volume".into(),
                color: Default::default(),
                target: AutomationTarget::Channel {
                    channel,
                    param: ChannelAutomation::Volume,
                },
                points: vec![AutomationPoint {
                    time: Tick(1920),
                    value: 0.5,
                    shape: CurveShape::Single,
                    tension: 0.0,
                }],
                pattern: None,
            };
            store
                .apply(
                    Edit::AddAutomation {
                        automation: envelope,
                        index: 0,
                    },
                    cx,
                )
                .expect("automation added");
            id
        })
    });
    cx.update(|_, cx| {
        editor.update(cx, |editor, cx| {
            editor.set_place(PlaceSource::Automation(automation), cx)
        })
    });
    let clip = place_clip(&editor, 0, cx).expect("automation clip placed");
    assert!(matches!(
        clip.source,
        ClipSource::Automation { automation: id, .. } if id == automation
    ));
    assert_eq!(clip.length, Tick(1920));
}

#[gpui::test]
fn edit_patterns_in_overrides_the_automatic_rule(cx: &mut TestAppContext) {
    let (_project, editor, cx) = playlist(cx);
    place_clip(&editor, 0, cx);
    cx.update(|_, cx| {
        AppState::global(cx)
            .workspace
            .clone()
            .update(cx, |state, cx| {
                state.set_panel_visible(PanelKind::PianoRoll, false, cx);
                state.set_panel_visible(PanelKind::ChannelRack, false, cx);
                state.set_edit_patterns_in(PatternEditTarget::PianoRoll, cx);
            })
    });
    let clip = position(&editor, 60, 0, cx);
    double_click(clip, Modifiers::default(), cx);
    cx.update(|_, cx| {
        let panels = &AppState::global(cx).workspace.read(cx).panels;
        assert!(panels.is_visible(PanelKind::PianoRoll));
        assert!(!panels.is_visible(PanelKind::ChannelRack));
    });
}

#[gpui::test]
fn chop_cuts_a_clip_on_each_beat_as_one_undo_step(cx: &mut TestAppContext) {
    let (project, editor, cx) = playlist(cx);
    let clip = place_clip(&editor, 0, cx).expect("clip placed");
    let (clips, beats) = cx.update(|_, cx| {
        let project = project.read(cx).project();
        let beat = studio_core::ChopGrid::Beat.ticks(project.time_signature);
        (
            project.playlist.clips.len(),
            clip.length.0.div_ceil(beat.0) as usize,
        )
    });
    assert!(beats > 1, "the placed clip spans several beats");

    cx.update(|_, cx| {
        editor.update(cx, |editor, cx| {
            editor.chop(clip.id, studio_core::ChopGrid::Beat, cx)
        })
    });
    cx.update(|_, cx| {
        let project = project.read(cx).project();
        assert_eq!(project.playlist.clips.len(), clips + beats - 1);
        let total: u64 = project.playlist.clips.iter().map(|c| c.length.0).sum();
        assert_eq!(total, clip.length.0);
        let mut offsets: Vec<u64> = project
            .playlist
            .clips
            .iter()
            .filter_map(|c| match c.source {
                ClipSource::Pattern { offset, .. } => Some(offset.0 + clip.start.0),
                _ => None,
            })
            .collect();
        offsets.sort_unstable();
        let starts: Vec<u64> = {
            let mut starts: Vec<u64> = project.playlist.clips.iter().map(|c| c.start.0).collect();
            starts.sort_unstable();
            starts
        };
        assert_eq!(offsets, starts, "each piece plays on from where it starts");
    });

    cx.update(|_, cx| {
        project.update(cx, |store, cx| {
            assert_eq!(store.undo_labelled(cx).as_deref(), Some("Chop"));
        })
    });
    cx.update(|_, cx| assert_eq!(project.read(cx).project().playlist.clips.len(), clips));
}

#[gpui::test]
fn previewing_a_pattern_clip_loops_its_pattern(cx: &mut TestAppContext) {
    let (_project, editor, cx) = playlist(cx);
    let clip = place_clip(&editor, 0, cx).expect("clip placed");
    let pattern = match clip.source {
        ClipSource::Pattern { pattern, .. } => Some(pattern),
        _ => None,
    };
    assert!(pattern.is_some(), "Draw places the current pattern");
    cx.update(|_, cx| {
        let workspace = AppState::global(cx).workspace.clone();
        workspace.update(cx, |workspace, cx| {
            workspace.set_play_mode(studio_core::PlayMode::Song, cx)
        });
        Editor::preview_clip(clip, cx);
        let workspace = workspace.read(cx);
        assert_eq!(workspace.play_mode, studio_core::PlayMode::Pattern);
        assert_eq!(Some(workspace.current_pattern), pattern);
    });
}

#[gpui::test]
fn double_clicking_an_audio_clip_title_opens_its_channel_settings(cx: &mut TestAppContext) {
    let (project, editor, cx) = playlist(cx);
    let _ = position(&editor, 0, 0, cx);
    let clip = cx.update(|_, cx| {
        project.update(cx, |store, cx| {
            store.place_audio_file(
                std::path::Path::new("/tmp/loop.wav"),
                // Ten seconds: wide enough that the title's middle is clear
                // of the clip menu and fade handles.
                480_000,
                48_000,
                Tick::ZERO,
                "Place",
                cx,
            )
        })
    });
    let clip = clip.expect("audio clip placed");
    let (channel, title) = cx.update(|_, cx| {
        let this = editor.read(cx);
        let item = this
            .model
            .items
            .iter()
            .find(|item| item.id() == clip.0)
            .expect("the clip is drawn");
        let bounds = this
            .model
            .item_bounds(item, this.layout.get(), this.viewport);
        let channel = match project.read(cx).project().clip(clip).map(|c| c.source) {
            Some(ClipSource::Audio { channel, .. }) => Some(channel),
            _ => None,
        };
        (channel, point(bounds.center().x, bounds.top() + px(4.0)))
    });
    let opened = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let _subscription = cx.update(|_, cx| {
        let opened = opened.clone();
        let workspace = AppState::global(cx).workspace.clone();
        cx.subscribe(&workspace, move |_, event, _| {
            if let studio_state::WorkspaceEvent::OpenChannelSettings(channel) = event {
                opened.borrow_mut().push(*channel);
            }
        })
    });
    double_click(title, Modifiers::default(), cx);
    assert_eq!(opened.borrow().first().copied(), channel);
}

#[gpui::test]
fn mute_switch_solos_and_locks_like_fl(cx: &mut TestAppContext) {
    let (project, editor, cx) = playlist(cx);
    let _ = position(&editor, 0, 0, cx);
    let switch = |row: usize, cx: &mut VisualTestContext| {
        cx.update(|_, cx| mute_switch(editor.read(cx), row))
    };
    let mutes = |cx: &mut VisualTestContext| -> Vec<bool> {
        cx.update(|_, cx| {
            let tracks = &project.read(cx).project().playlist.tracks;
            tracks.iter().take(3).map(|track| track.muted).collect()
        })
    };

    let lock = switch(2, cx);
    cx.simulate_click(lock, Modifiers::shift());
    cx.update(|_, cx| assert!(project.read(cx).project().playlist.tracks[2].mute_locked));

    let solo = switch(0, cx);
    let control = secondary(cx);
    cx.simulate_click(solo, control);
    assert_eq!(
        mutes(cx),
        vec![false, true, false],
        "locked track 3 keeps playing"
    );

    cx.simulate_mouse_down(solo, MouseButton::Right, Modifiers::default());
    cx.simulate_mouse_up(solo, MouseButton::Right, Modifiers::default());
    assert_eq!(
        mutes(cx),
        vec![false, false, false],
        "a second solo unsolos"
    );
    assert!(
        !has_menu(&editor, cx),
        "right-click on the switch solos, no menu"
    );
}

#[gpui::test]
fn track_menu_groups_auto_names_and_alt_mutes_the_group(cx: &mut TestAppContext) {
    let (project, editor, cx) = playlist(cx);
    let clip = place_clip(&editor, 0, cx).expect("clip placed");
    let ids: Vec<_> = cx.update(|_, cx| {
        let tracks = &project.read(cx).project().playlist.tracks;
        tracks.iter().take(3).map(|track| track.id).collect()
    });
    cx.update(|_, cx| {
        editor.update(cx, |editor, cx| {
            editor.toggle_track_group(ids[1], cx);
            editor.auto_name_track(ids[0], cx);
            let field =
                studio_core::PlaylistTrackField::Icon(Some(studio_core::ChannelIcon::Drums));
            editor.set_track_field("Icon", ids[0], field, cx);
        })
    });
    cx.update(|_, cx| {
        let project = project.read(cx).project();
        let ClipSource::Pattern { pattern, .. } = clip.source else {
            return;
        };
        let name = project.pattern(pattern).map(|p| p.name.clone());
        let track = &project.playlist.tracks[0];
        assert_eq!(Some(track.name.clone()), name);
        assert_eq!(track.icon, Some(studio_core::ChannelIcon::Drums));
        assert!(project.playlist.tracks[1].grouped);
    });

    let switch = cx.update(|_, cx| mute_switch(editor.read(cx), 0));
    cx.simulate_click(switch, Modifiers::alt());
    cx.update(|_, cx| {
        let tracks = &project.read(cx).project().playlist.tracks;
        let mutes: Vec<bool> = tracks.iter().take(3).map(|track| track.muted).collect();
        assert_eq!(mutes, vec![true, true, false], "Alt+click mutes the group");
    });
}

#[gpui::test]
fn picker_transpose_moves_a_patterns_notes_as_one_step(cx: &mut TestAppContext) {
    let (project, _editor, cx) = playlist(cx);
    let (pattern, channel) = cx.update(|_, cx| {
        let project = project.read(cx).project();
        (project.patterns[0].id, project.channels[0].id)
    });
    let note = studio_core::Note {
        id: studio_core::NoteId(1),
        start: Tick::ZERO,
        length: Tick(24),
        key: 60,
        velocity: 0.8,
        pan: 0.0,
        muted: false,
        expr: Default::default(),
    };
    cx.update(|_, cx| {
        project.update(cx, |store, cx| {
            store
                .apply(
                    Edit::AddNotes {
                        pattern,
                        channel,
                        notes: vec![note],
                    },
                    cx,
                )
                .expect("note added");
        });
        crate::playlist::pattern_picker::transpose(pattern, 12, cx);
    });
    let key = |cx: &mut VisualTestContext| {
        cx.update(|_, cx| {
            let project = project.read(cx).project();
            project
                .pattern(pattern)
                .and_then(|p| p.lane(channel))
                .map(|l| l.notes[0].key)
        })
    };
    assert_eq!(key(cx), Some(72));
    cx.update(|_, cx| project.update(cx, |store, cx| store.undo(cx)));
    assert_eq!(key(cx), Some(60));
}

#[gpui::test]
fn shift_q_snaps_selected_clip_starts_to_the_grid(cx: &mut TestAppContext) {
    let (project, editor, cx) = playlist(cx);
    let clip = place_clip(&editor, 0, cx).expect("clip placed");
    cx.update(|_, cx| {
        project.update(cx, |store, cx| {
            let mut moved = store.project().clip(clip.id).copied().unwrap();
            moved.start = Tick(clip.start.0 + 7);
            store
                .apply(Edit::ReplaceClips { clips: vec![moved] }, cx)
                .unwrap();
        });
    });
    cx.run_until_parked();
    cx.update(|window, cx| {
        let focus = editor.read(cx).focus.clone();
        focus.focus(window, cx);
    });
    cx.simulate_keystrokes("secondary-a shift-q");
    cx.update(|_, cx| {
        let start = project.read(cx).project().clip(clip.id).unwrap().start;
        assert_eq!(start, clip.start, "the start snaps back to the grid");
    });
}

#[gpui::test]
fn time_signature_markers_change_the_playlist_bars(cx: &mut TestAppContext) {
    use studio_core::{MarkerField, Snap, SnapRound, TimeSignature};
    let (project, editor, cx) = playlist(cx);
    let _ = position(&editor, 0, 0, cx);
    cx.update(|_, cx| editor.update(cx, |editor, cx| editor.add_marker(Tick(384), cx)));
    let marker = cx.update(|_, cx| project.read(cx).project().playlist.markers[0].id);
    let three_four = TimeSignature {
        numerator: 3,
        denominator: 4,
    };
    cx.update(|_, cx| {
        project.update(cx, |store, cx| {
            let edit = Edit::SetMarker {
                id: marker,
                field: MarkerField::Signature(Some(three_four)),
            };
            store.apply(edit, cx).unwrap();
        });
    });
    cx.run_until_parked();
    cx.update(|_, cx| {
        let meter = &editor.read(cx).model.meter;
        let segments: Vec<_> = meter
            .segments()
            .iter()
            .map(|segment| (segment.start, segment.signature, segment.first_bar))
            .collect();
        assert_eq!(
            segments,
            vec![
                (Tick(0), TimeSignature::default(), 0),
                (Tick(384), three_four, 1)
            ]
        );
        // Bars of 288 ticks from the marker.
        assert_eq!(
            meter.snap(Tick(384 + 300), Snap::Bar, SnapRound::Floor),
            Tick(384 + 288)
        );
    });
    let on_marker = marker_lane(&editor, 384, cx);
    right_click(on_marker, cx);
    assert!(has_menu(&editor, cx));
}
