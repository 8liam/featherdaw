//! Renders a held synth note under a mixer volume automation ramp through
//! the WAV export path, and checks that the level rises.

use std::path::Path;
use std::sync::Arc;

use studio_core::{
    Automation, AutomationTarget, Channel, Clip, ClipSource, MixerAutomation, MixerTrackIndex,
    Note, PatternLane, Project, SamplePool, Tick,
};
use studio_engine::config::MAX_BLOCK_FRAMES;
use studio_engine::{ExportOptions, export_wav};
use studio_plugin::{ProcessSetup, ProcessorConfig, ProcessorId, Registry, builtin};
use studio_project::compile_offline;

const RATE: u32 = 48_000;
const BAR: u64 = 384;
const BARS: u64 = 4;
const INSERT: MixerTrackIndex = MixerTrackIndex(1);
/// Envelope value for unity gain: mixer volume spans 0 to 2.
const UNITY: f32 = 0.5;

/// A synth chord held for four bars on insert 1, with insert 1's volume
/// ramping from silence to unity over the same four bars.
fn automated_project() -> Project {
    let mut project = Project::new_default();
    let id = project.allocate_channel_id();
    let mut channel = Channel::instrument(
        id,
        "Synth",
        ProcessorConfig::new(ProcessorId::new(builtin::SYNTH_ID)),
    );
    channel.mixer_track = INSERT;
    project.channels.push(channel);
    let notes = [48, 55, 60]
        .into_iter()
        .map(|key| Note {
            id: project.allocate_note_id(),
            start: Tick::ZERO,
            length: Tick(BAR * BARS),
            key,
            velocity: 0.8,
            pan: 0.0,
            muted: false,
            expr: Default::default(),
        })
        .collect();
    project.patterns[0]
        .lanes
        .push(PatternLane { channel: id, notes });
    let pattern_clip = Clip {
        id: project.allocate_clip_id(),
        track: project.playlist.tracks[0].id,
        start: Tick::ZERO,
        length: Tick(BAR * BARS),
        source: ClipSource::Pattern {
            pattern: project.patterns[0].id,
            offset: Tick::ZERO,
        },
        muted: false,
    };
    project.playlist.clips.push(pattern_clip);

    let automation_id = project.allocate_automation_id();
    let target = AutomationTarget::MixerTrack {
        track: INSERT,
        param: MixerAutomation::Volume,
    };
    let mut automation = Automation::flat(automation_id, "Volume", target, 0.0, Tick(BAR * BARS));
    automation.points[1].value = UNITY;
    project.automation.push(automation);
    let automation_clip = Clip {
        id: project.allocate_clip_id(),
        track: project.playlist.tracks[1].id,
        start: Tick::ZERO,
        length: Tick(BAR * BARS),
        source: ClipSource::Automation {
            automation: automation_id,
            offset: Tick::ZERO,
        },
        muted: false,
    };
    project.playlist.clips.push(automation_clip);
    project
}

/// Exports like the app does and returns the left channel as floats.
#[allow(clippy::expect_used, reason = "test helper")]
fn render(project: &Project, path: &Path) -> Vec<f32> {
    let setup = ProcessSetup {
        sample_rate: RATE,
        max_block_frames: MAX_BLOCK_FRAMES,
    };
    let registry = Arc::new(Registry::with_builtins());
    let (song, processors) = compile_offline(project, &SamplePool::new(), registry, setup);
    export_wav(&song, processors, RATE, &ExportOptions::default(), path).expect("export");
    let mut reader = hound::WavReader::open(path).expect("open");
    let samples: Vec<i32> = reader.samples().collect::<Result<_, _>>().expect("samples");
    samples
        .iter()
        .step_by(2)
        .map(|sample| *sample as f32 / f32::from(i16::MAX))
        .collect()
}

fn rms(samples: &[f32]) -> f32 {
    let sum: f64 = samples.iter().map(|s| f64::from(*s) * f64::from(*s)).sum();
    (sum / samples.len().max(1) as f64).sqrt() as f32
}

#[test]
#[allow(clippy::expect_used, reason = "test")]
fn a_mixer_volume_ramp_makes_the_level_rise() {
    let dir = tempfile::tempdir().expect("temp dir");
    let project = automated_project();
    let samples = render(&project, &dir.path().join("ramp.wav"));
    // Four bars at the default tempo; one window per bar.
    let beats_per_second = project.tempo.0 / 60.0;
    let bar_frames = (f64::from(RATE) * 4.0 / beats_per_second) as usize;
    assert!(
        samples.len() >= bar_frames * BARS as usize,
        "render too short"
    );
    let windows: Vec<f32> = samples
        .chunks(bar_frames)
        .take(BARS as usize)
        .map(rms)
        .collect();
    eprintln!("rms per bar: {windows:?}");
    assert!(windows[BARS as usize - 1] > 0.01, "the synth is silent");
    for pair in windows.windows(2) {
        assert!(pair[1] > pair[0] * 1.2, "level did not rise: {windows:?}");
    }
}
