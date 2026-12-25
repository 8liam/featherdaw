#![allow(clippy::panic, reason = "test")]

//! Drives the real socket server and handler against the app's stores.

use std::io::{BufRead as _, BufReader, Write as _};
use std::os::unix::fs::PermissionsExt as _;
use std::os::unix::net::UnixStream;
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use gpui::TestAppContext;
use studio_control::protocol_config::{PROTOCOL_VERSION, SOCKET_MODE};
use studio_control::{
    AudioProbes, AutomationTargetSpec, Command, ErrorCode, LaunchAction, LaunchQuantizeSpec,
    LiveCommand, MixerSetting, Outcome, PanelSpec, PatternEditorSpec, PeakControllerSetting, Query,
    Request, RequestId, RequestPayload, Response, ResponseEnvelope, SessionCommand, SliceSpec,
    ThemeSpec, decode_response, encode_line,
};
use studio_core::audio::{LaunchLane, LaunchPlaying, LaunchQueued, LaunchTarget};
use studio_core::{
    ChannelId, EngineCommand, EngineControl, EngineSendError, EngineState, LaunchQuantize,
    PanelKind, PatternId, PlaylistTrackId, Tick,
};
use studio_plugin::builtin::SYNTH_ID;
use studio_state::AppState;
use studio_state::steps::PatternEditTarget;

use super::config::MAX_CONNECTIONS;
use super::handler::handle;
use super::types::{ControlServer, Handled, Job};

const DEADLINE: Duration = Duration::from_secs(20);
const IDLE: Duration = Duration::from_millis(1);
const CHANNEL_NAME: &str = "Remote synth";
const PATTERN_NAME: &str = "Remote pattern";

fn init(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui::init(cx);
        studio_ui::init(cx);
        studio_utils::paths::isolate_config_dir();
        AppState::init_demo(cx);
    });
}

fn add_synth() -> Command {
    Command::AddInstrumentChannel {
        name: Some(CHANNEL_NAME.into()),
        processor: SYNTH_ID.into(),
        mixer_track: None,
        preset: None,
    }
}

fn request(id: u64, payload: RequestPayload) -> Request {
    Request {
        id: RequestId(id),
        payload,
    }
}

/// Sends each request in order and collects the replies.
fn client(stream: UnixStream, requests: Vec<Request>) -> Vec<ResponseEnvelope> {
    let mut writer = stream.try_clone().unwrap();
    let mut reader = BufReader::new(stream);
    requests
        .into_iter()
        .map(|request| {
            writer
                .write_all(encode_line(&request).unwrap().as_bytes())
                .unwrap();
            let mut line = String::new();
            reader.read_line(&mut line).unwrap();
            decode_response(&line).unwrap()
        })
        .collect()
}

/// Runs a client on its own thread while this thread plays the main thread.
fn exchange(
    server: &ControlServer,
    queue: &async_channel::Receiver<Job>,
    requests: Vec<Request>,
    cx: &mut TestAppContext,
) -> Vec<ResponseEnvelope> {
    let stream = UnixStream::connect(&server.path).unwrap();
    let (done, replies) = mpsc::channel();
    thread::spawn(move || done.send(client(stream, requests)));
    let started = Instant::now();
    loop {
        if let Ok(replies) = replies.try_recv() {
            return replies;
        }
        assert!(started.elapsed() < DEADLINE, "client timed out");
        match queue.try_recv() {
            Ok(Job {
                payload,
                probes,
                reply,
            }) => match cx.update(|cx| handle(payload, &probes, cx)) {
                Handled::Ready(answer) => reply.try_send(answer).unwrap(),
                Handled::Later(task) => {
                    cx.executor().allow_parking();
                    let answer = cx.foreground_executor().block_test(task);
                    reply.try_send(answer).unwrap();
                }
            },
            Err(_) => thread::sleep(IDLE),
        }
    }
}

fn ok(envelope: &ResponseEnvelope) -> &Response {
    match &envelope.result {
        Outcome::Ok(response) => response,
        Outcome::Error(error) => panic!("request {:?} failed: {error:?}", envelope.id),
    }
}

fn error_code(envelope: &ResponseEnvelope) -> ErrorCode {
    match &envelope.result {
        Outcome::Error(error) => error.code,
        Outcome::Ok(response) => panic!("expected an error, got {response:?}"),
    }
}

fn has_channel(id: ChannelId, cx: &mut TestAppContext) -> bool {
    cx.update(|cx| {
        AppState::global(cx)
            .project
            .read(cx)
            .project()
            .channel_index(id)
            .is_some()
    })
}

fn undo_steps(cx: &mut TestAppContext) -> usize {
    cx.update(|cx| AppState::global(cx).project.read(cx).history_len())
}

fn start() -> (
    tempfile::TempDir,
    ControlServer,
    async_channel::Receiver<Job>,
) {
    let dir = tempfile::tempdir().unwrap();
    let (jobs, queue) = async_channel::bounded(1);
    let server = ControlServer::start(dir.path().join("control.sock"), jobs).unwrap();
    (dir, server, queue)
}

#[gpui::test]
fn pattern_stats_read_the_app_project(cx: &mut TestAppContext) {
    init(cx);
    let (_dir, server, queue) = start();
    let patterns = cx.update(|cx| {
        AppState::global(cx)
            .project
            .read(cx)
            .project()
            .patterns
            .len()
    });
    let read = Query::PatternStats {
        pattern: None,
        drum_only: true,
    };
    let replies = exchange(
        &server,
        &queue,
        vec![
            request(
                1,
                RequestPayload::Hello {
                    protocol_version: PROTOCOL_VERSION,
                },
            ),
            request(2, RequestPayload::Query(read)),
        ],
        cx,
    );
    let Response::PatternStats(stats) = ok(&replies[1]) else {
        panic!("expected pattern stats, got {:?}", replies[1]);
    };
    assert!(stats.drum_only);
    assert_eq!(stats.patterns.len(), patterns);
}

#[gpui::test]
fn command_query_and_undo_over_the_socket(cx: &mut TestAppContext) {
    init(cx);
    let (_dir, server, queue) = start();
    let mode = std::fs::metadata(&server.path)
        .unwrap()
        .permissions()
        .mode();
    assert_eq!(mode & 0o777, SOCKET_MODE);
    let before = undo_steps(cx);

    let replies = exchange(
        &server,
        &queue,
        vec![
            request(
                1,
                RequestPayload::Hello {
                    protocol_version: PROTOCOL_VERSION,
                },
            ),
            request(2, RequestPayload::Command(add_synth())),
            request(3, RequestPayload::Query(Query::Snapshot)),
        ],
        cx,
    );
    assert_eq!(
        ok(&replies[0]),
        &Response::Hello {
            protocol_version: PROTOCOL_VERSION,
            live: true
        }
    );
    let Response::ChannelAdded { channel, .. } = ok(&replies[1]) else {
        panic!("expected channel_added, got {:?}", replies[1]);
    };
    let channel = *channel;
    assert_eq!(replies[1].id, RequestId(2));
    let Response::Snapshot(snapshot) = ok(&replies[2]) else {
        panic!("expected a snapshot, got {:?}", replies[2]);
    };
    assert!(
        snapshot
            .channels
            .iter()
            .any(|summary| summary.id == channel && summary.name == CHANNEL_NAME)
    );
    assert!(has_channel(channel, cx));
    assert_eq!(undo_steps(cx), before + 1);
    cx.update(|cx| {
        let state = AppState::global(cx);
        assert!(state.project.read(cx).is_dirty());
        assert!(state.workspace.read(cx).hint.starts_with("Remote:"));
    });

    let replies = exchange(
        &server,
        &queue,
        vec![
            request(
                4,
                RequestPayload::Hello {
                    protocol_version: PROTOCOL_VERSION,
                },
            ),
            request(5, RequestPayload::Session(SessionCommand::Undo)),
        ],
        cx,
    );
    let Response::History { label } = ok(&replies[1]) else {
        panic!("expected history, got {:?}", replies[1]);
    };
    assert!(label.is_some());
    assert!(!has_channel(channel, cx));
    assert_eq!(undo_steps(cx), before);
}

#[gpui::test]
fn batch_is_one_undo_step(cx: &mut TestAppContext) {
    init(cx);
    let (_dir, server, queue) = start();
    let before = undo_steps(cx);
    let replies = exchange(
        &server,
        &queue,
        vec![
            request(
                1,
                RequestPayload::Hello {
                    protocol_version: PROTOCOL_VERSION,
                },
            ),
            request(
                2,
                RequestPayload::Batch {
                    label: Some("Two synths".into()),
                    commands: vec![add_synth(), add_synth()],
                },
            ),
        ],
        cx,
    );
    let Response::Batch { responses } = ok(&replies[1]) else {
        panic!("expected a batch, got {:?}", replies[1]);
    };
    assert_eq!(responses.len(), 2);
    assert_eq!(undo_steps(cx), before + 1);
    cx.update(|cx| {
        let hint = AppState::global(cx).workspace.read(cx).hint.clone();
        assert_eq!(hint.as_ref(), "Remote: Two synths");
    });
}

#[gpui::test]
fn insert_and_move_pattern_over_the_socket(cx: &mut TestAppContext) {
    init(cx);
    let (_dir, server, queue) = start();
    let replies = exchange(
        &server,
        &queue,
        vec![
            request(
                1,
                RequestPayload::Hello {
                    protocol_version: PROTOCOL_VERSION,
                },
            ),
            request(
                2,
                RequestPayload::Command(Command::CreatePattern {
                    name: Some(PATTERN_NAME.into()),
                    color: None,
                    length_steps: None,
                    index: Some(0),
                }),
            ),
        ],
        cx,
    );
    let Response::PatternCreated { pattern } = ok(&replies[1]) else {
        panic!("expected pattern_created, got {:?}", replies[1]);
    };
    let pattern = *pattern;
    let first = |cx: &mut TestAppContext| {
        cx.update(|cx| AppState::global(cx).project.read(cx).project().patterns[0].id)
    };
    assert_eq!(first(cx), pattern);
    let last = cx.update(|cx| {
        AppState::global(cx)
            .project
            .read(cx)
            .project()
            .patterns
            .len()
    }) - 1;

    let replies = exchange(
        &server,
        &queue,
        vec![
            request(
                3,
                RequestPayload::Hello {
                    protocol_version: PROTOCOL_VERSION,
                },
            ),
            request(
                4,
                RequestPayload::Command(Command::MovePattern { pattern, to: last }),
            ),
        ],
        cx,
    );
    assert_eq!(ok(&replies[1]), &Response::Done);
    assert_ne!(first(cx), pattern);
    let at_end = cx.update(|cx| AppState::global(cx).project.read(cx).project().patterns[last].id);
    assert_eq!(at_end, pattern);
}

#[gpui::test]
fn rack_commands_change_the_live_project(cx: &mut TestAppContext) {
    init(cx);
    let (_dir, server, queue) = start();
    let (source, pattern) = cx.update(|cx| {
        let project = AppState::global(cx).project.read(cx).project();
        (project.channels[0].id, project.patterns[0].id)
    });
    let hello = request(
        1,
        RequestPayload::Hello {
            protocol_version: PROTOCOL_VERSION,
        },
    );
    let replies = exchange(
        &server,
        &queue,
        vec![
            hello,
            request(
                2,
                RequestPayload::Command(Command::SetSwing { amount: 0.5 }),
            ),
            request(
                3,
                RequestPayload::Command(Command::CloneChannel { channel: source }),
            ),
            request(
                4,
                RequestPayload::Command(Command::FillSteps {
                    pattern,
                    channel: source,
                    every: 4,
                    offset: 1,
                    velocity: None,
                    key: None,
                }),
            ),
            request(
                5,
                RequestPayload::Command(Command::AssignFreeMixerTrack { channel: source }),
            ),
            request(
                6,
                RequestPayload::Command(Command::MoveChannel {
                    channel: source,
                    index: 1,
                }),
            ),
            request(
                7,
                RequestPayload::Command(Command::TransformSteps {
                    pattern,
                    channel: source,
                    transform: studio_control::StepOpSpec::Shift { by: 1 },
                    key: None,
                }),
            ),
            request(
                8,
                RequestPayload::Command(Command::SetChannel {
                    channel: source,
                    setting: studio_control::ChannelSetting::LoopSteps(Some(6)),
                }),
            ),
            request(
                9,
                RequestPayload::Command(Command::SetChannel {
                    channel: source,
                    setting: studio_control::ChannelSetting::Group(Some("Drums".into())),
                }),
            ),
            request(
                10,
                RequestPayload::Command(Command::RenameChannelGroup {
                    group: "Drums".into(),
                    name: Some("Beats".into()),
                }),
            ),
            request(
                11,
                RequestPayload::Command(Command::SetChannel {
                    channel: source,
                    setting: studio_control::ChannelSetting::LoopBeats(2),
                }),
            ),
            request(
                12,
                RequestPayload::Command(Command::SetMpe {
                    mode: Some(studio_control::MpeModeSpec::Lower),
                    members: None,
                    bend_range: Some(24),
                }),
            ),
        ],
        cx,
    );
    let Response::ChannelAdded { channel: copy, .. } = ok(&replies[2]) else {
        panic!("expected channel_added, got {:?}", replies[2]);
    };
    let copy = *copy;
    assert!(matches!(ok(&replies[3]), Response::StepsSet { .. }));
    assert!(matches!(
        ok(&replies[4]),
        Response::MixerTrackAssigned { .. }
    ));
    assert!(matches!(ok(&replies[5]), Response::Done));
    cx.update(|cx| {
        let project = AppState::global(cx).project.read(cx).project();
        assert_eq!(project.swing, 0.5);
        assert_eq!(project.mpe.mode, studio_core::MpeMode::Lower);
        assert_eq!((project.mpe.members, project.mpe.bend_range), (15, 24));
        let step = studio_core::time::ticks_per_step().0;
        let lane = project.patterns[0].lane(source).unwrap();
        assert_eq!(
            lane.notes[0].start.0,
            2 * step,
            "fill starts at the offset and the shift moves it one step"
        );
        let channel = project.channel(source).unwrap();
        assert_eq!(channel.loop_steps, Some(8));
        assert_eq!(channel.group.as_deref(), Some("Beats"));
        assert_eq!(project.channels[0].id, copy);
        assert_eq!(project.channels[1].id, source);
        assert_ne!(project.channels[1].mixer_track.0, 0);
    });
}

#[gpui::test]
fn slicer_and_pad_commands_change_the_live_project(cx: &mut TestAppContext) {
    use studio_plugin::builtin::{
        FILAMENT_ID, GRAIN_ID, PADS_ID, PadKit, SLICER_ID, SlicerLoop, sample_name,
    };
    init(cx);
    let (_dir, server, queue) = start();
    let pattern = cx.update(|cx| AppState::global(cx).project.read(cx).project().patterns[0].id);
    let loop_path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../assets/packs/Loops/Break - 140 BPM.wav")
        .canonicalize()
        .unwrap();
    let add = |id: u64, processor: &str| {
        request(
            id,
            RequestPayload::Command(Command::AddInstrumentChannel {
                name: None,
                processor: processor.into(),
                mixer_track: None,
                preset: None,
            }),
        )
    };
    let hello = request(
        1,
        RequestPayload::Hello {
            protocol_version: PROTOCOL_VERSION,
        },
    );
    let replies = exchange(
        &server,
        &queue,
        vec![
            hello,
            add(2, SLICER_ID),
            add(3, PADS_ID),
            add(4, GRAIN_ID),
            add(5, FILAMENT_ID),
        ],
        cx,
    );
    let (
        Response::ChannelAdded {
            channel: slicer, ..
        },
        Response::ChannelAdded { channel: pads, .. },
        Response::ChannelAdded { channel: grain, .. },
        Response::ChannelAdded {
            channel: filament, ..
        },
    ) = (
        ok(&replies[1]),
        ok(&replies[2]),
        ok(&replies[3]),
        ok(&replies[4]),
    )
    else {
        panic!("expected four channels, got {replies:?}");
    };
    let (slicer, pads, grain, filament) = (*slicer, *pads, *grain, *filament);
    let replies = exchange(
        &server,
        &queue,
        vec![
            request(
                1,
                RequestPayload::Hello {
                    protocol_version: PROTOCOL_VERSION,
                },
            ),
            request(
                4,
                RequestPayload::Command(Command::LoadSlicerLoop {
                    channel: slicer,
                    sample: Some(loop_path.clone()),
                    slicing: SliceSpec::Grid { slices: 8 },
                }),
            ),
            request(
                5,
                RequestPayload::Command(Command::DumpSlices {
                    pattern,
                    channel: slicer,
                    shuffle: Some(3),
                }),
            ),
            request(
                6,
                RequestPayload::Command(Command::LoadDrumPad {
                    channel: pads,
                    pad: 3,
                    sample: loop_path.clone(),
                    layer: None,
                }),
            ),
            request(
                7,
                RequestPayload::Command(Command::LoadGrainSample {
                    channel: grain,
                    sample: loop_path.clone(),
                }),
            ),
            request(
                8,
                RequestPayload::Command(Command::LoadSlicerLoop {
                    channel: slicer,
                    sample: None,
                    slicing: SliceSpec::Markers {
                        starts_secs: vec![0.0, 0.25, 0.5],
                    },
                }),
            ),
            request(
                9,
                RequestPayload::Command(Command::LoadGrainSample {
                    channel: filament,
                    sample: loop_path.clone(),
                }),
            ),
        ],
        cx,
    );
    assert!(
        matches!(ok(&replies[1]), Response::LoopSliced { starts_secs, .. } if starts_secs.len() == 8)
    );
    assert!(matches!(ok(&replies[2]), Response::NotesWritten { notes, .. } if notes.len() == 8));
    assert!(matches!(ok(&replies[3]), Response::Done));
    assert!(matches!(ok(&replies[4]), Response::Done));
    assert!(
        matches!(ok(&replies[5]), Response::LoopSliced { starts_secs, .. } if starts_secs == &[0.0, 0.25, 0.5])
    );
    assert!(matches!(ok(&replies[6]), Response::Done));
    cx.update(|cx| {
        let project = AppState::global(cx).project.read(cx).project();
        let blob = |id| &project.channel(id).unwrap().processor().unwrap().state.blob;
        assert_eq!(SlicerLoop::from_blob(blob(slicer)).unwrap().starts.len(), 3);
        let kit = PadKit::from_blob(blob(pads)).unwrap();
        assert_eq!(kit.pad_name(3).as_deref(), Some("Break - 140 BPM.wav"));
        assert_eq!(sample_name(blob(grain)), "Break - 140 BPM.wav");
        assert_eq!(sample_name(blob(filament)), "Break - 140 BPM.wav");
        let lane = project.pattern(pattern).unwrap().lane(slicer).unwrap();
        assert_eq!(lane.notes.len(), 8);
        // Shuffled: the keys no longer climb with the notes.
        assert!(!lane.notes.is_sorted_by_key(|note| note.key));
    });
}

#[gpui::test]
fn load_preset_sets_the_live_channel_in_one_undo_step(cx: &mut TestAppContext) {
    use studio_control::{PresetSpec, ProcessorOwner};
    init(cx);
    let (_dir, server, queue) = start();
    let hello = request(
        1,
        RequestPayload::Hello {
            protocol_version: PROTOCOL_VERSION,
        },
    );
    let add = request(
        2,
        RequestPayload::Command(Command::AddInstrumentChannel {
            name: None,
            processor: SYNTH_ID.into(),
            mixer_track: None,
            preset: None,
        }),
    );
    let replies = exchange(&server, &queue, vec![hello, add], cx);
    let Response::ChannelAdded { channel, .. } = ok(&replies[1]) else {
        panic!("expected a channel, got {replies:?}");
    };
    let channel = *channel;
    let before = undo_steps(cx);
    let load = |id: u64, preset: &str| {
        request(
            id,
            RequestPayload::Command(Command::LoadPreset {
                owner: ProcessorOwner::Channel { channel },
                preset: PresetSpec::Factory { id: preset.into() },
            }),
        )
    };
    let id = "Instruments/Synth/Velvet Pad";
    let replies = exchange(
        &server,
        &queue,
        vec![
            request(
                1,
                RequestPayload::Hello {
                    protocol_version: PROTOCOL_VERSION,
                },
            ),
            load(2, id),
            load(3, "Instruments/Bass Drum/House Punch"),
        ],
        cx,
    );
    assert!(matches!(ok(&replies[1]), Response::Done));
    assert_eq!(error_code(&replies[2]), ErrorCode::InvalidArgument);
    assert_eq!(undo_steps(cx), before + 1);
    let entry = studio_plugin::find_factory_preset(id).unwrap();
    let expected = studio_plugin::build_factory_preset(entry).unwrap().config;
    cx.update(|cx| {
        let project = AppState::global(cx).project.read(cx).project();
        assert_eq!(
            project.channel(channel).unwrap().processor(),
            Some(&expected)
        );
    });
}

#[gpui::test]
fn refuses_requests_before_hello_and_bad_versions(cx: &mut TestAppContext) {
    init(cx);
    let (_dir, server, queue) = start();
    let replies = exchange(
        &server,
        &queue,
        vec![
            request(1, RequestPayload::Status),
            request(
                2,
                RequestPayload::Hello {
                    protocol_version: PROTOCOL_VERSION + 1,
                },
            ),
        ],
        cx,
    );
    assert_eq!(error_code(&replies[0]), ErrorCode::Protocol);
    assert_eq!(error_code(&replies[1]), ErrorCode::Protocol);
}

#[test]
fn malformed_line_keeps_its_id_and_drop_removes_the_socket() {
    let (_dir, server, _queue) = start();
    let path = server.path.clone();
    let stream = UnixStream::connect(&path).unwrap();
    let mut writer = stream.try_clone().unwrap();
    writer.write_all(b"{\"id\": 7, \"payload\": 12}\n").unwrap();
    let mut line = String::new();
    BufReader::new(stream).read_line(&mut line).unwrap();
    let reply = decode_response(&line).unwrap();
    assert_eq!(reply.id, RequestId(7));
    assert_eq!(error_code(&reply), ErrorCode::Protocol);
    drop(server);
    assert!(!path.exists());
}

#[test]
fn connections_over_the_cap_are_closed() {
    let (_dir, server, _queue) = start();
    let open: Vec<UnixStream> = (0..MAX_CONNECTIONS)
        .map(|_| UnixStream::connect(&server.path).unwrap())
        .collect();
    let extra = UnixStream::connect(&server.path).unwrap();
    // macOS refuses this with EINVAL when the server has already closed its
    // end. The read below then returns at once, so no timeout is needed.
    let _ = extra.set_read_timeout(Some(DEADLINE));
    let mut line = String::new();
    let read = BufReader::new(&extra).read_line(&mut line).unwrap();
    assert_eq!(read, 0, "the extra connection got {line:?}");

    // Closing one frees its slot for a new client.
    drop(open);
    let started = Instant::now();
    loop {
        let stream = UnixStream::connect(&server.path).unwrap();
        // Fails on macOS when the server has already closed its end, as above.
        let _ = stream.set_read_timeout(Some(DEADLINE));
        let mut writer = stream.try_clone().unwrap();
        let hello = request(
            1,
            RequestPayload::Hello {
                protocol_version: PROTOCOL_VERSION,
            },
        );
        // Until a slot frees, the server closes each new connection at once.
        // Linux then fails the write with a broken pipe, macOS the read with
        // end of file: both mean "rejected, try again".
        let sent = writer.write_all(encode_line(&hello).unwrap().as_bytes());
        let mut line = String::new();
        if sent.is_ok() && BufReader::new(stream).read_line(&mut line).unwrap_or(0) > 0 {
            break;
        }
        assert!(started.elapsed() < DEADLINE, "no slot came free");
        thread::sleep(IDLE);
    }
}

#[test]
fn placing_never_replaces_a_live_socket() {
    use std::os::unix::fs::MetadataExt as _;
    use std::os::unix::net::UnixListener;

    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("control.sock");
    let _live = UnixListener::bind(&path).unwrap();
    let inode = std::fs::metadata(&path).unwrap().ino();
    let temp = dir.path().join(".1.tmp");
    let _ours = UnixListener::bind(&temp).unwrap();
    assert!(matches!(
        super::server::place(&temp, &path),
        Err(super::types::StartError::InUse(_))
    ));
    assert_eq!(std::fs::metadata(&path).unwrap().ino(), inode);

    // A stale file is replaced.
    let stale = dir.path().join("stale.sock");
    drop(UnixListener::bind(&stale).unwrap());
    super::server::place(&temp, &stale).unwrap();
    assert_eq!(
        std::fs::metadata(&stale).unwrap().ino(),
        std::fs::metadata(&temp).unwrap().ino()
    );
    UnixStream::connect(&stale).unwrap();
}

#[test]
fn the_socket_is_bound_where_only_the_user_can_connect() {
    use std::os::unix::fs::PermissionsExt as _;

    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("control.sock");
    // A folder a crash left behind is replaced.
    let stale = dir.path().join(format!(".{}", std::process::id()));
    std::fs::create_dir(&stale).unwrap();
    std::fs::write(stale.join("s"), b"").unwrap();
    let (hidden, _listener) = super::server::Hidden::bind(&path).unwrap();
    assert_eq!(hidden.socket.parent(), Some(stale.as_path()));
    let mode = std::fs::metadata(&hidden.folder)
        .unwrap()
        .permissions()
        .mode();
    assert_eq!(mode & 0o777, super::config::PRIVATE_DIR_MODE);
    assert!(hidden.socket.as_os_str().len() <= path.as_os_str().len());
    drop(hidden);
    assert!(!stale.exists());

    let (jobs, _queue) = async_channel::bounded(1);
    let server = ControlServer::start(path.clone(), jobs).unwrap();
    let names: Vec<_> = std::fs::read_dir(dir.path())
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect();
    assert_eq!(names, vec![std::ffi::OsString::from("control.sock")]);
    let mode = std::fs::metadata(&server.path)
        .unwrap()
        .permissions()
        .mode();
    assert_eq!(mode & 0o777, SOCKET_MODE);
}

#[test]
fn connections_time_out_on_clients_that_stop_reading() {
    let (ours, _theirs) = UnixStream::pair().unwrap();
    super::server::set_timeouts(&ours).unwrap();
    assert_eq!(
        ours.write_timeout().unwrap(),
        Some(super::config::WRITE_TIMEOUT)
    );
    assert_eq!(
        ours.read_timeout().unwrap(),
        Some(super::config::IDLE_TIMEOUT)
    );
}

#[test]
fn second_server_does_not_take_over() {
    let (dir, _server, _queue) = start();
    let (jobs, _queue) = async_channel::bounded(1);
    assert!(ControlServer::start(dir.path().join("control.sock"), jobs).is_err());
}

#[gpui::test]
fn live_navigation_selects_channels_and_opens_editors(cx: &mut TestAppContext) {
    init(cx);
    let (_dir, server, queue) = start();
    let (pattern, channel) = cx.update(|cx| {
        let app = AppState::global(cx);
        let project = app.project.read(cx).project();
        let ids = (project.patterns[0].id, project.channels[1].id);
        app.workspace.clone().update(cx, |state, cx| {
            state.set_panel_visible(PanelKind::PianoRoll, false, cx);
            state.set_panel_visible(PanelKind::Mixer, false, cx);
        });
        ids
    });
    let live = |id, command| request(id, RequestPayload::Live(command));
    let replies = exchange(
        &server,
        &queue,
        vec![
            request(
                1,
                RequestPayload::Hello {
                    protocol_version: PROTOCOL_VERSION,
                },
            ),
            live(
                2,
                LiveCommand::ShowPanel {
                    panel: PanelSpec::Mixer,
                },
            ),
            live(3, LiveCommand::SelectChannel { channel }),
            live(
                4,
                LiveCommand::OpenPianoRoll {
                    channel,
                    pattern: Some(pattern),
                    at: None,
                    key: None,
                },
            ),
            live(
                5,
                LiveCommand::SelectChannel {
                    channel: ChannelId(u32::MAX),
                },
            ),
            live(
                6,
                LiveCommand::OpenPianoRoll {
                    channel,
                    pattern: Some(PatternId(u32::MAX)),
                    at: None,
                    key: None,
                },
            ),
            live(
                7,
                LiveCommand::EditPattern {
                    pattern,
                    alternate: true,
                    at: None,
                },
            ),
            live(
                8,
                LiveCommand::EditPattern {
                    pattern: PatternId(u32::MAX),
                    alternate: false,
                    at: None,
                },
            ),
            live(
                9,
                LiveCommand::OpenPianoRoll {
                    channel,
                    pattern: None,
                    at: Some(studio_core::Tick(96)),
                    key: Some(200),
                },
            ),
            live(
                10,
                LiveCommand::OpenPianoRoll {
                    channel,
                    pattern: None,
                    at: Some(studio_core::Tick(96)),
                    key: Some(64),
                },
            ),
        ],
        cx,
    );
    for reply in &replies[1..4] {
        assert_eq!(ok(reply), &Response::Done);
    }
    assert_eq!(error_code(&replies[4]), ErrorCode::NotFound);
    assert_eq!(error_code(&replies[5]), ErrorCode::NotFound);
    assert_eq!(ok(&replies[6]), &Response::Done);
    assert_eq!(error_code(&replies[7]), ErrorCode::NotFound);
    assert_eq!(error_code(&replies[8]), ErrorCode::InvalidArgument);
    assert_eq!(ok(&replies[9]), &Response::Done);
    cx.update(|cx| {
        let workspace = AppState::global(cx).workspace.read(cx);
        assert!(workspace.panels.is_visible(PanelKind::Mixer));
        assert!(workspace.panels.is_visible(PanelKind::PianoRoll));
        assert!(workspace.panels.is_visible(PanelKind::ChannelRack));
        assert_eq!(workspace.current_pattern, pattern);
        assert_eq!(workspace.selected_channels.as_slice(), &[channel]);
    });
}

#[gpui::test]
fn describe_ui_reports_selection_panels_and_transport(cx: &mut TestAppContext) {
    init(cx);
    let (_dir, server, queue) = start();
    let (pattern, name, channel) = cx.update(|cx| {
        let app = AppState::global(cx);
        let project = app.project.read(cx).project();
        let ids = (
            project.patterns[0].id,
            project.patterns[0].name.clone(),
            project.channels[1].id,
        );
        app.workspace.clone().update(cx, |state, cx| {
            state.set_panel_visible(PanelKind::Mixer, false, cx);
            state.set_panel_visible(PanelKind::Browser, false, cx);
        });
        ids
    });
    let live = |id, command| request(id, RequestPayload::Live(command));
    let replies = exchange(
        &server,
        &queue,
        vec![
            request(
                1,
                RequestPayload::Hello {
                    protocol_version: PROTOCOL_VERSION,
                },
            ),
            live(2, LiveCommand::SelectChannel { channel }),
            live(
                3,
                LiveCommand::ShowPanel {
                    panel: PanelSpec::Mixer,
                },
            ),
            live(4, LiveCommand::DescribeUi),
            live(
                5,
                LiveCommand::SelectChannel {
                    channel: ChannelId(u32::MAX),
                },
            ),
        ],
        cx,
    );
    let Response::Ui(ui) = ok(&replies[3]) else {
        panic!("expected a ui view, got {:?}", replies[3]);
    };
    assert_eq!(ui.current_pattern, pattern);
    assert_eq!(ui.current_pattern_name.as_deref(), Some(name.as_str()));
    assert_eq!(ui.selected_channels, vec![channel]);
    assert!(ui.open_panels.contains(&PanelSpec::Mixer), "{ui:?}");
    assert!(!ui.open_panels.contains(&PanelSpec::Browser), "{ui:?}");
    assert!(!ui.playing);
    let Outcome::Error(error) = &replies[4].result else {
        panic!("expected an error, got {:?}", replies[4]);
    };
    assert_eq!(error.code, ErrorCode::NotFound);
    assert!(error.message.contains("valid channel ids"), "{error:?}");
}

#[gpui::test]
fn set_theme_switches_and_describe_ui_reports_it(cx: &mut TestAppContext) {
    init(cx);
    let (_dir, server, queue) = start();
    let live = |id, command| request(id, RequestPayload::Live(command));
    let set = |theme| LiveCommand::SetTheme { theme };
    let replies = exchange(
        &server,
        &queue,
        vec![
            request(
                1,
                RequestPayload::Hello {
                    protocol_version: PROTOCOL_VERSION,
                },
            ),
            live(2, LiveCommand::DescribeUi),
            live(3, set(ThemeSpec::Lagoon)),
            live(4, LiveCommand::DescribeUi),
            live(5, set(ThemeSpec::System)),
            live(6, LiveCommand::DescribeUi),
        ],
        cx,
    );
    let theme = |index: usize| match ok(&replies[index]) {
        Response::Ui(ui) => (ui.theme.choice, ui.theme.shown),
        other => panic!("expected a ui view, got {other:?}"),
    };
    assert_eq!(theme(1), (ThemeSpec::Dark, ThemeSpec::Dark));
    ok(&replies[2]);
    assert_eq!(theme(3), (ThemeSpec::Lagoon, ThemeSpec::Lagoon));
    ok(&replies[4]);
    // The test platform reports a light system.
    assert_eq!(theme(5), (ThemeSpec::System, ThemeSpec::Light));
    cx.update(|cx| assert!(!AppState::global(cx).project.read(cx).is_dirty()));
}

#[gpui::test]
fn main_thread_pump_answers_requests(cx: &mut TestAppContext) {
    init(cx);
    // Connection threads wake the main thread task from outside the test
    // scheduler, as in the app.
    cx.executor().allow_parking();
    let dir = tempfile::tempdir().unwrap();
    let (jobs, queue) = async_channel::bounded(1);
    let server = ControlServer::start(dir.path().join("control.sock"), jobs).unwrap();
    cx.update(|cx| super::pump(queue, cx));
    let stream = UnixStream::connect(&server.path).unwrap();
    let requests = vec![
        request(
            1,
            RequestPayload::Hello {
                protocol_version: PROTOCOL_VERSION,
            },
        ),
        request(2, RequestPayload::Command(add_synth())),
    ];
    let (done, replies) = mpsc::channel();
    thread::spawn(move || done.send(client(stream, requests)));
    let started = Instant::now();
    let replies = loop {
        cx.run_until_parked();
        if let Ok(replies) = replies.try_recv() {
            break replies;
        }
        assert!(started.elapsed() < DEADLINE, "pump timed out");
        thread::sleep(IDLE);
    };
    let Response::ChannelAdded { channel, .. } = ok(&replies[1]) else {
        panic!("expected channel_added, got {:?}", replies[1]);
    };
    assert!(has_channel(*channel, cx));
}

#[gpui::test]
fn mixer_stereo_tools_and_unmute_all_reach_the_store(cx: &mut TestAppContext) {
    init(cx);
    let (_dir, server, queue) = start();
    let track = studio_core::MixerTrackIndex(1);
    let set = |setting| RequestPayload::Command(Command::SetMixerTrack { track, setting });
    let replies = exchange(
        &server,
        &queue,
        vec![
            request(
                1,
                RequestPayload::Hello {
                    protocol_version: PROTOCOL_VERSION,
                },
            ),
            request(2, set(MixerSetting::PhaseInverted(true))),
            request(3, set(MixerSetting::StereoSeparation(-0.25))),
            request(4, set(MixerSetting::EffectsBypassed(true))),
            request(5, set(MixerSetting::Solo(true))),
            request(6, RequestPayload::Command(Command::UnmuteAllMixerTracks)),
            request(
                7,
                set(MixerSetting::Icon(studio_control::ChannelIconSpec::Voice)),
            ),
        ],
        cx,
    );
    for reply in &replies[1..] {
        ok(reply);
    }
    cx.update(|cx| {
        let project = AppState::global(cx).project.read(cx).project();
        let strip = project.mixer_track(track).unwrap();
        assert!(strip.phase_inverted && strip.effects_bypassed);
        assert_eq!(strip.stereo_separation, -0.25);
        assert!(!strip.solo);
        assert_eq!(strip.icon, Some(studio_core::ChannelIcon::Voice));
    });
}

#[gpui::test]
fn recording_settings_reach_the_store_and_workspace(cx: &mut TestAppContext) {
    use studio_control::MonitorModeSpec;
    use studio_core::MonitorMode;

    init(cx);
    let (_dir, server, queue) = start();
    let track = studio_core::MixerTrackIndex(1);
    let set = |setting| RequestPayload::Command(Command::SetMixerTrack { track, setting });
    let live = |id, command| request(id, RequestPayload::Live(command));
    let replies = exchange(
        &server,
        &queue,
        vec![
            request(
                1,
                RequestPayload::Hello {
                    protocol_version: PROTOCOL_VERSION,
                },
            ),
            request(2, set(MixerSetting::Armed(true))),
            request(3, set(MixerSetting::Input(Some(1)))),
            request(4, set(MixerSetting::Monitor(MonitorModeSpec::Auto))),
            request(8, set(MixerSetting::RecordWet(true))),
            live(
                5,
                LiveCommand::SetRecordFilter {
                    notes: None,
                    audio: None,
                    automation: Some(true),
                    quantize: None,
                    loop_takes: Some(true),
                    punch: None,
                    punch_start: None,
                    punch_end: None,
                    count_in: None,
                    count_in_bars: None,
                    latency_offset_us: None,
                },
            ),
            live(6, LiveCommand::DescribeUi),
            live(
                7,
                LiveCommand::SetRecordFilter {
                    notes: Some(false),
                    audio: Some(false),
                    automation: Some(false),
                    quantize: None,
                    loop_takes: None,
                    punch: None,
                    punch_start: None,
                    punch_end: None,
                    count_in: None,
                    count_in_bars: None,
                    latency_offset_us: None,
                },
            ),
        ],
        cx,
    );
    for reply in &replies[1..7] {
        ok(reply);
    }
    let Response::Ui(ui) = ok(&replies[6]) else {
        panic!("expected a ui view, got {:?}", replies[6]);
    };
    assert!(ui.record_filter.notes && ui.record_filter.automation);
    assert!(ui.record_filter.loop_takes && !ui.record_filter.audio);
    let Outcome::Error(error) = &replies[7].result else {
        panic!("expected a refusal, got {:?}", replies[7]);
    };
    assert_eq!(error.code, ErrorCode::InvalidArgument, "{error:?}");
    cx.update(|cx| {
        let app = AppState::global(cx);
        let strip = app.project.read(cx).project().mixer_track(track).unwrap();
        assert!(strip.armed);
        assert_eq!(strip.input, Some(1));
        assert_eq!(strip.monitor, MonitorMode::Auto);
        assert!(strip.record_wet);
        // The refused change left the filter as it was.
        let filter = app.workspace.read(cx).record_filter;
        assert!(filter.notes && filter.automation && filter.loop_takes);
    });
}

#[gpui::test]
fn record_options_set_punch_count_in_and_the_saved_latency_offset(cx: &mut TestAppContext) {
    use studio_control::{PunchModeSpec, PunchSpec};
    use studio_core::Tick;

    init(cx);
    let (_dir, server, queue) = start();
    let live = |id, command| request(id, RequestPayload::Live(command));
    let options = |punch: Option<(PunchModeSpec, u64, u64)>, count_in_bars, latency_offset_us| {
        LiveCommand::SetRecordFilter {
            notes: None,
            audio: Some(true),
            automation: None,
            quantize: None,
            loop_takes: Some(true),
            punch: punch.map(|(mode, _, _)| mode),
            punch_start: punch.map(|(_, start, _)| Tick(start)),
            punch_end: punch.map(|(_, _, end)| Tick(end)),
            count_in: Some(true),
            count_in_bars,
            latency_offset_us,
        }
    };
    let range = PunchSpec::Range {
        start: Tick(384),
        end: Tick(768),
    };
    let replies = exchange(
        &server,
        &queue,
        vec![
            request(
                1,
                RequestPayload::Hello {
                    protocol_version: PROTOCOL_VERSION,
                },
            ),
            live(
                2,
                options(Some((PunchModeSpec::Range, 384, 768)), Some(2), Some(1_250)),
            ),
            live(3, LiveCommand::DescribeUi),
            live(4, options(None, Some(5), None)),
            live(5, options(None, None, Some(600_000))),
            live(6, options(Some((PunchModeSpec::Range, 10, 10)), None, None)),
            live(
                7,
                options(Some((PunchModeSpec::Selection, 0, 0)), None, None),
            ),
        ],
        cx,
    );
    ok(&replies[1]);
    let Response::Ui(ui) = ok(&replies[2]) else {
        panic!("expected a ui view, got {:?}", replies[2]);
    };
    assert_eq!(ui.record_filter.punch, range);
    assert!(ui.record_filter.count_in && ui.record_filter.audio);
    assert_eq!(ui.record_filter.count_in_bars, 2);
    for reply in &replies[3..6] {
        let Outcome::Error(error) = &reply.result else {
            panic!("expected a refusal, got {reply:?}");
        };
        assert_eq!(error.code, ErrorCode::InvalidArgument, "{error:?}");
    }
    ok(&replies[6]);
    let saved = studio_project::load_settings().unwrap();
    assert_eq!(saved.audio.record_offset_us, 1_250);
    cx.update(|cx| {
        let state = AppState::global(cx).workspace.read(cx);
        assert_eq!(state.record_filter.punch, studio_state::Punch::Selection);
        assert_eq!(state.count_in_bars, 2, "the refused length changed nothing");
        assert!(state.count_in);
    });
}

#[gpui::test]
fn sidechain_sends_and_peak_controllers_reach_the_store(cx: &mut TestAppContext) {
    init(cx);
    let (_dir, server, queue) = start();
    let (kick, pad) = (
        studio_core::MixerTrackIndex(1),
        studio_core::MixerTrackIndex(2),
    );
    let target = AutomationTargetSpec::MixerVolume { track: pad };
    let command = |command| RequestPayload::Command(command);
    let replies = exchange(
        &server,
        &queue,
        vec![
            request(
                1,
                RequestPayload::Hello {
                    protocol_version: PROTOCOL_VERSION,
                },
            ),
            request(
                2,
                command(Command::SetMixerSend {
                    track: kick,
                    to: pad,
                    level: 1.0,
                    sidechain: Some(true),
                }),
            ),
            request(
                3,
                command(Command::CreatePeakController {
                    source: kick,
                    name: None,
                    targets: vec![target],
                }),
            ),
        ],
        cx,
    );
    ok(&replies[1]);
    let Response::PeakControllerCreated { controller } = ok(&replies[2]) else {
        panic!("unexpected reply {:?}", replies[2]);
    };
    let controller = *controller;
    let replies = exchange(
        &server,
        &queue,
        vec![
            request(
                4,
                RequestPayload::Hello {
                    protocol_version: PROTOCOL_VERSION,
                },
            ),
            request(
                5,
                command(Command::SetPeakController {
                    controller,
                    setting: PeakControllerSetting::ReleaseMs(80.0),
                }),
            ),
        ],
        cx,
    );
    ok(&replies[1]);
    cx.update(|cx| {
        let project = AppState::global(cx).project.read(cx).project();
        let send = project
            .mixer_track(kick)
            .unwrap()
            .sends
            .iter()
            .find(|send| send.to == pad);
        assert!(send.is_some_and(|send| send.sidechain));
        let linked = project.controller(controller).unwrap();
        let peak = linked.as_peak().unwrap();
        assert_eq!(
            (peak.source, peak.release_ms, linked.targets.len()),
            (kick, 80.0, 1)
        );
    });
}

#[gpui::test]
fn internal_controllers_reach_the_store(cx: &mut TestAppContext) {
    use studio_control::{ControllerKindSpec, ControllerLinkSpec, ControllerSetting};

    init(cx);
    let (_dir, server, queue) = start();
    let target = AutomationTargetSpec::MixerVolume {
        track: studio_core::MixerTrackIndex(1),
    };
    let command = |command| RequestPayload::Command(command);
    let hello = |id| {
        request(
            id,
            RequestPayload::Hello {
                protocol_version: PROTOCOL_VERSION,
            },
        )
    };
    let replies = exchange(
        &server,
        &queue,
        vec![
            hello(1),
            request(
                2,
                command(Command::CreateInternalController {
                    kind: ControllerKindSpec::Xy,
                    name: Some("Pad".to_owned()),
                    targets: vec![ControllerLinkSpec {
                        target,
                        output: 1,
                        min: Some(0.2),
                        max: None,
                        curve: None,
                    }],
                }),
            ),
        ],
        cx,
    );
    let Response::ControllerCreated { controller } = ok(&replies[1]) else {
        panic!("unexpected reply {:?}", replies[1]);
    };
    let controller = *controller;
    let replies = exchange(
        &server,
        &queue,
        vec![
            hello(3),
            request(
                4,
                command(Command::SetInternalController {
                    controller,
                    setting: ControllerSetting::Y(0.9),
                }),
            ),
        ],
        cx,
    );
    ok(&replies[1]);
    cx.update(|cx| {
        let project = AppState::global(cx).project.read(cx).project();
        let xy = project.controller(controller).unwrap();
        assert_eq!(
            xy.kind,
            studio_core::ControllerKind::Xy(studio_core::XySettings { x: 0.5, y: 0.9 })
        );
        assert_eq!((xy.targets[0].output, xy.targets[0].min), (1, 0.2));
    });
}

#[gpui::test]
fn playlist_arrangement_commands_reach_the_app_project(cx: &mut TestAppContext) {
    init(cx);
    let (_dir, server, queue) = start();
    let track = cx.update(|cx| {
        AppState::global(cx)
            .project
            .read(cx)
            .project()
            .playlist
            .tracks[0]
            .id
    });
    let replies = exchange(
        &server,
        &queue,
        vec![
            request(
                1,
                RequestPayload::Hello {
                    protocol_version: PROTOCOL_VERSION,
                },
            ),
            request(
                2,
                RequestPayload::Command(Command::AddTimeMarker {
                    at: studio_core::Tick(384),
                    name: Some("Drop".into()),
                }),
            ),
            request(
                3,
                RequestPayload::Command(Command::SetLoopRegion {
                    start: studio_core::Tick(0),
                    end: studio_core::Tick(768),
                }),
            ),
            request(
                4,
                RequestPayload::Command(Command::SetPlaylistTrack {
                    track,
                    setting: studio_control::PlaylistTrackSetting::Mode(
                        studio_control::TrackModeSpec::Instrument,
                    ),
                }),
            ),
            request(5, RequestPayload::Session(SessionCommand::Undo)),
        ],
        cx,
    );
    let Response::MarkerAdded { marker } = ok(&replies[1]) else {
        panic!("expected marker_added, got {:?}", replies[1]);
    };
    ok(&replies[2]);
    ok(&replies[3]);
    ok(&replies[4]);
    cx.update(|cx| {
        let project = AppState::global(cx).project.read(cx).project();
        assert_eq!(project.playlist.markers[0].id, *marker);
        assert_eq!(
            project.playlist.loop_region.map(|region| region.end),
            Some(studio_core::Tick(768))
        );
        // The undo reverted only the track mode.
        assert_eq!(
            project.playlist.tracks[0].mode,
            studio_core::TrackMode::Normal
        );
    });
}

#[gpui::test]
fn live_edit_patterns_in_sets_where_patterns_open(cx: &mut TestAppContext) {
    init(cx);
    let (_dir, server, queue) = start();
    let pattern = cx.update(|cx| {
        let app = AppState::global(cx);
        let pattern = app.project.read(cx).project().patterns[0].id;
        app.workspace.clone().update(cx, |state, cx| {
            state.set_panel_visible(PanelKind::PianoRoll, false, cx);
        });
        pattern
    });
    let live = |id, command| request(id, RequestPayload::Live(command));
    let replies = exchange(
        &server,
        &queue,
        vec![
            request(
                1,
                RequestPayload::Hello {
                    protocol_version: PROTOCOL_VERSION,
                },
            ),
            live(
                2,
                LiveCommand::SetEditPatternsIn {
                    editor: PatternEditorSpec::PianoRoll,
                    scroll_to_position: Some(false),
                },
            ),
            live(
                3,
                LiveCommand::EditPattern {
                    pattern,
                    alternate: false,
                    at: Some(studio_core::Tick(48)),
                },
            ),
        ],
        cx,
    );
    assert_eq!(ok(&replies[1]), &Response::Done);
    assert_eq!(ok(&replies[2]), &Response::Done);
    cx.update(|cx| {
        let workspace = AppState::global(cx).workspace.read(cx);
        assert_eq!(workspace.edit_patterns_in, PatternEditTarget::PianoRoll);
        assert!(!workspace.scroll_to_position);
        // The default pattern has no piano roll notes, so only the setting
        // opens the piano roll.
        assert!(workspace.panels.is_visible(PanelKind::PianoRoll));
    });
}

#[gpui::test]
fn stutter_pattern_reaches_the_store(cx: &mut TestAppContext) {
    use studio_core::ProcessorKey;
    use studio_plugin::builtin::{STUTTER_ID, StutterPatterns};

    init(cx);
    let (_dir, server, queue) = start();
    let hello = || {
        request(
            1,
            RequestPayload::Hello {
                protocol_version: PROTOCOL_VERSION,
            },
        )
    };
    let add = RequestPayload::Command(Command::AddEffect {
        track: studio_core::MixerTrackIndex(1),
        processor: STUTTER_ID.into(),
        index: None,
    });
    let replies = exchange(&server, &queue, vec![hello(), request(2, add)], cx);
    let Response::EffectAdded { slot } = ok(&replies[1]) else {
        panic!("expected a slot, got {:?}", replies[1]);
    };
    let slot = *slot;
    let time = vec![[0.0, 0.0], [1.0, 0.5]];
    let draw = RequestPayload::Command(Command::SetStutterPattern {
        slot,
        pattern: 2,
        volume: None,
        time: Some(time.iter().map(|point| point.to_vec()).collect()),
    });
    let replies = exchange(&server, &queue, vec![hello(), request(3, draw)], cx);
    ok(&replies[1]);
    cx.update(|cx| {
        let project = AppState::global(cx).project.read(cx).project();
        let config = project.processor(ProcessorKey::Effect(slot)).unwrap();
        let bank = StutterPatterns::from_blob(&config.state.blob).unwrap();
        assert_eq!(bank.get(1).unwrap().time, time);
        assert_eq!(bank.get(0), StutterPatterns::factory().get(0));
    });
}

#[gpui::test]
fn chain_edits_reach_the_store_and_read_back(cx: &mut TestAppContext) {
    use studio_control::{CatalogQuery, ChainOp, ProcessorOwner};
    use studio_core::ProcessorKey;
    use studio_plugin::builtin::{COMPRESSOR_ID, WEAVE_ID};
    use studio_plugin::chain::NodeId;

    init(cx);
    let (_dir, server, queue) = start();
    let hello = || {
        request(
            1,
            RequestPayload::Hello {
                protocol_version: PROTOCOL_VERSION,
            },
        )
    };
    let add = RequestPayload::Command(Command::AddEffect {
        track: studio_core::MixerTrackIndex(1),
        processor: WEAVE_ID.into(),
        index: None,
    });
    let replies = exchange(&server, &queue, vec![hello(), request(2, add)], cx);
    let Response::EffectAdded { slot } = ok(&replies[1]) else {
        panic!("expected a slot, got {:?}", replies[1]);
    };
    let owner = ProcessorOwner::Effect { slot: *slot };
    let ops: Vec<ChainOp> = serde_json::from_value(serde_json::json!([
        {"op": "add", "processor": COMPRESSOR_ID},
        {"op": "connect", "from": 0, "to": 2},
        {"op": "connect", "from": 2, "to": 1},
    ]))
    .unwrap();
    let edit = RequestPayload::Command(Command::EditChain { owner, ops });
    let read = RequestPayload::Catalog(CatalogQuery::Chain { owner });
    let replies = exchange(
        &server,
        &queue,
        vec![hello(), request(3, edit), request(4, read)],
        cx,
    );
    assert_eq!(ok(&replies[1]), &Response::ChainEdited { added: vec![2] });
    let Response::Chain(chain) = ok(&replies[2]) else {
        panic!("expected a chain, got {:?}", replies[2]);
    };
    assert_eq!((chain.nodes.len(), chain.cables.len()), (3, 3));
    cx.update(|cx| {
        let project = AppState::global(cx).project.read(cx).project();
        let node = ProcessorKey::from(owner).with_node(NodeId(2));
        let config = project.processor(node).unwrap();
        assert_eq!(config.processor.as_str(), COMPRESSOR_ID);
    });
}

#[gpui::test]
fn convolver_impulse_reaches_the_store(cx: &mut TestAppContext) {
    use studio_core::ProcessorKey;
    use studio_plugin::ParamId;
    use studio_plugin::builtin::{CONVOLVER_ID, IMPULSE_FILE, ImpulseSettings};

    init(cx);
    let (dir, server, queue) = start();
    let impulse = dir.path().join("impulse.wav");
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: 48_000,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut writer = hound::WavWriter::create(&impulse, spec).unwrap();
    for sample in [20_000_i16, 9_000, -4_000, 1_000] {
        writer.write_sample(sample).unwrap();
    }
    writer.finalize().unwrap();
    let hello = || {
        request(
            1,
            RequestPayload::Hello {
                protocol_version: PROTOCOL_VERSION,
            },
        )
    };
    let add = RequestPayload::Command(Command::AddEffect {
        track: studio_core::MixerTrackIndex(1),
        processor: CONVOLVER_ID.into(),
        index: None,
    });
    let replies = exchange(&server, &queue, vec![hello(), request(2, add)], cx);
    let Response::EffectAdded { slot } = ok(&replies[1]) else {
        panic!("expected a slot, got {:?}", replies[1]);
    };
    let slot = *slot;
    let set = RequestPayload::Command(Command::SetEffectImpulse {
        slot,
        file: Some(impulse.clone()),
        stretch: Some(1.5),
    });
    let replies = exchange(&server, &queue, vec![hello(), request(3, set)], cx);
    ok(&replies[1]);
    cx.update(|cx| {
        let project = AppState::global(cx).project.read(cx).project();
        let config = project.processor(ProcessorKey::Effect(slot)).unwrap();
        let settings = ImpulseSettings::from_blob(&config.state.blob).unwrap();
        assert_eq!(settings.file.as_deref(), Some(impulse.as_path()));
        assert_eq!(settings.stretch, 1.5);
        assert_eq!(config.state.param(ParamId(0)), Some(IMPULSE_FILE as f64));
    });
}

#[gpui::test]
fn prism_wavetable_reaches_the_store(cx: &mut TestAppContext) {
    use studio_control::{ChannelSetting, PrismOscillator, PrismWavetableSpec};
    use studio_core::ProcessorKey;
    use studio_plugin::ParamId;
    use studio_plugin::builtin::{PRISM_ID, PrismWavetables};

    init(cx);
    let (dir, server, queue) = start();
    let table = dir.path().join("table.wav");
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: 48_000,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut writer = hound::WavWriter::create(&table, spec).unwrap();
    for n in 0..2_048 {
        let phase = f64::from(n) / 2_048.0 * std::f64::consts::TAU;
        writer
            .write_sample((phase.sin() * 20_000.0) as i16)
            .unwrap();
    }
    writer.finalize().unwrap();
    let hello = || {
        request(
            1,
            RequestPayload::Hello {
                protocol_version: PROTOCOL_VERSION,
            },
        )
    };
    let add = RequestPayload::Command(Command::AddInstrumentChannel {
        name: None,
        processor: PRISM_ID.into(),
        mixer_track: None,
        preset: None,
    });
    let replies = exchange(&server, &queue, vec![hello(), request(2, add)], cx);
    let Response::ChannelAdded { channel, .. } = ok(&replies[1]) else {
        panic!("expected a channel, got {:?}", replies[1]);
    };
    let channel = *channel;
    let set = RequestPayload::Command(Command::SetChannel {
        channel,
        setting: ChannelSetting::PrismWavetable(PrismWavetableSpec {
            oscillator: PrismOscillator::A,
            file: Some(table.clone()),
        }),
    });
    let replies = exchange(&server, &queue, vec![hello(), request(3, set)], cx);
    ok(&replies[1]);
    cx.update(|cx| {
        let project = AppState::global(cx).project.read(cx).project();
        let config = project.processor(ProcessorKey::Channel(channel)).unwrap();
        let tables = PrismWavetables::from_blob(&config.state.blob).unwrap();
        assert_eq!(tables.a.as_deref(), Some(table.to_string_lossy().as_ref()));
        assert_eq!(tables.b, None);
        assert_eq!(config.state.param(ParamId(1)), Some(10.0));
    });
}

#[gpui::test]
fn templates_list_and_open_over_the_socket(cx: &mut TestAppContext) {
    use studio_control::{BuiltinTemplateSpec, TemplateSpec};

    init(cx);
    let (_dir, server, queue) = start();
    let hello = request(
        1,
        RequestPayload::Hello {
            protocol_version: PROTOCOL_VERSION,
        },
    );
    let list = request(2, RequestPayload::Session(SessionCommand::ListTemplates));
    let new = request(
        3,
        RequestPayload::Session(SessionCommand::NewFromTemplate {
            template: TemplateSpec::Builtin {
                name: BuiltinTemplateSpec::Trap,
            },
            discard_unsaved: false,
        }),
    );
    let replies = exchange(&server, &queue, vec![hello, list, new], cx);
    let Response::Templates { builtin, .. } = ok(&replies[1]) else {
        panic!("expected templates, got {:?}", replies[1]);
    };
    assert_eq!(builtin.len(), 5);
    assert!(matches!(ok(&replies[2]), Response::Done));
    cx.update(|cx| {
        let store = AppState::global(cx).project.read(cx);
        assert!((store.project().tempo.0 - 140.0).abs() < f64::EPSILON);
        assert_eq!(store.path(), None);
        assert!(!store.is_dirty());
    });

    // With unsaved changes the app refuses rather than asking.
    let edit = request(2, RequestPayload::Command(Command::SetTempo { bpm: 150.0 }));
    let again = request(
        3,
        RequestPayload::Session(SessionCommand::NewFromTemplate {
            template: TemplateSpec::Builtin {
                name: BuiltinTemplateSpec::Empty,
            },
            discard_unsaved: false,
        }),
    );
    let hello = request(
        1,
        RequestPayload::Hello {
            protocol_version: PROTOCOL_VERSION,
        },
    );
    let replies = exchange(&server, &queue, vec![hello, edit, again], cx);
    ok(&replies[1]);
    assert_eq!(error_code(&replies[2]), ErrorCode::Unavailable);

    // discard_unsaved drops the changes, for templates and plain new alike.
    let hello = request(
        1,
        RequestPayload::Hello {
            protocol_version: PROTOCOL_VERSION,
        },
    );
    let discard = request(
        2,
        RequestPayload::Session(SessionCommand::NewFromTemplate {
            template: TemplateSpec::Builtin {
                name: BuiltinTemplateSpec::Empty,
            },
            discard_unsaved: true,
        }),
    );
    let edit = request(3, RequestPayload::Command(Command::SetTempo { bpm: 150.0 }));
    let refused = request(
        4,
        RequestPayload::Session(SessionCommand::New {
            name: None,
            discard_unsaved: false,
        }),
    );
    let new = request(
        5,
        RequestPayload::Session(SessionCommand::New {
            name: Some("Fresh".into()),
            discard_unsaved: true,
        }),
    );
    let replies = exchange(
        &server,
        &queue,
        vec![hello, discard, edit, refused, new],
        cx,
    );
    assert!(matches!(ok(&replies[1]), Response::Done));
    ok(&replies[2]);
    assert_eq!(error_code(&replies[3]), ErrorCode::Unavailable);
    assert!(matches!(ok(&replies[4]), Response::Done));
    cx.update(|cx| {
        let store = AppState::global(cx).project.read(cx);
        assert_eq!(store.project().meta.name, "Fresh");
        assert!(!store.is_dirty());
    });
}

#[gpui::test]
fn audio_clip_fades_and_stretch_change_the_live_project(cx: &mut TestAppContext) {
    use studio_control::{ClipStretchSpec, FadeCurveSpec};
    use studio_core::{ClipSource, ClipStretch, FadeCurve, SampleId, Tick};

    init(cx);
    let (_dir, server, queue) = start();
    let clip = cx.update(|cx| {
        AppState::global(cx)
            .project
            .clone()
            .update(cx, |store, cx| {
                let track = store.project().playlist.tracks[0].id;
                let edits = store.audio_clip_edits(
                    SampleId(9_001),
                    std::path::Path::new("/nowhere/take.wav"),
                    track,
                    Tick::ZERO,
                    48_000,
                    48_000,
                );
                for edit in edits {
                    store.apply(edit, cx).unwrap();
                }
                store.project().playlist.clips.last().unwrap().id
            })
    });
    let replies = exchange(
        &server,
        &queue,
        vec![
            request(
                1,
                RequestPayload::Hello {
                    protocol_version: PROTOCOL_VERSION,
                },
            ),
            request(
                2,
                RequestPayload::Command(Command::SetAudioClipFades {
                    clip,
                    fade_in: Some(Tick(24)),
                    fade_out: None,
                    fade_in_curve: Some(FadeCurveSpec::SCurve),
                    fade_out_curve: None,
                }),
            ),
            request(
                3,
                RequestPayload::Command(Command::SetAudioClipStretch {
                    clip,
                    stretch: Some(ClipStretchSpec::Ratio { ratio: 2.0 }),
                    semitones: Some(-3),
                    cents: None,
                    resize: None,
                    reverse: Some(true),
                    varispeed: Some(true),
                    stretch_mode: None,
                    source_bpm: Some(174.0),
                    follow_tempo: None,
                }),
            ),
        ],
        cx,
    );
    assert!(matches!(ok(&replies[1]), Response::AudioClipSet { .. }));
    assert!(matches!(ok(&replies[2]), Response::AudioClipSet { .. }));
    let audio = cx.update(|cx| {
        let project = AppState::global(cx).project.read(cx).project();
        match project.clip(clip).unwrap().source {
            ClipSource::Audio { audio, .. } => audio,
            _ => panic!("still an audio clip"),
        }
    });
    assert_eq!(audio.fade_in, Tick(24));
    assert_eq!(audio.fade_in_curve, FadeCurve::SCurve);
    assert_eq!(audio.pitch_cents, -300);
    assert_eq!(audio.stretch, ClipStretch::Ratio { ppm: 2_000_000 });
    assert!(audio.reverse && audio.varispeed);
    assert_eq!(audio.source_bpm(), Some(studio_core::Bpm(174.0)));
}

#[gpui::test]
fn voice_rules_and_layer_channels_reach_the_store(cx: &mut TestAppContext) {
    use studio_control::{ArpDirectionSpec, ArpSpec, ChannelSetting};

    init(cx);
    let (_dir, server, queue) = start();
    let (kick, hat) = cx.update(|cx| {
        let project = AppState::global(cx).project.read(cx).project();
        (project.channels[0].id, project.channels[2].id)
    });
    let command = |command| RequestPayload::Command(command);
    let set = |channel, setting| command(Command::SetChannel { channel, setting });
    let replies = exchange(
        &server,
        &queue,
        vec![
            request(
                1,
                RequestPayload::Hello {
                    protocol_version: PROTOCOL_VERSION,
                },
            ),
            request(2, set(hat, ChannelSetting::CutBy(2))),
            request(3, set(kick, ChannelSetting::Cut(2))),
            request(4, set(kick, ChannelSetting::Mono(true))),
            request(
                5,
                set(
                    hat,
                    ChannelSetting::Arp(ArpSpec {
                        direction: Some(ArpDirectionSpec::Random),
                        ..ArpSpec::default()
                    }),
                ),
            ),
            request(
                6,
                command(Command::AddLayerChannel {
                    name: Some("Both".into()),
                    children: vec![kick, hat],
                }),
            ),
        ],
        cx,
    );
    for reply in &replies[1..5] {
        ok(reply);
    }
    let Response::ChannelAdded { channel: layer, .. } = ok(&replies[5]) else {
        panic!("unexpected reply {:?}", replies[5]);
    };
    let layer = *layer;
    cx.update(|cx| {
        let project = AppState::global(cx).project.read(cx).project();
        let hat = project.channel(hat).unwrap().voice;
        assert_eq!(hat.cut_by, 2);
        assert_eq!(hat.arp.direction, studio_core::ArpDirection::Random);
        let kick = project.channel(kick).unwrap().voice;
        assert!(kick.mono && kick.cut == 2);
        assert_eq!(project.channel(layer).unwrap().layer_children().len(), 2);
    });
}

#[gpui::test]
fn audio_editor_opens_files_and_visualizer_reads_check_the_slot(cx: &mut TestAppContext) {
    init(cx);
    let (dir, server, queue) = start();
    let wav = dir.path().join("take.wav");
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: 48_000,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut writer = hound::WavWriter::create(&wav, spec).unwrap();
    for frame in 0..4800_i32 {
        writer.write_sample((frame % 200 * 100) as i16).unwrap();
    }
    writer.finalize().unwrap();
    let live = |id, command| request(id, RequestPayload::Live(command));
    let replies = exchange(
        &server,
        &queue,
        vec![
            request(
                1,
                RequestPayload::Hello {
                    protocol_version: PROTOCOL_VERSION,
                },
            ),
            live(2, LiveCommand::OpenAudioEditor { path: wav.clone() }),
            live(3, LiveCommand::DescribeUi),
            live(
                4,
                LiveCommand::OpenAudioEditor {
                    path: dir.path().join("missing.wav"),
                },
            ),
            live(
                5,
                LiveCommand::ReadVisualizer {
                    slot: studio_core::EffectSlotId(u64::MAX),
                    bands: None,
                },
            ),
            live(
                6,
                LiveCommand::ReadEffectMeters {
                    slot: studio_core::EffectSlotId(u64::MAX),
                },
            ),
        ],
        cx,
    );
    let Response::Ui(ui) = ok(&replies[2]) else {
        panic!("expected a ui view, got {:?}", replies[2]);
    };
    assert_eq!(ui.audio_editor_file.as_deref(), Some(wav.as_path()));
    assert!(ui.open_panels.contains(&PanelSpec::AudioEditor), "{ui:?}");
    assert_eq!(error_code(&replies[3]), ErrorCode::InvalidArgument);
    assert_eq!(error_code(&replies[4]), ErrorCode::NotFound);
    assert_eq!(error_code(&replies[5]), ErrorCode::NotFound);
    let request_count =
        cx.update(|cx| AppState::global(cx).workspace.read(cx).audio_editor_request);
    assert_eq!(request_count, 1);
}

/// Takes every command and reports one playing slot.
struct LaunchingEngine {
    sent: std::rc::Rc<std::cell::RefCell<Vec<EngineCommand>>>,
    state: EngineState,
}

impl EngineControl for LaunchingEngine {
    fn send(&mut self, command: EngineCommand) -> Result<(), EngineSendError> {
        self.sent.borrow_mut().push(command);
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
fn launch_requests_reach_the_engine_once_performance_mode_is_on(cx: &mut TestAppContext) {
    let sent = std::rc::Rc::default();
    let track = cx.update(|cx| {
        gpui::init(cx);
        studio_ui::init(cx);
        studio_utils::paths::isolate_config_dir();
        let mut state = EngineState::default();
        let track = studio_core::Project::new_default().playlist.tracks[0].id;
        state.launch.lanes[0] = Some(LaunchLane {
            track,
            playing: Some(LaunchPlaying {
                scene: 1,
                start: Tick::ZERO,
                pass: Tick::ZERO,
                length: Tick(384),
            }),
            queued: Some(LaunchQueued {
                scene: None,
                at: Tick(384),
            }),
        });
        let engine = LaunchingEngine {
            sent: std::rc::Rc::clone(&sent),
            state,
        };
        AppState::init(cx, Some(Box::new(engine)));
        track
    });
    cx.executor().advance_clock(Duration::from_millis(100));
    cx.run_until_parked();
    let (_dir, server, queue) = start();
    let press = |id, track, scene| {
        let launch = LiveCommand::Launch {
            action: LaunchAction::Press,
            track,
            scene,
            quantize: Some(LaunchQuantizeSpec::Beat),
        };
        request(id, RequestPayload::Live(launch))
    };
    let act = |id, action| {
        let launch = LiveCommand::Launch {
            action,
            track: None,
            scene: None,
            quantize: None,
        };
        request(id, RequestPayload::Live(launch))
    };
    let replies = exchange(
        &server,
        &queue,
        vec![
            request(
                1,
                RequestPayload::Hello {
                    protocol_version: PROTOCOL_VERSION,
                },
            ),
            press(2, Some(track), Some(1)),
            request(
                3,
                RequestPayload::Command(Command::SetPerformanceMode {
                    enabled: Some(true),
                    quantize: None,
                }),
            ),
            press(4, Some(track), Some(1)),
            press(5, None, None),
            press(6, None, Some(studio_core::MAX_LAUNCH_SCENES)),
            press(7, Some(PlaylistTrackId(u32::MAX)), Some(0)),
            act(8, LaunchAction::Record),
            request(9, RequestPayload::Live(LiveCommand::DescribeUi)),
            act(10, LaunchAction::Stop),
            act(11, LaunchAction::EndRecord),
        ],
        cx,
    );
    assert_eq!(error_code(&replies[1]), ErrorCode::InvalidArgument);
    assert_eq!(ok(&replies[3]), &Response::Done);
    assert_eq!(error_code(&replies[4]), ErrorCode::InvalidArgument);
    assert_eq!(error_code(&replies[5]), ErrorCode::InvalidArgument);
    assert_eq!(error_code(&replies[6]), ErrorCode::NotFound);
    let Response::Ui(ui) = ok(&replies[8]) else {
        panic!("expected a ui view, got {:?}", replies[8]);
    };
    let launches = ui.performance.as_ref().unwrap();
    assert!(launches.recording);
    assert_eq!(
        (launches.tracks[0].track, launches.tracks[0].scene),
        (track, Some(1))
    );
    assert_eq!(launches.tracks[0].queued.as_ref().unwrap().scene, None);
    // The slot is empty, so the take has nothing to place.
    assert_eq!(
        ok(&replies[10]),
        &Response::ClipsPlaced { clips: Vec::new() }
    );
    let target = LaunchTarget::Slot { track, scene: 1 };
    let sent = sent.borrow();
    let launches: Vec<_> = sent
        .iter()
        .filter(|command| {
            matches!(
                command,
                EngineCommand::Launch { .. } | EngineCommand::StopLaunches { .. }
            )
        })
        .collect();
    assert!(
        matches!(
            launches[..],
            [
                EngineCommand::Launch { target: pressed, quantize: Some(LaunchQuantize::Beat) },
                EngineCommand::StopLaunches { track: None, quantize: None },
            ] if *pressed == target
        ),
        "{launches:?}"
    );
}

/// Writes one second of A3 with a few harmonics.
fn write_voice(path: &std::path::Path) {
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: 48_000,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut writer = hound::WavWriter::create(path, spec).unwrap();
    for frame in 0..48_000_u32 {
        let phase = frame as f32 / 48_000.0 * 220.0 * std::f32::consts::TAU;
        let value: f32 = (1..=5).map(|n| (phase * n as f32).sin() / n as f32).sum();
        writer.write_sample((value * 9_000.0) as i16).unwrap();
    }
    writer.finalize().unwrap();
}

#[gpui::test]
fn pitch_edits_render_into_the_clip_and_open_in_the_editor(cx: &mut TestAppContext) {
    use studio_control::{PitchEditSpec, PitchOpSpec, PitchSpec, SessionCommand};

    init(cx);
    let (dir, server, queue) = start();
    let wav = dir.path().join("vox.wav");
    write_voice(&wav);
    let clip = cx.update(|cx| {
        let store = AppState::global(cx).project.clone();
        store.update(cx, |store, cx| {
            let at = studio_core::Tick(0);
            store.place_audio_file(&wav, 48_000, 48_000, at, "Place", cx)
        })
    });
    let clip = clip.unwrap();
    let edit = |op, clip| {
        let spec = PitchSpec {
            op,
            clip: Some(clip),
            source: None,
            root: None,
            scale: None,
            correction: None,
            transition_ms: None,
            edits: vec![PitchEditSpec {
                semitones: Some(5.0),
                ..Default::default()
            }],
            dir: Some(dir.path().join("out")),
            channel: None,
            name: None,
        };
        RequestPayload::Session(SessionCommand::EditPitch { spec })
    };
    let missing = studio_core::ClipId(u64::MAX);
    let open = |clip, path| RequestPayload::Live(LiveCommand::OpenPitchEditor { clip, path });
    let replies = exchange(
        &server,
        &queue,
        vec![
            request(
                1,
                RequestPayload::Hello {
                    protocol_version: PROTOCOL_VERSION,
                },
            ),
            request(2, edit(PitchOpSpec::Render, clip)),
            request(3, edit(PitchOpSpec::ToMidi, clip)),
            request(4, edit(PitchOpSpec::Render, missing)),
            request(5, open(Some(clip), None)),
            request(6, RequestPayload::Live(LiveCommand::DescribeUi)),
            request(7, open(None, None)),
        ],
        cx,
    );
    let tuned = dir.path().join("out").join("vox tuned.wav");
    let Response::Pitch {
        notes,
        path: Some(path),
        ..
    } = ok(&replies[1])
    else {
        panic!("{:?}", replies[1]);
    };
    assert_eq!(path, &tuned);
    assert!((notes[0].pitch - 62.0).abs() < 0.05, "{notes:?}");
    let Response::Pitch {
        pattern: Some(pattern),
        midi_notes: Some(1),
        ..
    } = ok(&replies[2])
    else {
        panic!("{:?}", replies[2]);
    };
    assert_eq!(error_code(&replies[3]), ErrorCode::NotFound);
    let Response::Ui(ui) = ok(&replies[5]) else {
        panic!("{:?}", replies[5]);
    };
    // The recording, not the render: the edits were saved with the clip.
    assert_eq!(ui.pitch_editor_file.as_deref(), Some(wav.as_path()));
    assert!(ui.open_panels.contains(&PanelSpec::PitchEditor), "{ui:?}");
    assert_eq!(error_code(&replies[6]), ErrorCode::InvalidArgument);
    cx.update(|cx| {
        let store = AppState::global(cx).project.clone();
        let project = store.read(cx).project();
        assert_eq!(studio_core::clip_file(project, clip).unwrap().1, tuned);
        assert!(project.pattern(*pattern).is_some());
        store.update(cx, |store, cx| {
            store.undo(cx);
            store.undo(cx);
            let file = studio_core::clip_file(store.project(), clip).unwrap().1;
            assert_eq!(file, wav);
        });
    });
}

#[gpui::test]
fn a_note_target_reaches_the_store(cx: &mut TestAppContext) {
    use studio_control::ChannelSetting;

    init(cx);
    let (_dir, server, queue) = start();
    let command = |command| RequestPayload::Command(command);
    let replies = exchange(
        &server,
        &queue,
        vec![
            request(
                1,
                RequestPayload::Hello {
                    protocol_version: PROTOCOL_VERSION,
                },
            ),
            request(
                2,
                command(Command::AddInstrumentChannel {
                    name: Some("Melody".into()),
                    processor: studio_plugin::builtin::SYNTH_ID.into(),
                    mixer_track: None,
                    preset: None,
                }),
            ),
        ],
        cx,
    );
    let Response::ChannelAdded { channel, .. } = ok(&replies[1]) else {
        panic!("unexpected reply {:?}", replies[1]);
    };
    let channel = *channel;
    let track = studio_core::MixerTrackIndex(2);
    let replies = exchange(
        &server,
        &queue,
        vec![
            request(
                3,
                RequestPayload::Hello {
                    protocol_version: PROTOCOL_VERSION,
                },
            ),
            request(
                4,
                command(Command::SetChannel {
                    channel,
                    setting: ChannelSetting::NoteTarget(Some(track)),
                }),
            ),
        ],
        cx,
    );
    ok(&replies[1]);
    cx.update(|cx| {
        let project = AppState::global(cx).project.read(cx).project();
        assert_eq!(
            project.channel(channel).unwrap().voice.note_target,
            Some(track)
        );
    });
}

/// A minimal FL Studio 9 file: one sampler channel named `name` at 140 BPM.
fn flp(name: &str) -> Vec<u8> {
    const DWORD: u8 = 128;
    const TEXT: u8 = 192;
    const FL_VERSION: u8 = TEXT + 7;
    const TEMPO: u8 = DWORD + 28;
    const CHANNEL_NEW: u8 = 64;
    const CHANNEL_TYPE: u8 = 21;
    const CHANNEL_NAME: u8 = TEXT;
    let text = |id: u8, value: &str| {
        let mut bytes = vec![id, u8::try_from(value.len() + 1).unwrap()];
        bytes.extend(value.as_bytes());
        bytes.push(0);
        bytes
    };
    let mut events = text(FL_VERSION, "9.0.0");
    events.push(TEMPO);
    events.extend(140_000u32.to_le_bytes());
    events.push(CHANNEL_NEW);
    events.extend(0u16.to_le_bytes());
    events.extend([CHANNEL_TYPE, 0]);
    events.extend(text(CHANNEL_NAME, name));
    let mut file = b"FLhd".to_vec();
    file.extend(6u32.to_le_bytes());
    file.extend(0i16.to_le_bytes());
    file.extend(0u16.to_le_bytes());
    file.extend(96u16.to_le_bytes());
    file.extend(b"FLdt");
    file.extend(u32::try_from(events.len()).unwrap().to_le_bytes());
    file.extend(events);
    file
}

#[gpui::test]
fn import_flp_opens_the_file_untitled_in_the_app(cx: &mut TestAppContext) {
    init(cx);
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("beat.flp");
    std::fs::write(&path, flp("FL kick")).unwrap();
    let payload = |discard_unsaved| {
        RequestPayload::Session(SessionCommand::ImportFlp {
            path: path.clone(),
            discard_unsaved,
        })
    };
    cx.update(|cx| {
        handle(
            RequestPayload::Command(add_synth()),
            &AudioProbes::new(),
            cx,
        );
    });
    let refused = cx.update(|cx| handle(payload(false), &AudioProbes::new(), cx));
    let Handled::Ready(Err(error)) = refused else {
        panic!("an unsaved project must not be replaced");
    };
    assert_eq!(error.code, ErrorCode::Unavailable, "{error:?}");
    let Handled::Later(task) = cx.update(|cx| handle(payload(true), &AudioProbes::new(), cx))
    else {
        panic!("the import reads the file in the background");
    };
    cx.executor().allow_parking();
    let reply = cx.foreground_executor().block_test(task).unwrap();
    let Response::FlpImported { channels, .. } = reply else {
        panic!("expected an import reply, got {reply:?}");
    };
    assert_eq!(channels, 1);
    cx.run_until_parked();
    cx.update(|cx| {
        let store = AppState::global(cx).project.read(cx);
        assert!(store.path().is_none(), "the import stays untitled");
        let project = store.project();
        assert!((project.tempo.0 - 140.0).abs() < 1e-9);
        assert_eq!(project.channels.len(), 1);
        assert_eq!(project.channels[0].name, "FL kick");
    });
}

#[gpui::test]
fn controller_feedback_follows_values_set_over_the_socket(cx: &mut TestAppContext) {
    use studio_control::{EncoderModeSpec, LinkCurveSpec, LinkSourceSpec};
    init(cx);
    let (_dir, server, queue) = start();
    let track = studio_core::MixerTrackIndex(1);
    let hello = |id| {
        request(
            id,
            RequestPayload::Hello {
                protocol_version: PROTOCOL_VERSION,
            },
        )
    };
    let replies = exchange(
        &server,
        &queue,
        vec![
            hello(1),
            request(
                2,
                RequestPayload::Command(Command::LinkController {
                    cc: 7,
                    midi_channel: Some(2),
                    target: AutomationTargetSpec::MixerPan { track }.into(),
                    source: LinkSourceSpec::Cc,
                    min: None,
                    max: None,
                    curve: LinkCurveSpec::Linear,
                    pickup: false,
                    encoder: EncoderModeSpec::Absolute,
                    feedback: true,
                }),
            ),
        ],
        cx,
    );
    ok(&replies[1]);
    let now = Instant::now();
    cx.update(|cx| {
        let links = &AppState::global(cx)
            .project
            .read(cx)
            .project()
            .controller_links;
        assert!(links[0].feedback);
        let first = studio_state::controller_feedback(now, cx);
        assert_eq!(first.len(), 1);
        assert_eq!(first[0].message, [0xb2, 7, 64], "pan starts centered");
    });
    let replies = exchange(
        &server,
        &queue,
        vec![
            hello(3),
            request(
                4,
                RequestPayload::Command(Command::SetMixerTrack {
                    track,
                    setting: MixerSetting::Pan(-1.0),
                }),
            ),
        ],
        cx,
    );
    ok(&replies[1]);
    cx.update(|cx| {
        let moved = studio_state::controller_feedback(now, cx);
        assert_eq!(moved.len(), 1);
        assert_eq!(
            moved[0].message,
            [0xb2, 7, 0],
            "the pan set over MCP goes out"
        );
        assert!(studio_state::controller_feedback(now, cx).is_empty());
    });
}

#[gpui::test]
fn send_and_effect_slot_automation_reaches_the_store(cx: &mut TestAppContext) {
    use studio_control::PointSpec;
    use studio_core::{AutomationTarget, MixerTrackIndex, SlotAutomation};

    init(cx);
    let (_dir, server, queue) = start();
    let (from, to) = (MixerTrackIndex(1), MixerTrackIndex(2));
    let hello = |id| {
        request(
            id,
            RequestPayload::Hello {
                protocol_version: PROTOCOL_VERSION,
            },
        )
    };
    let command = |command| RequestPayload::Command(command);
    let replies = exchange(
        &server,
        &queue,
        vec![
            hello(1),
            request(
                2,
                command(Command::SetMixerSend {
                    track: from,
                    to,
                    level: 1.0,
                    sidechain: None,
                }),
            ),
            request(
                3,
                command(Command::AddEffect {
                    track: to,
                    processor: "openstudio.delay".into(),
                    index: None,
                }),
            ),
        ],
        cx,
    );
    ok(&replies[1]);
    let Response::EffectAdded { slot } = ok(&replies[2]) else {
        panic!("expected a slot, got {:?}", replies[2]);
    };
    let slot = *slot;
    let points = || {
        [0, 96]
            .map(|time| PointSpec {
                time: studio_core::Tick(time),
                value: 0.5,
                curve: None,
                tension: None,
            })
            .to_vec()
    };
    let create = |id, target| {
        request(
            id,
            command(Command::CreateAutomation {
                name: None,
                target,
                points: points(),
                place: None,
                pattern: None,
            }),
        )
    };
    let replies = exchange(
        &server,
        &queue,
        vec![
            hello(4),
            create(5, AutomationTargetSpec::SendLevel { track: from, to }),
            create(6, AutomationTargetSpec::EffectMix { slot }),
            create(7, AutomationTargetSpec::EffectEnabled { slot }),
        ],
        cx,
    );
    for reply in &replies[1..] {
        ok(reply);
    }
    cx.update(|cx| {
        let project = AppState::global(cx).project.read(cx).project();
        let targets: Vec<_> = project
            .automation
            .iter()
            .map(|automation| automation.target)
            .collect();
        assert_eq!(
            targets,
            [
                AutomationTarget::SendLevel { track: from, to },
                AutomationTarget::EffectSlot {
                    slot,
                    param: SlotAutomation::Mix,
                },
                AutomationTarget::EffectSlot {
                    slot,
                    param: SlotAutomation::Enabled,
                },
            ]
        );
    });
}

#[gpui::test]
fn processor_automation_starts_at_the_param_value_and_takes_an_lfo(cx: &mut TestAppContext) {
    use studio_control::{LfoFillSpec, LfoShapeSpec, ProcessorOwner};
    use studio_core::{CurveShape, MixerTrackIndex, Tick};

    init(cx);
    let (_dir, server, queue) = start();
    let hello = |id| {
        request(
            id,
            RequestPayload::Hello {
                protocol_version: PROTOCOL_VERSION,
            },
        )
    };
    let command = |command| RequestPayload::Command(command);
    let replies = exchange(
        &server,
        &queue,
        vec![
            hello(1),
            request(
                2,
                command(Command::AddEffect {
                    track: MixerTrackIndex(1),
                    processor: "openstudio.delay".into(),
                    index: None,
                }),
            ),
        ],
        cx,
    );
    let Response::EffectAdded { slot } = ok(&replies[1]) else {
        panic!("expected a slot, got {:?}", replies[1]);
    };
    let owner = ProcessorOwner::Effect { slot: *slot };
    let replies = exchange(
        &server,
        &queue,
        vec![
            hello(3),
            request(
                4,
                command(Command::CreateAutomation {
                    name: None,
                    target: AutomationTargetSpec::ProcessorParam { owner, param: 0 },
                    points: Vec::new(),
                    place: None,
                    pattern: None,
                }),
            ),
        ],
        cx,
    );
    let Response::AutomationCreated { automation, .. } = ok(&replies[1]) else {
        panic!("expected an envelope, got {:?}", replies[1]);
    };
    let automation = *automation;
    let lfo = LfoFillSpec {
        start: Tick(0),
        end: Tick(192),
        shape: LfoShapeSpec::Saw,
        rate: 1.0,
        amplitude: None,
        center: None,
        phase: None,
        tension: None,
    };
    let replies = exchange(
        &server,
        &queue,
        vec![
            hello(5),
            request(
                6,
                command(Command::SetAutomationPoints {
                    automation,
                    points: Vec::new(),
                    lfo: Some(lfo),
                }),
            ),
        ],
        cx,
    );
    ok(&replies[1]);
    cx.update(|cx| {
        let project = AppState::global(cx).project.read(cx).project();
        let points = &project.automation(automation).unwrap().points;
        // A saw of two cycles (rise, drop, rise, top), then the bar end
        // still at the delay's own value.
        let values: Vec<f32> = points.iter().map(|point| point.value).collect();
        assert_eq!(values[..4], [0.0, 1.0, 0.0, 1.0], "{points:?}");
        assert_eq!(points.len(), 5, "{points:?}");
        assert_eq!(points[4].time, Tick(384), "{points:?}");
        assert!(values[4] > 0.0 && values[4] < 1.0, "{points:?}");
        assert!(points.iter().all(|point| point.shape == CurveShape::Single));
    });
    assert!(undo_steps(cx) >= 3);
}

#[gpui::test]
fn live_ghost_notes_hide_and_show_channels(cx: &mut TestAppContext) {
    init(cx);
    let (_dir, server, queue) = start();
    let channel = cx.update(|cx| AppState::global(cx).project.read(cx).project().channels[0].id);
    let live = |id, command| request(id, RequestPayload::Live(command));
    let replies = exchange(
        &server,
        &queue,
        vec![
            request(
                1,
                RequestPayload::Hello {
                    protocol_version: PROTOCOL_VERSION,
                },
            ),
            live(
                2,
                LiveCommand::SetGhostNotes {
                    show: Some(false),
                    hidden_channels: Some(vec![channel]),
                },
            ),
            live(
                3,
                LiveCommand::SetGhostNotes {
                    show: None,
                    hidden_channels: Some(vec![studio_core::ChannelId(9999)]),
                },
            ),
            live(4, LiveCommand::DescribeUi),
        ],
        cx,
    );
    assert_eq!(ok(&replies[1]), &Response::Done);
    assert!(
        matches!(replies[2].result, Outcome::Error(_)),
        "unknown channels are refused"
    );
    let Response::Ui(ui) = ok(&replies[3]) else {
        panic!("describe_ui answers a ui view");
    };
    assert!(!ui.ghost_notes.show);
    assert_eq!(ui.ghost_notes.hidden_channels, vec![channel]);
}

#[gpui::test]
fn transform_notes_edits_the_live_lane_in_one_undo_step(cx: &mut TestAppContext) {
    use studio_control::{NoteSelection, NoteSpec, NoteTool, WriteMode};
    use studio_core::Tick;
    init(cx);
    let (_dir, server, queue) = start();
    let (channel, pattern) = cx.update(|cx| {
        let project = AppState::global(cx).project.read(cx).project();
        (project.channels[0].id, project.patterns[0].id)
    });
    let hello = || {
        request(
            1,
            RequestPayload::Hello {
                protocol_version: PROTOCOL_VERSION,
            },
        )
    };
    let notes = [60, 64, 67]
        .map(|key| NoteSpec {
            start: Tick(0),
            length: Tick(96),
            key,
            ..Default::default()
        })
        .to_vec();
    exchange(
        &server,
        &queue,
        vec![
            hello(),
            request(
                2,
                RequestPayload::Command(Command::WriteNotes {
                    pattern,
                    channel,
                    notes,
                    mode: WriteMode::ReplaceLane,
                }),
            ),
        ],
        cx,
    );
    let before = undo_steps(cx);
    let replies = exchange(
        &server,
        &queue,
        vec![
            hello(),
            request(
                3,
                RequestPayload::Command(Command::TransformNotes {
                    pattern,
                    channel,
                    selection: NoteSelection::All,
                    filter: Default::default(),
                    tool: NoteTool::Strum {
                        time: Tick(24),
                        tension: 0.0,
                        velocity: 0.0,
                        direction: Default::default(),
                    },
                }),
            ),
        ],
        cx,
    );
    assert!(
        matches!(
            ok(&replies[1]),
            Response::NotesTransformed { changed: 2, .. }
        ),
        "{:?}",
        replies[1]
    );
    assert_eq!(undo_steps(cx), before + 1);
    cx.update(|cx| {
        let project = AppState::global(cx).project.read(cx).project();
        let mut starts: Vec<(u8, u64)> = project.patterns[0]
            .lane(channel)
            .unwrap()
            .notes
            .iter()
            .map(|note| (note.key, note.start.0))
            .collect();
        starts.sort_unstable();
        assert_eq!(starts, [(60, 0), (64, 12), (67, 24)]);
    });
}

#[gpui::test]
fn preset_requests_save_randomize_and_delete_in_the_app(cx: &mut TestAppContext) {
    use studio_control::{PresetChange, PresetSpec, ProcessorOwner, RandomAmountSpec};
    init(cx);
    let (_dir, server, queue) = start();
    let hello = || {
        request(
            1,
            RequestPayload::Hello {
                protocol_version: PROTOCOL_VERSION,
            },
        )
    };
    let add = request(
        2,
        RequestPayload::Command(Command::AddInstrumentChannel {
            name: None,
            processor: SYNTH_ID.into(),
            mixer_track: None,
            preset: None,
        }),
    );
    let replies = exchange(&server, &queue, vec![hello(), add], cx);
    let Response::ChannelAdded { channel, .. } = ok(&replies[1]) else {
        panic!("expected a channel, got {replies:?}");
    };
    let owner = ProcessorOwner::Channel { channel: *channel };
    let before = undo_steps(cx);
    let randomize = request(
        2,
        RequestPayload::Command(Command::RandomizeProcessor {
            owner,
            amount: RandomAmountSpec::Wild,
            seed: Some(11),
        }),
    );
    let save = request(
        3,
        RequestPayload::Session(SessionCommand::SavePreset {
            owner,
            name: "App Live Preset".into(),
            tags: vec!["live".into()],
        }),
    );
    let replies = exchange(&server, &queue, vec![hello(), randomize, save], cx);
    assert!(matches!(ok(&replies[1]), Response::Done), "{replies:?}");
    assert_eq!(undo_steps(cx), before + 1);
    let Response::PresetSaved { path, .. } = ok(&replies[2]) else {
        panic!("expected a saved preset, got {replies:?}");
    };
    let saved = studio_project::load_preset(path).unwrap();
    cx.update(|cx| {
        let project = AppState::global(cx).project.read(cx).project();
        let config = project.channel(*channel).unwrap().processor().unwrap();
        assert_eq!(saved.config.state.params.len(), config.state.params.len());
        for (saved, live) in saved.config.state.params.iter().zip(&config.state.params) {
            assert_eq!(saved.id, live.id);
            assert!(
                (saved.value - live.value).abs() < 1e-9,
                "{saved:?} {live:?}"
            );
        }
    });
    assert_eq!(saved.tags, ["live"]);
    let delete = request(
        2,
        RequestPayload::Session(SessionCommand::EditPreset {
            preset: PresetSpec::File { path: path.clone() },
            change: PresetChange::Delete,
        }),
    );
    let replies = exchange(&server, &queue, vec![hello(), delete], cx);
    assert!(matches!(ok(&replies[1]), Response::Done), "{replies:?}");
    assert!(!path.exists());
}

#[gpui::test]
fn edit_audio_file_points_the_live_clip_at_the_result(cx: &mut TestAppContext) {
    use studio_control::SampleTargetSpec;
    use studio_core::{SampleTarget, Tick, target_sample};
    use studio_media::edit::{AudioDoc, load_audio, save_wav};

    init(cx);
    cx.executor().allow_parking();
    let dir = tempfile::tempdir().unwrap();
    let (take, output) = (dir.path().join("take.wav"), dir.path().join("out.wav"));
    let ramp: Vec<f32> = (0..4_800).map(|frame| frame as f32 / 4_800.0).collect();
    let doc = AudioDoc {
        sample_rate: 48_000,
        planes: vec![ramp.clone()],
    };
    save_wav(&doc, &take).unwrap();
    let store = cx.update(|cx| AppState::global(cx).project.clone());
    let clip = store
        .update(cx, |store, cx| {
            store.place_audio_file(&take, 4_800, 48_000, Tick::ZERO, "Place", cx)
        })
        .unwrap();
    let steps = undo_steps(cx);
    let playing = |cx: &mut TestAppContext| {
        store.read_with(cx, |store, _| {
            target_sample(store.project(), SampleTarget::Clip(clip)).unwrap()
        })
    };

    let (jobs, queue) = async_channel::bounded(1);
    let server = ControlServer::start(dir.path().join("control.sock"), jobs).unwrap();
    cx.update(|cx| super::pump(queue, cx));
    let stream = UnixStream::connect(&server.path).unwrap();
    let edit = |output: Option<&std::path::Path>| {
        let spec = serde_json::json!({
            "output": output,
            "ops": [{ "op": "reverse" }],
            "replace": { "clip": clip },
        });
        RequestPayload::Session(SessionCommand::EditAudioFile(
            serde_json::from_value(spec).unwrap(),
        ))
    };
    let requests = vec![
        request(
            1,
            RequestPayload::Hello {
                protocol_version: PROTOCOL_VERSION,
            },
        ),
        request(2, edit(Some(&output))),
        // An unsaved project has no Samples folder to choose a name in.
        request(3, edit(None)),
    ];
    let (done, replies) = mpsc::channel();
    thread::spawn(move || done.send(client(stream, requests)));
    let started = Instant::now();
    let replies = loop {
        cx.run_until_parked();
        if let Ok(replies) = replies.try_recv() {
            break replies;
        }
        assert!(started.elapsed() < DEADLINE, "pump timed out");
        thread::sleep(IDLE);
    };
    ok(&replies[1]);
    error_code(&replies[2]);
    assert_eq!(playing(cx), output);
    assert_eq!(undo_steps(cx), steps + 1);
    let reversed: Vec<f32> = ramp.iter().rev().copied().collect();
    assert_eq!(load_audio(&output).unwrap().planes, [reversed]);
    assert_eq!(load_audio(&take).unwrap().planes, [ramp]);

    // The command alone points it back.
    let back = RequestPayload::Command(Command::ReplaceSample {
        target: SampleTargetSpec::Clip(clip),
        sample: take.clone(),
    });
    let (_dir, server, queue) = start();
    let hello = RequestPayload::Hello {
        protocol_version: PROTOCOL_VERSION,
    };
    let replies = exchange(
        &server,
        &queue,
        vec![request(1, hello), request(2, back)],
        cx,
    );
    ok(&replies[1]);
    assert_eq!(playing(cx), take);
}

/// Answers one request the way the main thread does, slow ones included.
async fn answer(payload: serde_json::Value, cx: &mut TestAppContext) -> Response {
    let payload = serde_json::from_value(payload).unwrap();
    match cx.update(|cx| handle(payload, &Default::default(), cx)) {
        Handled::Ready(reply) => reply,
        Handled::Later(task) => task.await,
    }
    .unwrap_or_else(|error| panic!("{error:?}"))
}

#[gpui::test]
async fn chops_and_resamples_reach_the_store(cx: &mut TestAppContext) {
    init(cx);
    let dir = tempfile::tempdir().unwrap();
    let source = serde_json::json!({
        "from": "file",
        "path": std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/packs/Loops/Break - 140 BPM.wav")
            .canonicalize()
            .unwrap(),
    });
    let session = |body: serde_json::Value| serde_json::json!({ "session": body });
    let found = answer(
        session(serde_json::json!({"op": "analyze_audio", "source": source})),
        cx,
    )
    .await;
    assert!(matches!(found, Response::AudioAnalyzed(view) if !view.onsets.is_empty()));
    let before = undo_steps(cx);
    let chopped = answer(
        session(serde_json::json!({
            "op": "chop_audio", "source": source, "slicing": {"mode": "grid", "slices": 4}
        })),
        cx,
    )
    .await;
    let Response::AudioChopped {
        channel, slices, ..
    } = chopped
    else {
        panic!("{chopped:?}");
    };
    assert_eq!(slices.len(), 4);
    assert_eq!(undo_steps(cx), before + 1);
    let written = answer(
        serde_json::json!({"command": {"op": "chop_pattern", "channel": channel, "length": 384}}),
        cx,
    )
    .await;
    let Response::ChopsWritten { pattern, .. } = written else {
        panic!("{written:?}");
    };
    let unheard = undo_steps(cx);
    let heard = answer(
        session(serde_json::json!({
            "op": "audio_to_midi", "source": source, "mode": "drums"
        })),
        cx,
    )
    .await;
    let Response::AudioToMidi {
        pattern: beat,
        parts,
    } = heard
    else {
        panic!("{heard:?}");
    };
    assert!(!parts.is_empty());
    assert_eq!(undo_steps(cx), unheard + 1);
    cx.update(|cx| {
        let project = AppState::global(cx).project.read(cx).project();
        let lane = project.pattern(beat).unwrap().lane(parts[0].channel);
        assert!(!lane.unwrap().notes.is_empty());
    });
    let track = cx.update(|cx| {
        let project = AppState::global(cx).project.read(cx).project();
        project.playlist.tracks[0].id
    });
    answer(
        serde_json::json!({"command": {"op": "place_pattern_clips", "clips": [
            {"track": track, "pattern": pattern, "start": 38_400}
        ]}}),
        cx,
    )
    .await;
    let bounced = answer(
        session(serde_json::json!({
            "op": "resample",
            "source": {"from": "channel", "channel": channel},
            "range": {"ticks": {"start": 38_400, "end": 38_784}},
            "mode": "replace",
            "dir": dir.path(),
        })),
        cx,
    )
    .await;
    let Response::Resampled {
        path,
        peak,
        clip: Some(clip),
        replaced,
        ..
    } = bounced
    else {
        panic!("{bounced:?}");
    };
    assert!(path.is_file() && peak > 0.01);
    assert_eq!(replaced.len(), 1);
    assert_eq!(undo_steps(cx), before + 5);
    cx.update(|cx| {
        let project = AppState::global(cx).project.read(cx).project();
        assert_eq!(project.clip(clip).unwrap().start, studio_core::Tick(38_400));
        assert!(project.clip(replaced[0]).is_none());
    });
}
