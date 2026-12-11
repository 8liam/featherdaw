//! Renders a project with the built-in synth and delay through the WAV export
//! path, the same way the app exports.

use std::path::Path;
use std::sync::Arc;

use studio_core::{
    Channel, Clip, ClipSource, EffectSlot, MixerTrackIndex, Note, PatternLane, Project, SamplePool,
    Tick,
};
use studio_engine::config::MAX_BLOCK_FRAMES;
use studio_engine::{ExportOptions, export_wav};
use studio_plugin::{ProcessSetup, ProcessorConfig, ProcessorId, Registry, builtin};
use studio_project::compile_offline;

const RATE: u32 = 48_000;
const BAR: u64 = 384;
const INSERT: MixerTrackIndex = MixerTrackIndex(1);

/// One bar of synth notes on insert 1, placed once in the playlist.
fn synth_project() -> Project {
    let mut project = Project::new_default();
    let id = project.allocate_channel_id();
    let mut channel = Channel::instrument(
        id,
        "Synth",
        ProcessorConfig::new(ProcessorId::new(builtin::SYNTH_ID)),
    );
    channel.mixer_track = INSERT;
    project.channels.push(channel);
    let notes = [60, 64, 67, 72]
        .into_iter()
        .enumerate()
        .map(|(beat, key)| Note {
            id: project.allocate_note_id(),
            start: Tick(beat as u64 * 96),
            length: Tick(48),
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
    let clip = Clip {
        id: project.allocate_clip_id(),
        track: project.playlist.tracks[0].id,
        start: Tick::ZERO,
        length: Tick(BAR),
        source: ClipSource::Pattern {
            pattern: project.patterns[0].id,
            offset: Tick::ZERO,
        },
        muted: false,
    };
    project.playlist.clips.push(clip);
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
    assert!(!processors.is_empty());
    export_wav(&song, processors, RATE, &ExportOptions::default(), path).expect("export");
    let mut reader = hound::WavReader::open(path).expect("open");
    let samples: Vec<i32> = reader.samples().collect::<Result<_, _>>().expect("samples");
    samples
        .iter()
        .step_by(2)
        .map(|sample| *sample as f32 / f32::from(i16::MAX))
        .collect()
}

fn peak(samples: &[f32]) -> f32 {
    samples
        .iter()
        .fold(0.0, |peak, sample| peak.max(sample.abs()))
}

fn rms(samples: &[f32]) -> f32 {
    let sum: f64 = samples.iter().map(|s| f64::from(*s) * f64::from(*s)).sum();
    (sum / samples.len().max(1) as f64).sqrt() as f32
}

#[test]
fn the_synth_renders_and_the_delay_changes_it() {
    let dir = tempfile::tempdir().expect("temp dir");
    let dry_project = synth_project();
    let dry = render(&dry_project, &dir.path().join("dry.wav"));

    let mut wet_project = dry_project.clone();
    let slot = wet_project.allocate_effect_slot_id();
    wet_project.mixer.tracks[usize::from(INSERT.0)]
        .effects
        .push(EffectSlot::new(
            slot,
            ProcessorConfig::new(ProcessorId::new(builtin::DELAY_ID)),
        ));
    let wet = render(&wet_project, &dir.path().join("wet.wav"));

    let (dry_peak, dry_rms) = (peak(&dry), rms(&dry));
    let (wet_peak, wet_rms) = (peak(&wet), rms(&wet));
    let difference = rms(&dry.iter().zip(&wet).map(|(a, b)| a - b).collect::<Vec<_>>());
    // The last note ends at beat 3.5; at 130 BPM that is about 1.62 s.
    let tail = (RATE as f32 * 1.75) as usize;
    let (dry_tail, wet_tail) = (rms(&dry[tail..]), rms(&wet[tail..]));
    eprintln!(
        "dry: peak {dry_peak:.4} rms {dry_rms:.4} tail rms {dry_tail:.5} | \
         delay: peak {wet_peak:.4} rms {wet_rms:.4} tail rms {wet_tail:.5} | \
         difference rms {difference:.4} | frames {}",
        dry.len()
    );
    assert!(dry_peak > 0.05 && dry_rms > 0.01, "the synth is silent");
    assert!(dry_peak < 1.0, "the synth clips");
    assert_eq!(dry.len(), wet.len());
    assert!(difference > 0.005, "the delay did not change the signal");
    assert!(wet_tail > dry_tail * 4.0, "no echoes after the last note");
}
