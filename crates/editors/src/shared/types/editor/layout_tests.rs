//! gpui tests for the parts around the grid: picker items, track chips, the
//! marker lane, the event lane's divider and the scrollbar.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gpui::{
    AppContext as _, Entity, Modifiers, MouseButton, Pixels, Point, TestAppContext,
    VisualTestContext, point, px, size,
};
use studio_core::{
    Edit, EngineCommand, EngineControl, EngineSendError, EngineState, Pattern, Tick,
};
use studio_state::AppState;
use studio_state::actions::NextEmptyPattern;

use super::tests::{init, mute_switch, picker_item};
use super::{Editor, Kind};
use crate::shared::config::*;
use crate::shared::header::EditorHeader;

/// Width of the title bar's controls in a piano roll at its default size.
const NARROW_HEADER: f32 = 552.0;

fn open(kind: Kind, cx: &mut TestAppContext) -> (Entity<Editor>, &mut VisualTestContext) {
    let (editor, cx) = cx.add_window_view(|window, cx| Editor::new(kind, window, cx));
    cx.run_until_parked();
    (editor, cx)
}

fn drag(from: Point<Pixels>, by: f32, cx: &mut VisualTestContext) {
    let plain = Modifiers::default();
    let to = from + point(px(0.0), px(by));
    cx.simulate_mouse_down(from, MouseButton::Left, plain);
    cx.simulate_mouse_move(to, MouseButton::Left, plain);
    cx.simulate_mouse_up(to, MouseButton::Left, plain);
}

#[gpui::test]
fn picker_items_pick_the_pattern_under_the_pointer(cx: &mut TestAppContext) {
    let project = init(cx);
    let second = cx.update(|cx| {
        project.update(cx, |store, cx| {
            let id = store.allocate_pattern_id();
            let pattern = Pattern::numbered(id, 2);
            store
                .apply(Edit::AddPattern { pattern, index: 1 }, cx)
                .expect("pattern added");
            id
        })
    });
    let (editor, cx) = open(Kind::Playlist, cx);
    let current = |cx: &mut VisualTestContext| {
        cx.update(|_, cx| AppState::global(cx).workspace.read(cx).current_pattern)
    };
    let first = current(cx);
    for (index, pattern) in [(1, second), (0, first)] {
        let item = editor.read_with(cx, |editor, _| picker_item(editor, index));
        cx.simulate_click(item, Modifiers::default());
        assert_eq!(current(cx), pattern, "item {index}");
    }
}

#[gpui::test]
fn the_picker_button_asks_for_an_empty_pattern(cx: &mut TestAppContext) {
    init(cx);
    let asked = Rc::new(Cell::new(0));
    let count = asked.clone();
    cx.update(|cx| {
        cx.on_action(move |_: &NextEmptyPattern, _| count.set(count.get() + 1));
    });
    let (editor, cx) = open(Kind::Playlist, cx);
    let button = editor.read_with(cx, |editor, _| {
        let canvas = editor.layout.get().bounds;
        let left = canvas.left() - px(PATTERN_PICKER_GAP + PATTERN_PICKER_WIDTH / 2.0);
        let footer = crate::playlist::config::PICKER_FOOTER_HEIGHT;
        point(left, canvas.bottom() - px(footer / 2.0))
    });
    cx.simulate_click(button, Modifiers::default());
    assert_eq!(asked.get(), 1);
}

#[gpui::test]
fn only_the_light_end_of_a_track_chip_mutes(cx: &mut TestAppContext) {
    let project = init(cx);
    let (editor, cx) = open(Kind::Playlist, cx);
    let switch = editor.read_with(cx, |editor, _| mute_switch(editor, 1));
    let muted = |cx: &mut VisualTestContext| {
        cx.update(|_, cx| project.read(cx).project().playlist.tracks[1].muted)
    };
    // The gutter beside the chip and the chip's name only select the track.
    for beside in [TRACK_LED_INSET + TRACK_LED_SIZE, -TRACK_MUTE_WIDTH] {
        cx.simulate_click(switch + point(px(beside), px(0.0)), Modifiers::default());
        assert!(!muted(cx), "{beside} px from the light");
    }
    assert_eq!(editor.read_with(cx, |editor, _| editor.selected_row), 1);
    cx.simulate_click(switch, Modifiers::default());
    assert!(muted(cx));
}

#[gpui::test]
fn the_corner_button_inserts_a_track_over_the_selected_one(cx: &mut TestAppContext) {
    let project = init(cx);
    let (editor, cx) = open(Kind::Playlist, cx);
    let ids = |cx: &mut VisualTestContext| {
        cx.update(|_, cx| {
            let tracks = &project.read(cx).project().playlist.tracks;
            tracks.iter().map(|track| track.id).collect::<Vec<_>>()
        })
    };
    let before = ids(cx);
    let button = editor.update(cx, |editor, _| {
        editor.selected_row = 1;
        let layout = editor.layout.get();
        let half = px(GLYPH_BUTTON_SIZE / 2.0);
        point(
            layout.bounds.left() + px(INSERT_TRACK_INSET) + half,
            layout.ruler_bounds().center().y,
        )
    });
    cx.simulate_click(button, Modifiers::default());
    let after = ids(cx);
    assert_eq!(after.len(), before.len() + 1);
    assert_eq!((after[0], after[2]), (before[0], before[1]));
}

#[gpui::test]
fn dragging_the_divider_sizes_the_event_lane(cx: &mut TestAppContext) {
    init(cx);
    let (editor, cx) = open(Kind::PianoRoll, cx);
    let layout = |cx: &mut VisualTestContext| editor.read_with(cx, |editor, _| editor.layout.get());
    let grip = |cx: &mut VisualTestContext| layout(cx).lane_divider().expect("divider").center();
    let before = layout(cx).velocity;

    let from = grip(cx);
    cx.simulate_mouse_move(from, None, Modifiers::default());
    assert!(editor.read_with(cx, |editor, _| editor.divider_hover));
    drag(from, 40.0, cx);
    assert_eq!(layout(cx).velocity, before - px(40.0));

    let from = grip(cx);
    drag(from, 2_000.0, cx);
    assert_eq!(layout(cx).velocity, px(VELOCITY_LANE_MIN));
    let from = grip(cx);
    drag(from, -2_000.0, cx);
    assert_eq!(layout(cx).velocity, layout(cx).lane_limit());
}

#[gpui::test]
fn the_scrollbar_scrolls_the_keys_from_end_to_end(cx: &mut TestAppContext) {
    init(cx);
    let (editor, cx) = open(Kind::PianoRoll, cx);
    let scroll = |cx: &mut VisualTestContext| {
        editor.read_with(cx, |editor, _| {
            let most = editor.model.max_scroll(editor.layout.get());
            (editor.viewport.scroll_y, most)
        })
    };
    let track = editor.read_with(cx, |editor, _| editor.layout.get().scrollbar());
    drag(track.center(), -2_000.0, cx);
    assert_eq!(scroll(cx).0, 0.0);
    drag(track.center(), 2_000.0, cx);
    let (at, most) = scroll(cx);
    assert!((at - most).abs() < 0.5, "{at} of {most}");
}

#[gpui::test]
fn a_long_channel_name_leaves_the_piano_roll_title_bar_whole(cx: &mut TestAppContext) {
    let project = init(cx);
    cx.update(|cx| {
        project.update(cx, |store, cx| {
            let channel = store.project().channels[0].id;
            let name = "A channel with a name far too long for any title bar".into();
            store
                .apply(
                    Edit::SetChannel {
                        id: channel,
                        field: studio_core::ChannelField::Name(name),
                    },
                    cx,
                )
                .expect("renamed");
        })
    });
    let (_, cx) = cx.add_window_view(|window, cx| {
        let editor = cx.new(|cx| Editor::new(Kind::PianoRoll, window, cx));
        EditorHeader::new(editor, cx)
    });
    cx.simulate_resize(size(px(NARROW_HEADER), px(TOOLBAR_HEIGHT)));
    cx.run_until_parked();
    let title = cx.debug_bounds(CHANNEL_WHEEL_ID).expect("title drawn");
    assert!(title.size.width > px(100.0), "{title:?}");
    assert!(title.right() <= px(NARROW_HEADER), "{title:?}");
}

/// Engine that keeps the positions it is sent.
struct SeekLog {
    seeks: Rc<RefCell<Vec<Tick>>>,
    state: EngineState,
}

impl EngineControl for SeekLog {
    fn send(&mut self, command: EngineCommand) -> Result<(), EngineSendError> {
        if let EngineCommand::SetPosition(at) = command {
            self.seeks.borrow_mut().push(at);
        }
        Ok(())
    }

    fn latest_state(&mut self) -> &EngineState {
        &self.state
    }

    fn collect_garbage(&mut self) -> usize {
        0
    }
}

#[gpui::test]
fn the_ruler_and_the_marker_lane_move_the_playhead(cx: &mut TestAppContext) {
    init(cx);
    let seeks = Rc::new(RefCell::new(Vec::new()));
    let engine = SeekLog {
        seeks: seeks.clone(),
        state: EngineState::default(),
    };
    cx.update(|cx| AppState::init(cx, Some(Box::new(engine))));
    let (editor, cx) = open(Kind::Playlist, cx);
    let layout = editor.read_with(cx, |editor, _| editor.layout.get());
    let bar = Tick(1536);
    let x = editor.read_with(cx, |editor, _| px(editor.viewport.x(bar)));
    let items = editor.read_with(cx, |editor, _| editor.model.items.len());
    for lane in [layout.ruler_bounds(), layout.marker_lane()] {
        let at = point(lane.left() + x + px(1.0), lane.center().y);
        cx.simulate_click(at, Modifiers::default());
        assert_eq!(seeks.take(), [bar]);
        editor.read_with(cx, |editor, _| {
            assert_eq!(editor.model.items.len(), items);
            assert!(editor.gesture.is_none());
        });
    }
}
