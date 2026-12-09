//! The integration brief's end to end scenario, driven by pointer and key
//! events on the real window. Audio is checked afterwards from the exported
//! files. Positions assume the default layout at 1440 by 900.
//!
//! Needs `OPENSTUDIO_SCENARIO_ASSETS` (a folder holding `kick.wav`,
//! `loop_130bpm_2bar.wav` and `snare.wav`) and `OPENSTUDIO_SCENARIO_OUT`.
//! Settings go to the per-process test config directory.

use std::path::PathBuf;

use gpui::{ExternalPaths, FileDropEvent, Pixels, Point};
use studio_core::{ClipSource, Project, Tick};
use studio_engine::BitDepth;

use super::*;

const BROWSER_X: f32 = 70.0;
const ROOT_ROW_Y: f32 = 154.0;
const KICK_ROW_Y: f32 = 174.0;
const LOOP_ROW_Y: f32 = 194.0;
const SNARE_ROW_Y: f32 = 214.0;
const RACK_NAME_X: f32 = 513.0;
const RACK_FIRST_ROW_Y: f32 = 220.0;
const RACK_ROW_HEIGHT: f32 = 32.0;
const SNARE_CHANNEL: usize = 3;
const PLAYLIST_LEFT: f32 = 505.0;
/// Pixels per bar at the first zoom level.
const BAR_WIDTH: f32 = 96.0;
const TRACK_ONE_Y: f32 = 134.0;
const TRACK_TWO_Y: f32 = 182.0;
const BAR_TICKS: u64 = 384;
/// Insert 1 in the mixer at its default position.
const INSERT_NAME: (f32, f32) = (429.0, 535.0);
const INSERT_FADER: (f32, f32) = (444.0, 620.0);
const FADER_DRAG: f32 = 45.0;
const STRIP_WIDTH: f32 = 78.0;
const MIXER_TITLE: (f32, f32) = (361.0, 491.0);
const MIXER_MOVE: f32 = 30.0;

fn at(x: f32, y: f32) -> Point<Pixels> {
    point(px(x), px(y))
}

fn rack_row(index: usize) -> Point<Pixels> {
    at(
        RACK_NAME_X,
        RACK_FIRST_ROW_Y + RACK_ROW_HEIGHT * index as f32,
    )
}

impl Harness<'_> {
    fn click(&mut self, position: Point<Pixels>) {
        self.cx
            .simulate_mouse_move(position, None, Modifiers::default());
        self.cx.simulate_click(position, Modifiers::default());
        self.settle();
    }

    fn drag(&mut self, from: Point<Pixels>, to: Point<Pixels>) {
        let none = Modifiers::default();
        self.cx.simulate_mouse_move(from, None, none);
        self.cx.simulate_mouse_down(from, MouseButton::Left, none);
        let midway = at(
            (f32::from(from.x) + f32::from(to.x)) / 2.0,
            (f32::from(from.y) + f32::from(to.y)) / 2.0,
        );
        for position in [midway, to] {
            self.cx
                .simulate_mouse_move(position, MouseButton::Left, none);
        }
        self.cx.simulate_mouse_up(to, MouseButton::Left, none);
        self.settle();
    }

    fn project(&mut self) -> Project {
        self.cx
            .update(|_, cx| AppState::global(cx).project.read(cx).project().clone())
    }

    fn previews(&self) -> usize {
        self.commands
            .borrow()
            .iter()
            .filter(|command| matches!(command, EngineCommand::Preview(_)))
            .count()
    }

    fn export(&mut self, path: PathBuf) {
        let workspace = self.workspace.clone();
        let target = path.clone();
        self.cx.update(|window, cx| {
            workspace.update(cx, |this, cx| {
                this.export_to(target, BitDepth::Sixteen, window, cx);
            });
        });
        self.settle();
        assert!(path.is_file(), "no export at {}", path.display());
    }
}

fn notes_of(project: &Project, channel: usize) -> Vec<Tick> {
    let id = project.channels[channel].id;
    project.patterns[0]
        .lanes
        .iter()
        .filter(|lane| lane.channel == id)
        .flat_map(|lane| lane.notes.iter().map(|note| note.start))
        .collect()
}

fn env_path(name: &str) -> PathBuf {
    // The error carries the variable name into the failure message.
    PathBuf::from(std::env::var_os(name).ok_or(name).unwrap())
}

#[gpui::test]
#[ignore = "needs sample files and an output directory"]
fn end_to_end_scenario(cx: &mut TestAppContext) {
    let assets = env_path("OPENSTUDIO_SCENARIO_ASSETS");
    let out = env_path("OPENSTUDIO_SCENARIO_OUT");
    let mut app = launch(cx);
    app.cx.executor().allow_parking();

    // 1. Drop the sample folder onto the browser.
    let position = at(BROWSER_X, 400.0);
    app.cx.simulate_event(FileDropEvent::Entered {
        position,
        paths: ExternalPaths([assets.clone()].into_iter().collect()),
    });
    app.cx.simulate_event(FileDropEvent::Pending { position });
    app.cx.simulate_event(FileDropEvent::Submit { position });
    app.cx.simulate_event(FileDropEvent::Ended);
    app.settle();
    let folders = app.cx.update(|_, cx| {
        let library = AppState::global(cx).library.read(cx);
        library
            .folders()
            .iter()
            .map(|folder| folder.path.clone())
            .collect::<Vec<_>>()
    });
    assert!(folders.contains(&assets), "step 1: {folders:?}");
    println!("step 1 ok: folder added");

    // 3. Click the kick, then step down with Shift+Down.
    let packs_height = app
        .cx
        .debug_bounds("browser-row-Packs")
        .map_or(0.0, |bounds| f32::from(bounds.size.height));
    let browser_row = |y| at(BROWSER_X, y + packs_height);
    app.click(browser_row(ROOT_ROW_Y));
    app.click(browser_row(KICK_ROW_Y));
    assert_eq!(app.previews(), 1, "step 3: click previews");
    app.keys("shift-down");
    assert_eq!(app.previews(), 2, "step 3: Shift+Down previews");
    println!("step 3 ok: click and Shift+Down send previews");

    // 4. Drag the kick onto the Kick row, and the snare onto the Snare row.
    app.drag(browser_row(KICK_ROW_Y), rack_row(0));
    app.drag(browser_row(SNARE_ROW_Y), rack_row(SNARE_CHANNEL));
    let project = app.project();
    assert_eq!(project.channels[0].name, "kick", "step 4");
    assert_eq!(project.channels[SNARE_CHANNEL].name, "snare", "step 4");
    println!("step 4 ok: rows take the sample names");

    // 5. Click steps 1, 5, 9 and 13, then play.
    let grid = app.cx.debug_bounds("rack-grid-0").unwrap();
    let step_width = grid.size.width / 16.0;
    for step in [0, 4, 8, 12] {
        app.click(point(
            grid.origin.x + step_width * (step as f32 + 0.5),
            grid.center().y,
        ));
    }
    let starts: Vec<_> = notes_of(&app.project(), 0)
        .iter()
        .map(|tick| tick.0)
        .collect();
    assert_eq!(starts, [0, 96, 192, 288], "step 5");
    app.keys("space");
    assert_eq!(app.sent(&EngineCommand::Play), 1, "step 5");
    app.keys("space");
    println!("step 5 ok: four steps placed, Space sends Play");

    // 6. Draw a melody for the snare in the piano roll and walk the history.
    app.click(rack_row(SNARE_CHANNEL));
    app.keys("f7");
    for (x, y) in [
        (640.0, 420.0),
        (700.0, 392.0),
        (760.0, 448.0),
        (820.0, 406.0),
    ] {
        app.click(at(x, y));
    }
    let drawn = |app: &mut Harness<'_>| notes_of(&app.project(), SNARE_CHANNEL).len();
    assert_eq!(drawn(&mut app), 4, "step 6: four notes drawn");
    for (keys, expected) in [
        ("secondary-z", 3),
        ("secondary-z", 4),
        ("secondary-alt-z", 3),
        ("secondary-shift-z", 4),
    ] {
        app.keys(keys);
        assert_eq!(drawn(&mut app), expected, "step 6: after {keys}");
    }
    println!("step 6 ok: melody drawn, undo toggle, step back and redo");

    // 7. Place Pattern 1 four times and switch to song mode.
    app.keys("f12");
    app.keys("!");
    app.keys("home");
    for bar in 0..4 {
        app.click(at(
            PLAYLIST_LEFT + BAR_WIDTH * bar as f32 + 3.0,
            TRACK_ONE_Y,
        ));
    }
    let mut starts: Vec<_> = app
        .project()
        .playlist
        .clips
        .iter()
        .map(|clip| clip.start.0)
        .collect();
    starts.sort_unstable();
    assert_eq!(
        starts,
        [0, BAR_TICKS, 2 * BAR_TICKS, 3 * BAR_TICKS],
        "step 7"
    );
    app.keys("l");
    assert_eq!(app.sent(&EngineCommand::SetPlayMode(PlayMode::Song)), 1);
    app.keys("space");
    assert_eq!(app.sent(&EngineCommand::Play), 2, "step 7");
    app.keys("space");
    println!("step 7 ok: four pattern clips, song mode, Space sends Play");
    app.export(out.join("pattern_only.wav"));

    // 8. Drag the loop into the playlist.
    app.drag(
        browser_row(LOOP_ROW_Y),
        at(PLAYLIST_LEFT + 3.0, TRACK_TWO_Y),
    );
    let project = app.project();
    let audio: Vec<_> = project
        .playlist
        .clips
        .iter()
        .filter(|clip| matches!(clip.source, ClipSource::Audio { .. }))
        .collect();
    assert_eq!(audio.len(), 1, "step 8");
    assert_eq!(audio[0].start, Tick::ZERO, "step 8");
    assert_eq!(audio[0].length.0, 2 * BAR_TICKS, "step 8: two bars long");
    let loaded = app.cx.update(|_, cx| {
        let state = AppState::global(cx);
        let samples = state.samples.read(cx);
        state
            .project
            .read(cx)
            .project()
            .samples
            .iter()
            .all(|sample| samples.peaks(sample.id).is_some())
    });
    assert!(loaded, "step 8: every sample has waveform peaks");
    println!("step 8 ok: two bar audio clip at the start, peaks loaded");
    app.export(out.join("with_loop.wav"));

    // 9. Route the snare to insert 2 and the kick to insert 1, lower the kick's
    // fader, then solo it. Channels left on master are not affected by solo.
    app.keys("f6");
    app.click(rack_row(SNARE_CHANNEL));
    app.keys("f9");
    app.click(at(INSERT_NAME.0 + STRIP_WIDTH, INSERT_NAME.1));
    app.keys("secondary-l");
    assert_eq!(
        app.project().channels[SNARE_CHANNEL].mixer_track.0,
        2,
        "step 9"
    );
    app.click(rack_row(0));
    app.click(at(INSERT_NAME.0, INSERT_NAME.1));
    app.keys("secondary-l");
    assert_eq!(app.project().channels[0].mixer_track.0, 1, "step 9: routed");
    app.export(out.join("fader_unity.wav"));
    app.commands.borrow_mut().clear();
    app.drag(
        at(INSERT_FADER.0, INSERT_FADER.1),
        at(INSERT_FADER.0, INSERT_FADER.1 + FADER_DRAG),
    );
    let volume = app.project().mixer.tracks[1].volume;
    assert!(volume < 0.9, "step 9: fader at {volume}");
    let live = app
        .commands
        .borrow()
        .iter()
        .filter(|command| matches!(command, EngineCommand::SetMixerParam { track: 1, .. }))
        .count();
    assert!(live > 0, "step 9: the engine hears the drag");
    println!("step 9: insert 1 volume {volume}, {live} live fader commands");
    app.export(out.join("fader_low.wav"));
    app.keys("s");
    assert!(app.project().mixer.tracks[1].solo, "step 9: solo");
    app.export(out.join("solo.wav"));
    app.keys("s");
    assert!(!app.project().mixer.tracks[1].solo, "step 9: solo off");
    println!("step 9 ok: routed, fader lowered, S toggles solo");

    // 10. Move the mixer, Cmd+S to a new file, close everything, then Cmd+O.
    let mixer = app.geometry(PanelKind::Mixer);
    app.drag(
        at(MIXER_TITLE.0, MIXER_TITLE.1),
        at(MIXER_TITLE.0 + MIXER_MOVE, MIXER_TITLE.1),
    );
    assert_eq!(app.geometry(PanelKind::Mixer).x, mixer.x + MIXER_MOVE);
    let demo = out.join("demo.osp");
    app.keys("secondary-s");
    let target = demo.clone();
    app.cx.simulate_new_path_selection(|_| Some(target));
    app.settle();
    assert!(demo.is_file(), "step 10: saved");
    let saved = app.project();
    app.keys("f12");
    app.keys("secondary-o");
    let target = demo.clone();
    app.cx.simulate_path_prompt_response(|_| Some(vec![target]));
    app.settle();
    // Saving records sample paths relative to the project file as well.
    let mut loaded = app.project();
    for sample in &mut loaded.samples {
        assert!(sample.relative_path.is_some(), "step 10");
        sample.relative_path = None;
    }
    let mut expected = saved;
    for sample in &mut expected.samples {
        sample.relative_path = None;
    }
    assert!(loaded == expected, "step 10: the loaded project differs");
    assert_eq!(app.geometry(PanelKind::Mixer).x, mixer.x + MIXER_MOVE);
    assert!(app.visible(PanelKind::Mixer) && app.visible(PanelKind::ChannelRack));
    println!("step 10 ok: Cmd+S and Cmd+O restore the project and panels");

    // 11. Cmd+R exports the reopened project; it matches the earlier render.
    app.keys("secondary-r");
    let target = out.join("export");
    app.cx.simulate_new_path_selection(|_| Some(target));
    app.settle();
    let exported = std::fs::read(out.join("export.wav")).unwrap();
    let before = std::fs::read(out.join("fader_low.wav")).unwrap();
    assert!(exported == before, "step 11: the export differs");
    println!("step 11 ok: Cmd+R writes the same audio as before the reload");

    // Quitting remembers the open panels for the next launch.
    app.cx.dispatch_action(crate::keymap::Quit);
    app.settle();
    let settings = studio_project::load_settings().unwrap();
    assert!(settings.panels.contains(&PanelKind::Mixer), "quit");
    println!("quit ok: settings keep the open panels");
}
