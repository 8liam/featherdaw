#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "tests"
)]

//! `mix_analyze` with a genre: rap core parts stay centered, faders keep
//! their level, the master aims at the genre's loudness and an existing
//! sidechain duck silences the kick and 808 masking hint.

mod common;

use std::f32::consts::TAU;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use studio_compose::Genre;
use studio_control::{ChannelSetting, Command, PatternClipSpec, Response, apply};
use studio_core::{MixerTrackIndex, Project, Tick};
use studio_mixassist::config::genre_mode::FADER_FLOOR;
use studio_mixassist::{Band, MixAnalyzeRequest, MixAnalyzeResponse, mix_analyze};
use studio_plugin::Registry;
use studio_plugin::builtin::COMPRESSOR_ID;

const STEPS: usize = 16;
const TICKS_PER_BAR: u64 = 384;
const KICK: MixerTrackIndex = MixerTrackIndex(1);
const BASS: MixerTrackIndex = MixerTrackIndex(2);
const SNAP: u16 = 3;
const HAT: u16 = 4;
const KEYS: u16 = 5;

/// A quieter loudness than jerk's, given explicitly.
const EXPLICIT_LUFS: f32 = -16.0;

fn run(project: &mut Project, command: Command) -> Response {
    apply(project, command).unwrap().response
}

/// A long low sine, like an 808.
fn eight_oh_eight(dir: &Path) -> PathBuf {
    let frames = common::RATE as usize;
    let samples: Vec<f32> = (0..frames)
        .map(|frame| {
            let t = frame as f32 / common::RATE as f32;
            (t * 50.0 * TAU).sin() * 0.95 * (-t * 1.5).exp()
        })
        .collect();
    common::write(dir, "808.wav", &samples)
}

fn channel(project: &mut Project, name: &str, sample: PathBuf, insert: u16, every: usize) {
    let Response::ChannelAdded { channel, .. } = run(
        project,
        Command::AddSamplerChannel {
            name: Some(name.to_owned()),
            sample,
            mixer_track: Some(MixerTrackIndex(insert)),
            root_key: None,
        },
    ) else {
        panic!("no channel");
    };
    run(
        project,
        Command::SetChannel {
            channel,
            setting: ChannelSetting::Volume(1.25),
        },
    );
    let pattern = project.patterns[0].id;
    run(
        project,
        Command::SetSteps {
            pattern,
            channel,
            steps: (0..STEPS).map(|step| step % every == 0).collect(),
            velocity: Some(1.0),
        },
    );
}

/// Kick, 808, a snap made of noise (it classes as a hat or perc), a hat and
/// keys on every step, each on its own insert, optionally with the 808 ducking under the kick.
fn beat(dir: &Path, sidechain: bool) -> Project {
    let mut project = Project::new_default();
    channel(&mut project, "Kick", common::kick(dir), KICK.0, 4);
    channel(&mut project, "808", eight_oh_eight(dir), BASS.0, 8);
    channel(&mut project, "Snap", common::hat(dir), SNAP, 8);
    channel(&mut project, "Hat", common::hat(dir), HAT, 2);
    channel(&mut project, "Keys", common::tone(dir), KEYS, 1);
    if sidechain {
        run(
            &mut project,
            Command::AddEffect {
                track: BASS,
                processor: COMPRESSOR_ID.to_owned(),
                index: None,
            },
        );
        run(
            &mut project,
            Command::SetMixerSend {
                track: KICK,
                to: BASS,
                level: 1.0,
                sidechain: Some(true),
            },
        );
    }
    let pattern = project.patterns[0].id;
    let track = project.playlist.tracks[0].id;
    run(
        &mut project,
        Command::PlacePatternClips {
            clips: (0..4)
                .map(|bar| PatternClipSpec {
                    track,
                    pattern,
                    start: Tick(bar * TICKS_PER_BAR),
                    length: None,
                })
                .collect(),
        },
    );
    project
}

fn analyze(project: &Project, genre: Option<Genre>) -> MixAnalyzeResponse {
    let registry = Arc::new(Registry::with_builtins());
    let request = MixAnalyzeRequest {
        genre,
        measure_sample_rate: Some(common::RATE),
        ..MixAnalyzeRequest::default()
    };
    let analyzed = mix_analyze(project, registry, &request).unwrap();
    eprintln!("{}", analyzed.summary);
    analyzed
}

fn pan(analyzed: &MixAnalyzeResponse, track: u16) -> f32 {
    analyzed
        .report
        .tracks
        .iter()
        .find(|t| t.track == track)
        .unwrap()
        .pan_after
}

fn low_hint(analyzed: &MixAnalyzeResponse) -> bool {
    analyzed
        .report
        .masking
        .iter()
        .any(|hint| hint.band == Band::Low && hint.tracks == [KICK.0, BASS.0])
}

#[test]
fn jerk_keeps_the_snap_centered_and_aims_at_its_loudness() {
    let dir = tempfile::tempdir().unwrap();
    let project = beat(dir.path(), false);

    let generic = analyze(&project, None);
    assert_ne!(
        pan(&generic, SNAP),
        0.0,
        "the generic rules spread the snap"
    );
    assert!(low_hint(&generic), "kick and 808 mask without a duck");

    let jerk = analyze(&project, Some(Genre::Jerk));
    assert_eq!(pan(&jerk, SNAP), 0.0, "snap stays centered in jerk");
    assert_eq!(pan(&jerk, KICK.0), 0.0);
    assert_eq!(pan(&jerk, BASS.0), 0.0);
    assert_ne!(pan(&jerk, HAT), 0.0, "hats still spread");
    for track in &jerk.report.tracks {
        assert!(
            track.volume_after >= FADER_FLOOR - f32::EPSILON,
            "{} fader {}",
            track.name,
            track.volume_after
        );
    }
    let target = Genre::Jerk.mix_target().loudness_lufs;
    let reached = jerk.report.master_after.loudness_lufs.unwrap();
    assert!(
        (reached - target).abs() <= 1.5,
        "jerk master {reached} LUFS, target {target}"
    );
    let generic_lufs = generic.report.master_after.loudness_lufs.unwrap();
    assert!(reached > generic_lufs + 2.0, "{reached} vs {generic_lufs}");
    assert!(!jerk.report.master_after.clipping);

    let explicit = MixAnalyzeRequest {
        genre: Some(Genre::Jerk),
        target_lufs: Some(EXPLICIT_LUFS),
        measure_sample_rate: Some(common::RATE),
        ..MixAnalyzeRequest::default()
    };
    let quieter = mix_analyze(&project, Arc::new(Registry::with_builtins()), &explicit).unwrap();
    let quieter_lufs = quieter.report.master_after.loudness_lufs.unwrap();
    assert!(
        quieter_lufs < reached - 2.0,
        "an explicit target wins: {quieter_lufs} vs {reached}"
    );
    assert_eq!(pan(&quieter, SNAP), 0.0, "the genre still centers the snap");
}

#[test]
fn an_existing_sidechain_duck_silences_kick_and_808_masking() {
    let dir = tempfile::tempdir().unwrap();
    let project = beat(dir.path(), true);
    for genre in [None, Some(Genre::Jerk)] {
        let analyzed = analyze(&project, genre);
        assert!(!low_hint(&analyzed), "{genre:?} flags a ducked 808");
        assert!(
            analyzed.report.notes.iter().any(|n| n.contains("ducks")),
            "{genre:?}: {:?}",
            analyzed.report.notes
        );
    }
}

/// A peak controller from the kick on the Output of a Floorline on the 808
/// ducks it too, so the masking hint goes.
#[test]
fn a_peak_controller_duck_silences_kick_and_808_masking() {
    use studio_core::{
        AutomationTarget, Controller, ControllerKind, EffectSlot, PeakSettings, ProcessorKey,
        TargetLink,
    };
    use studio_plugin::builtin::FLOORLINE_ID;
    use studio_plugin::{ParamId, ProcessorConfig, ProcessorId};

    /// Floorline's Output parameter.
    const OUTPUT: ParamId = ParamId(10);

    let dir = tempfile::tempdir().unwrap();
    let mut project = beat(dir.path(), false);
    let slot = project.allocate_effect_slot_id();
    project.mixer.tracks[usize::from(BASS.0)]
        .effects
        .push(EffectSlot::new(
            slot,
            ProcessorConfig::new(ProcessorId::new(FLOORLINE_ID)),
        ));
    let id = project.allocate_controller_id();
    let mut controller = Controller::new(
        id,
        "Duck",
        ControllerKind::Peak(PeakSettings {
            base: 0.667,
            volume: -0.25,
            ..PeakSettings::new(KICK)
        }),
    );
    controller
        .targets
        .push(TargetLink::full(AutomationTarget::Processor {
            owner: ProcessorKey::Effect(slot),
            param: OUTPUT,
        }));
    project.controllers.push(controller);
    let analyzed = analyze(&project, None);
    assert!(!low_hint(&analyzed), "a peak controller duck is flagged");
}
