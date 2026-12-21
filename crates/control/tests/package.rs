#![allow(
    clippy::panic,
    clippy::expect_used,
    clippy::unwrap_used,
    reason = "test"
)]

//! Zipped packages and templates through the headless session.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use studio_control::*;
use studio_core::{MixerTrackIndex, Tick};
use studio_plugin::Registry;
use studio_plugin::builtin::CONVOLVER_ID;

const RATE: u32 = 48_000;
const BAR: u64 = 384;

fn write_wav(path: &Path, seconds: f32, hz: f32, decay: f32) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: RATE,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut writer = hound::WavWriter::create(path, spec).unwrap();
    for frame in 0..(seconds * RATE as f32) as u32 {
        let t = frame as f32 / RATE as f32;
        let value = (t * hz * std::f32::consts::TAU).sin() * (-t * decay).exp();
        writer.write_sample((value * 20_000.0) as i16).unwrap();
    }
    writer.finalize().unwrap();
}

fn session() -> Session {
    Session::new(Arc::new(Registry::with_builtins()))
}

fn handle(session: &mut Session, payload: RequestPayload) -> Response {
    session
        .handle(payload)
        .unwrap_or_else(|error| panic!("{error}"))
}

fn command(session: &mut Session, command: Command) -> Response {
    handle(session, RequestPayload::Command(command))
}

fn request(session: &mut Session, command: SessionCommand) -> Response {
    handle(session, RequestPayload::Session(command))
}

/// Renders the song to `path` and returns the file's bytes and peak.
fn render(session: &mut Session, path: PathBuf) -> (Vec<u8>, f32) {
    let spec = RenderSpec {
        path: path.clone(),
        sample_rate: None,
        format: None,
        bit_depth: None,
        tail: None,
        range: None,
        mp3_kbps: None,
        ogg_quality: None,
        dither: None,
        level: None,
        pattern: None,
    };
    let Response::Rendered(report) = request(session, SessionCommand::Render(spec)) else {
        panic!("render");
    };
    assert!(report.skipped_samples.is_empty(), "{report:?}");
    (std::fs::read(path).unwrap(), report.peak)
}

/// A song with a sampler channel, an audio clip and a convolver on the
/// master that plays an impulse file, all from `lib`.
fn build(session: &mut Session, lib: &Path) {
    let kick = lib.join("drums/kick.wav");
    let tone = lib.join("loops/tone.wav");
    let impulse = lib.join("irs/room.wav");
    write_wav(&kick, 0.3, 60.0, 12.0);
    write_wav(&tone, 1.0, 330.0, 2.0);
    write_wav(&impulse, 0.2, 1_000.0, 30.0);
    let Response::ChannelAdded { channel, .. } = command(
        session,
        Command::AddSamplerChannel {
            name: None,
            sample: kick,
            mixer_track: None,
            root_key: None,
        },
    ) else {
        panic!("channel");
    };
    let pattern = session.project().patterns[0].id;
    command(
        session,
        Command::SetSteps {
            pattern,
            channel,
            steps: [true, false, false, false].repeat(4),
            velocity: Some(1.0),
        },
    );
    let track = session.project().playlist.tracks[0].id;
    let other = session.project().playlist.tracks[1].id;
    command(
        session,
        Command::PlacePatternClips {
            clips: vec![PatternClipSpec {
                track,
                pattern,
                start: Tick::ZERO,
                length: None,
            }],
        },
    );
    command(
        session,
        Command::PlaceAudioClip {
            track: other,
            sample: tone,
            start: Tick(BAR),
            length: None,
            mixer_track: None,
        },
    );
    let Response::EffectAdded { slot } = command(
        session,
        Command::AddEffect {
            track: MixerTrackIndex::MASTER,
            processor: CONVOLVER_ID.into(),
            index: None,
        },
    ) else {
        panic!("effect");
    };
    command(
        session,
        Command::SetEffectImpulse {
            slot,
            file: Some(impulse),
            stretch: None,
        },
    );
}

#[test]
fn a_package_renders_the_same_after_the_originals_move() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    let lib = root.join("lib");
    let mut original = session();
    build(&mut original, &lib);
    let (before, peak) = render(&mut original, root.join("before.wav"));
    assert!(peak > 0.01, "render is silent");

    let zip = root.join("song.zip");
    let Response::PackageExported { files, missing, .. } = request(
        &mut original,
        SessionCommand::ExportPackage { path: zip.clone() },
    ) else {
        panic!("export");
    };
    assert_eq!(files, 3);
    assert!(missing.is_empty(), "{missing:?}");

    std::fs::rename(&lib, root.join("moved")).unwrap();
    let mut reopened = session();
    let Response::Opened {
        path,
        missing_samples,
    } = request(
        &mut reopened,
        SessionCommand::OpenPackage {
            path: zip.clone(),
            dir: None,
        },
    )
    else {
        panic!("open");
    };
    assert_eq!(path, root.join("song/song.osp"));
    assert!(missing_samples.is_empty());
    assert_eq!(reopened.path(), Some(path.as_path()));
    let (after, _) = render(&mut reopened, root.join("after.wav"));
    assert_eq!(before, after, "the package renders differently");

    // A second unpack into the same folder is refused.
    let mut again = session();
    let refused = again.handle(RequestPayload::Session(SessionCommand::OpenPackage {
        path: zip,
        dir: None,
    }));
    assert!(refused.is_err());
}

#[test]
fn package_paths_must_be_absolute_zips() {
    let mut session = session();
    for path in ["song.zip", "/tmp/song.osp"] {
        let result = session.handle(RequestPayload::Session(SessionCommand::ExportPackage {
            path: PathBuf::from(path),
        }));
        assert!(
            matches!(result, Err(ControlError::Invalid(Invalid::PackagePath(_)))),
            "{path}"
        );
    }
    let result = session.handle(RequestPayload::Session(SessionCommand::OpenPackage {
        path: std::env::temp_dir().join("song.zip"),
        dir: Some(PathBuf::from("relative")),
    }));
    assert!(matches!(
        result,
        Err(ControlError::Invalid(Invalid::PackageFolder(_)))
    ));
}

#[test]
fn templates_list_open_and_save() {
    let dir = tempfile::tempdir().unwrap();
    let templates = dir.path().join("templates");
    let mut session = session().with_templates_dir(templates.clone());
    let Response::Templates { builtin, user } =
        request(&mut session, SessionCommand::ListTemplates)
    else {
        panic!("list");
    };
    assert_eq!(builtin.len(), 5);
    assert_eq!(builtin[2].id, BuiltinTemplateSpec::Trap);
    assert!(user.is_empty());

    request(
        &mut session,
        SessionCommand::NewFromTemplate {
            template: TemplateSpec::Builtin {
                name: BuiltinTemplateSpec::House,
            },
            discard_unsaved: false,
        },
    );
    assert!((session.project().tempo.0 - 124.0).abs() < f64::EPSILON);
    assert_eq!(session.path(), None);
    assert!(!session.is_dirty());

    command(&mut session, Command::SetTempo { bpm: 126.0 });
    let Response::TemplateSaved { path, .. } = request(
        &mut session,
        SessionCommand::SaveTemplate {
            name: "Deep house".into(),
        },
    ) else {
        panic!("save");
    };
    assert_eq!(path, templates.join("Deep house.osp"));
    // Saving a template leaves the project's own file and dirty flag alone.
    assert!(session.is_dirty());
    let unsaved = session.handle(RequestPayload::Session(SessionCommand::NewFromTemplate {
        template: TemplateSpec::Builtin {
            name: BuiltinTemplateSpec::Empty,
        },
        discard_unsaved: false,
    }));
    assert!(matches!(unsaved, Err(ControlError::UnsavedNew)));

    let mut fresh = Session::new(Arc::new(Registry::with_builtins())).with_templates_dir(templates);
    request(
        &mut fresh,
        SessionCommand::NewFromTemplate {
            template: TemplateSpec::User {
                name: "Deep house".into(),
            },
            discard_unsaved: false,
        },
    );
    assert!((fresh.project().tempo.0 - 126.0).abs() < f64::EPSILON);
    let bad = fresh.handle(RequestPayload::Session(SessionCommand::SaveTemplate {
        name: "../x".into(),
    }));
    assert!(bad.is_err());
    let missing = fresh.handle(RequestPayload::Session(SessionCommand::NewFromTemplate {
        template: TemplateSpec::User {
            name: "Nope".into(),
        },
        discard_unsaved: false,
    }));
    assert!(missing.is_err());
}
