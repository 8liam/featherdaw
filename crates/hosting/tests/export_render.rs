//! Renders hosted CLAP, VST3 and Audio Unit plugins through the WAV export
//! path, the way the app exports.
//!
//! Set `FEATHERDAW_TEST_PLUGINS` to a folder with the clack examples
//! (`clack-plugin-polysynth.clap`, `clack-plugin-gain.clap`) and the VST3
//! SDK examples (`note-expression-synth.vst3`, `adelay.vst3`,
//! `again.vst3`). Skipped otherwise. The Audio Unit tests use Apple's
//! built-in units and run on macOS whenever the variable is set.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    reason = "test"
)]

use std::path::{Path, PathBuf};
use std::sync::Arc;

use studio_core::{
    Channel, Clip, ClipSource, EffectSlot, MixerTrackIndex, Note, PatternLane, Project, SamplePool,
    Tick,
};
use studio_engine::config::MAX_BLOCK_FRAMES;
use studio_engine::{ExportOptions, export_wav};
use studio_host_common::{PluginDescriptor, PluginFormat};
use studio_hosting::{CatalogEntry, PluginCatalog, registry_with_plugins};
use studio_plugin::{
    ProcessSetup, ProcessorConfig, ProcessorId, ProcessorState, Registry, builtin,
};
use studio_project::compile_offline_hosted;

const RATE: u32 = 48_000;
const BAR: u64 = 384;
const INSERT: MixerTrackIndex = MixerTrackIndex(1);
const SETUP: ProcessSetup = ProcessSetup {
    sample_rate: RATE,
    max_block_frames: MAX_BLOCK_FRAMES,
};
/// Effects get their first parameter set to this share of its default, so
/// unity-gain defaults still change the signal.
const PARAM_SCALE: f64 = 0.25;
/// Smallest difference RMS that counts as "the effect changed the signal".
const MIN_DIFFERENCE: f32 = 0.005;
/// Smallest peak that counts as sound.
const MIN_PEAK: f32 = 0.01;

fn folder() -> Option<PathBuf> {
    std::env::var_os("FEATHERDAW_TEST_PLUGINS").map(PathBuf::from)
}

/// Scans the test folder in this process, plus the system Audio Units.
fn catalog(dir: &Path) -> PluginCatalog {
    let clap = studio_host_clap::find_plugins(&[dir.to_path_buf()])
        .into_iter()
        .map(|path| (PluginFormat::Clap, studio_host_clap::scan_file(&path), path));
    let vst3 = studio_host_vst3::find_plugins(&[dir.to_path_buf()])
        .into_iter()
        .map(|path| (PluginFormat::Vst3, studio_host_vst3::scan_file(&path), path));
    let mut entries: Vec<CatalogEntry> = clap
        .chain(vst3)
        .map(|(format, result, path)| CatalogEntry {
            format,
            path,
            modified: 0,
            result: result.map_err(|error| error.reason),
        })
        .collect();
    entries.push(CatalogEntry {
        format: PluginFormat::Au,
        path: PathBuf::new(),
        modified: 0,
        result: Ok(studio_host_au::list_plugins()),
    });
    PluginCatalog { entries }
}

/// The plugin of `format` whose name or id is `key`.
fn find<'a>(catalog: &'a PluginCatalog, format: PluginFormat, key: &str) -> &'a PluginDescriptor {
    catalog
        .plugins()
        .find(|plugin| plugin.format == format && (plugin.format_id == key || plugin.name == key))
        .unwrap_or_else(|| {
            let names: Vec<_> = catalog.plugins().map(|p| (&p.name, &p.format_id)).collect();
            panic!("{} {key} not found in {names:?}", format.label())
        })
}

/// One bar of notes on insert 1 from `instrument`, placed once.
fn project(instrument: ProcessorConfig) -> Project {
    let mut project = Project::new_default();
    let id = project.allocate_channel_id();
    let mut channel = Channel::instrument(id, "Instrument", instrument);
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

fn with_effect(mut project: Project, effect: ProcessorConfig) -> Project {
    let slot = project.allocate_effect_slot_id();
    project.mixer.tracks[usize::from(INSERT.0)]
        .effects
        .push(EffectSlot::new(slot, effect));
    project
}

/// Exports like the app and returns the left channel.
fn render(project: &Project, registry: &Arc<Registry>, path: &Path) -> Vec<f32> {
    let (song, commands, host) =
        compile_offline_hosted(project, &SamplePool::new(), Arc::clone(registry), SETUP);
    assert!(!commands.is_empty(), "no processors were created");
    export_wav(&song, commands, RATE, &ExportOptions::default(), path).expect("export");
    drop(host);
    let mut reader = hound::WavReader::open(path).expect("open");
    let samples: Vec<i32> = reader.samples().collect::<Result<_, _>>().expect("samples");
    samples
        .iter()
        .step_by(2)
        .map(|sample| *sample as f32 / f32::from(i16::MAX))
        .collect()
}

fn peak(samples: &[f32]) -> f32 {
    samples.iter().fold(0.0, |peak, s| peak.max(s.abs()))
}

fn rms(samples: &[f32]) -> f32 {
    let sum: f64 = samples.iter().map(|s| f64::from(*s) * f64::from(*s)).sum();
    (sum / samples.len().max(1) as f64).sqrt() as f32
}

/// A config for `plugin` with its first parameter moved off its default.
fn moved_config(registry: &Registry, plugin: &PluginDescriptor) -> ProcessorConfig {
    let id = plugin.processor_id();
    let instance = registry
        .get(&id)
        .expect("registered")
        .create_prepared(&ProcessorState::default(), &SETUP)
        .expect("instance");
    let mut config = ProcessorConfig::new(id);
    if let Some(param) = instance.controller.params().first() {
        let value = if param.default > param.min {
            param.min + (param.default - param.min) * PARAM_SCALE
        } else {
            param.min + (param.max - param.min) * PARAM_SCALE
        };
        config.state.set_param(param.id, Some(value));
    }
    config
}

fn instrument_case(registry: &Arc<Registry>, plugin: &PluginDescriptor, dir: &Path) {
    let samples = render(
        &project(ProcessorConfig::new(plugin.processor_id())),
        registry,
        &dir.join(format!("{}.wav", plugin.name)),
    );
    let (peak, rms) = (peak(&samples), rms(&samples));
    eprintln!(
        "{} instrument {}: peak {peak:.4} rms {rms:.4} frames {}",
        plugin.format.label(),
        plugin.name,
        samples.len()
    );
    assert!(peak > MIN_PEAK, "{} is silent", plugin.name);
}

fn effect_case(registry: &Arc<Registry>, plugin: &PluginDescriptor, dir: &Path) {
    let dry_project = project(ProcessorConfig::new(ProcessorId::new(builtin::SYNTH_ID)));
    let dry = render(&dry_project, registry, &dir.join("dry.wav"));
    let wet_project = with_effect(dry_project, moved_config(registry, plugin));
    let wet = render(
        &wet_project,
        registry,
        &dir.join(format!("{}.wav", plugin.name)),
    );
    let difference = rms(&dry.iter().zip(&wet).map(|(a, b)| a - b).collect::<Vec<_>>());
    eprintln!(
        "{} effect {}: dry peak {:.4} rms {:.4} | wet peak {:.4} rms {:.4} | difference rms {difference:.4}",
        plugin.format.label(),
        plugin.name,
        peak(&dry),
        rms(&dry),
        peak(&wet),
        rms(&wet),
    );
    assert!(peak(&wet) > MIN_PEAK, "{} is silent", plugin.name);
    assert!(
        difference > MIN_DIFFERENCE,
        "{} did not change the signal",
        plugin.name
    );
}

fn setup() -> Option<(PluginCatalog, Arc<Registry>, tempfile::TempDir)> {
    let Some(dir) = folder() else {
        eprintln!("FEATHERDAW_TEST_PLUGINS not set, skipped");
        return None;
    };
    let catalog = catalog(&dir);
    let registry = Arc::new(registry_with_plugins(&catalog, None));
    Some((catalog, registry, tempfile::tempdir().expect("temp dir")))
}

#[test]
fn clap_plugins_render_through_export() {
    let Some((catalog, registry, out)) = setup() else {
        return;
    };
    let synth = find(
        &catalog,
        PluginFormat::Clap,
        "org.rust-audio.clack.polysynth",
    );
    instrument_case(&registry, synth, out.path());
    let gain = find(&catalog, PluginFormat::Clap, "org.rust-audio.clack.gain");
    effect_case(&registry, gain, out.path());
}

#[test]
fn vst3_plugins_render_through_export() {
    let Some((catalog, registry, out)) = setup() else {
        return;
    };
    instrument_case(
        &registry,
        find(&catalog, PluginFormat::Vst3, "Note Expression Synth"),
        out.path(),
    );
    effect_case(
        &registry,
        find(&catalog, PluginFormat::Vst3, "ADelay"),
        out.path(),
    );
    effect_case(
        &registry,
        find(&catalog, PluginFormat::Vst3, "AGain VST3"),
        out.path(),
    );
}

#[cfg(target_os = "macos")]
#[test]
fn audio_units_render_through_export() {
    let Some((catalog, registry, out)) = setup() else {
        return;
    };
    let dls = find(&catalog, PluginFormat::Au, "aumu:0x646c7320:appl");
    instrument_case(&registry, dls, out.path());
    effect_case(
        &registry,
        find(&catalog, PluginFormat::Au, "aufx:dely:appl"),
        out.path(),
    );
}
