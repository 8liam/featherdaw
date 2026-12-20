//! Local sample library tools: folders, browse, filtered search, analysis.

use std::collections::BTreeMap;
use std::path::PathBuf;

use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};
use studio_analysis::{
    Analysis, BatchOutcome, KeyEstimate, Mode, Playback, SampleClass, analyze_folder,
};
use studio_control::{LibraryQuery, RequestPayload};
use studio_library::{EntryKind, SearchQuery};

use super::registry::{Effect, ToolRegistry, ToolResult};
use crate::backend::Studio;
use crate::config::{
    ANALYZE_FAILED_SHOWN, ANALYZE_LOG_EVERY, NOTES_PER_OCTAVE, SEARCH_CANDIDATE_LIMIT,
    SEARCH_DEFAULT_LIMIT, SEARCH_MAX_LIMIT,
};
use crate::error::ToolError;
use crate::paths::{check_in_library, library_roots};

/// Sample class filter. A family name also matches its members: `hat` takes
/// open hats, `perc` rims, `bass` 808s, `vocal` chants, `fx` risers, and
/// `loop` anything that plays as a loop.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[allow(missing_docs)]
pub enum ClassFilter {
    Kick,
    Snare,
    Clap,
    Hat,
    OpenHat,
    Cymbal,
    Rim,
    Perc,
    Bass,
    #[serde(rename = "808")]
    Bass808,
    Tonal,
    Vocal,
    Chant,
    Fx,
    Riser,
    Loop,
}

impl ClassFilter {
    fn matches(self, analysis: &Analysis) -> bool {
        let class = analysis.class;
        match self {
            Self::Kick => class == SampleClass::Kick,
            Self::Snare => class == SampleClass::Snare,
            Self::Clap => class == SampleClass::Clap,
            Self::Hat => matches!(class, SampleClass::Hat | SampleClass::OpenHat),
            Self::OpenHat => class == SampleClass::OpenHat,
            Self::Cymbal => class == SampleClass::Cymbal,
            Self::Rim => class == SampleClass::Rim,
            Self::Perc => matches!(class, SampleClass::Perc | SampleClass::Rim),
            Self::Bass => matches!(class, SampleClass::Bass | SampleClass::Bass808),
            Self::Bass808 => class == SampleClass::Bass808,
            Self::Tonal => class == SampleClass::Tonal,
            Self::Vocal => matches!(class, SampleClass::Vocal | SampleClass::Chant),
            Self::Chant => class == SampleClass::Chant,
            Self::Fx => matches!(class, SampleClass::Fx | SampleClass::Riser),
            Self::Riser => class == SampleClass::Riser,
            Self::Loop => class == SampleClass::Loop || analysis.playback == Playback::Loop,
        }
    }
}

/// One-shot or loop filter.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum PlaybackFilter {
    /// A single hit or phrase.
    OneShot,
    /// A rhythmic passage meant to repeat.
    Loop,
}

/// Major or minor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ModeFilter {
    /// Major.
    Major,
    /// Minor.
    Minor,
}

/// Musical key filter.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct KeyFilter {
    /// Tonic such as "A", "F#" or "Bb".
    pub root: studio_compose::PitchClass,
    /// Major or minor.
    pub mode: ModeFilter,
    /// Also accept the relative key (C major for A minor); defaults to true.
    #[serde(default)]
    pub relative: Option<bool>,
}

/// Arguments of `search_samples`.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SearchArgs {
    /// Words that must all appear in the file name or folder path, such as "kick 808".
    /// Omit to filter the whole library by analysis only.
    #[serde(default)]
    pub text: Option<String>,
    /// Sample class: from file and folder names (snares/, Open Hat 2.wav) when they name
    /// one, else from the audio. Family names include their members.
    #[serde(default)]
    pub class: Option<ClassFilter>,
    /// One-shot or loop.
    #[serde(default)]
    pub playback: Option<PlaybackFilter>,
    /// Lowest tempo, for loops.
    #[serde(default)]
    pub bpm_min: Option<f32>,
    /// Highest tempo, for loops.
    #[serde(default)]
    pub bpm_max: Option<f32>,
    /// Musical key. Loops match on their key, one-shots on their root pitch.
    #[serde(default)]
    pub key: Option<KeyFilter>,
    /// Most results, up to 200; defaults to 50.
    #[serde(default)]
    pub limit: Option<usize>,
    /// Scan the library folders again first, to pick up new files.
    #[serde(default)]
    pub rescan: bool,
}

impl SearchArgs {
    fn needs_analysis(&self) -> bool {
        self.class.is_some()
            || self.playback.is_some()
            || self.bpm_min.is_some()
            || self.bpm_max.is_some()
            || self.key.is_some()
    }

    fn accepts(&self, analysis: &Analysis) -> bool {
        if self.class.is_some_and(|class| !class.matches(analysis)) {
            return false;
        }
        let playback = match analysis.playback {
            Playback::OneShot => PlaybackFilter::OneShot,
            Playback::Loop => PlaybackFilter::Loop,
        };
        if self.playback.is_some_and(|wanted| wanted != playback) {
            return false;
        }
        if self.bpm_min.is_some() || self.bpm_max.is_some() {
            let Some(tempo) = analysis.tempo else {
                return false;
            };
            let low = self.bpm_min.unwrap_or(f32::MIN);
            let high = self.bpm_max.unwrap_or(f32::MAX);
            if !(low..=high).contains(&tempo.bpm) {
                return false;
            }
        }
        if let Some(filter) = &self.key {
            let mode = match filter.mode {
                ModeFilter::Major => Mode::Major,
                ModeFilter::Minor => Mode::Minor,
            };
            let wanted = KeyEstimate {
                tonic: studio_analysis::PitchClass(filter.root.value()),
                mode,
                confidence: 0.0,
            };
            let relative_ok = filter.relative.unwrap_or(true);
            let Some(found) = key_or_root(analysis) else {
                return false;
            };
            let fits = match found {
                KeyOrRoot::Key(key) => {
                    let same = |a: KeyEstimate| a.tonic == wanted.tonic && a.mode == wanted.mode;
                    same(key) || (relative_ok && same(key.relative()))
                }
                KeyOrRoot::Root(class) => {
                    class == wanted.tonic.0 || (relative_ok && class == wanted.relative().tonic.0)
                }
            };
            if !fits {
                return false;
            }
        }
        true
    }
}

/// Arguments of `analyze_folder`.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AnalyzeFolderArgs {
    /// Folder inside the library; omit to analyze every library folder.
    #[serde(default)]
    pub path: Option<PathBuf>,
}

/// Arguments that name one library file or folder.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PathArgs {
    /// Absolute path inside a library folder.
    pub path: PathBuf,
}

/// What a sample's key filter compares against.
enum KeyOrRoot {
    /// A loop's key.
    Key(KeyEstimate),
    /// A one-shot's root pitch class, C = 0.
    Root(u8),
}

/// Loops have a key; one-shots have a root pitch instead.
fn key_or_root(analysis: &Analysis) -> Option<KeyOrRoot> {
    match analysis.playback {
        Playback::Loop => analysis.key.map(KeyOrRoot::Key),
        Playback::OneShot => analysis
            .root_pitch
            .as_ref()
            .map(|root| KeyOrRoot::Root(root.midi % NOTES_PER_OCTAVE)),
    }
}

/// The key, shown for loops only: a one-shot's key guess is noise.
fn loop_key(analysis: &Analysis) -> Option<KeyEstimate> {
    analysis.key.filter(|_| analysis.playback == Playback::Loop)
}

/// Short analysis summary for search results.
fn summary(analysis: &Analysis) -> Value {
    json!({
        "class": analysis.class,
        "class_source": analysis.class_source,
        "playback": analysis.playback,
        "bpm": analysis.tempo.map(|tempo| tempo.bpm),
        "key": loop_key(analysis).map(|key| key.to_string()),
        "root_pitch": analysis.root_pitch,
        "duration_secs": analysis.duration_secs,
        "loudness_lufs": analysis.loudness_lufs,
        "peak_dbfs": analysis.peak_dbfs,
    })
}

fn search(studio: &mut Studio, args: SearchArgs) -> ToolResult {
    let limit = args
        .limit
        .unwrap_or(SEARCH_DEFAULT_LIMIT)
        .clamp(1, SEARCH_MAX_LIMIT);
    let text = args.text.clone().unwrap_or_default();
    let candidates: Vec<(String, PathBuf)> = {
        let library = studio.library(args.rescan)?;
        library
            .index
            .search(&SearchQuery { text }, SEARCH_CANDIDATE_LIMIT)
            .into_iter()
            .filter_map(|id| library.index.entry(id))
            .filter(|entry| matches!(entry.kind, EntryKind::Audio(_)))
            .map(|entry| (entry.name.clone(), entry.path.clone()))
            .collect()
    };
    let cache = studio.analysis_cache()?;
    let mut results = Vec::new();
    let mut unanalyzed = 0usize;
    let mut matched = 0usize;
    for (name, path) in candidates {
        let analysis = cache.get(&path).ok().flatten();
        match &analysis {
            Some(found) if !args.accepts(found) => continue,
            None if args.needs_analysis() => {
                unanalyzed += 1;
                continue;
            }
            _ => {}
        }
        matched += 1;
        if results.len() < limit {
            results.push(json!({
                "name": name,
                "path": path,
                "analysis": analysis.as_ref().map(summary),
            }));
        }
    }
    let mut result = json!({
        "results": results,
        "matched": matched,
        "truncated": matched > limit,
    });
    if unanalyzed > 0 {
        result["unanalyzed"] = json!(unanalyzed);
        result["hint"] = json!(
            "Some files have no analysis yet and were left out. Run analyze_folder, then search again."
        );
    }
    Ok(result)
}

fn analyze(studio: &mut Studio, args: AnalyzeFolderArgs) -> ToolResult {
    let config = studio.library_config()?;
    let roots = match args.path {
        Some(path) => vec![check_in_library(&path, &config)?],
        None => library_roots(&config),
    };
    if roots.is_empty() {
        return Err(ToolError::Arguments(
            "no library folders are set up; add one in the FeatherDAW browser first".into(),
        ));
    }
    let cache = studio.analysis_cache()?.clone();
    let mut classes: BTreeMap<String, usize> = BTreeMap::new();
    let (mut analyzed, mut cached, mut failed) = (0usize, 0usize, Vec::new());
    for root in &roots {
        tracing::info!(folder = %root.display(), "analyzing library folder");
        let report = analyze_folder(&cache, root, |progress| {
            if let Some(analysis) = progress.analysis {
                let class = serde_json::to_value(analysis.class)
                    .ok()
                    .and_then(|value| value.as_str().map(str::to_owned))
                    .unwrap_or_default();
                *classes.entry(class).or_default() += 1;
            }
            if progress.done % ANALYZE_LOG_EVERY == 0 || progress.done == progress.total {
                tracing::info!(
                    done = progress.done,
                    total = progress.total,
                    "analysis progress"
                );
            }
            if progress.outcome == BatchOutcome::Failed {
                tracing::debug!(path = %progress.path.display(), "analysis failed");
            }
        })?;
        analyzed += report.analyzed;
        cached += report.cached;
        failed.extend(report.failed);
    }
    let shown: Vec<Value> = failed
        .iter()
        .take(ANALYZE_FAILED_SHOWN)
        .map(|(path, reason)| json!({"path": path, "reason": reason}))
        .collect();
    Ok(json!({
        "folders": roots,
        "analyzed": analyzed,
        "cached": cached,
        "failed": failed.len(),
        "failed_examples": shown,
        "classes": classes,
    }))
}

fn sample_analysis(studio: &mut Studio, args: PathArgs) -> ToolResult {
    let config = studio.library_config()?;
    let path = check_in_library(&args.path, &config)?;
    let (mut analysis, cached) = studio.analysis_cache()?.get_or_analyze(&path)?;
    analysis.key = loop_key(&analysis);
    Ok(json!({"path": path, "cached": cached, "analysis": analysis}))
}

/// Registers the library tools.
pub fn register(registry: &mut ToolRegistry) {
    registry.add_plain(
        "library_folders",
        "Folders the user added to the FeatherDAW browser. All sounds come from these; nothing is downloaded.",
        Effect::Read,
        |studio| {
            let payload = RequestPayload::Library(LibraryQuery::Folders);
            Ok(serde_json::to_value(studio.request(payload)?)?)
        },
    );
    registry.add::<PathArgs, _>(
        "browse_library",
        "Subfolders and audio files of a folder inside the library.",
        Effect::Read,
        |studio, args| {
            let payload = RequestPayload::Library(LibraryQuery::Browse { path: args.path });
            Ok(serde_json::to_value(studio.request(payload)?)?)
        },
    );
    registry.add::<SearchArgs, _>(
        "search_samples",
        "Find audio files in the user's library by name words and by analysis: class (kick, \
         snare, clap, hat, open_hat, cymbal, rim, perc, bass, 808, tonal, vocal, chant, fx, \
         riser, loop), one-shot or loop, tempo range and key. Class comes from file and folder \
         names when they name one (class_source path), else from the audio; hat also matches \
         open_hat, perc rim, bass 808, vocal chant, fx riser. Loops report a key; one-shots \
         report root_pitch (midi, name, hz, cents, confidence) instead and match a key filter \
         by root note. Analysis filters only see analyzed files; run analyze_folder first. \
         Returns absolute paths for add_sampler_channel.",
        Effect::Read,
        search,
    );
    registry.add::<AnalyzeFolderArgs, _>(
        "analyze_folder",
        "Analyze every audio file in a library folder (or all of them): class, one-shot or loop, \
         tempo, key or root pitch, loudness. Results are cached, so a second run is fast. Can take minutes on \
         a large library.",
        Effect::Read,
        analyze,
    );
    registry.add::<PathArgs, _>(
        "sample_analysis",
        "Full analysis of one library audio file: duration, peak, RMS and loudness, tempo, \
         class (class_source path or audio, audio_class), one-shot or loop, spectral features. \
         Loops get a key; one-shots get root_pitch (midi 60 = C4, hz, cents, confidence) and a \
         null key. Pass root_pitch.midi as root_key to add_sampler_channel or set_channel so the \
         sample plays in tune. Every estimate is a heuristic.",
        Effect::Read,
        sample_analysis,
    );
}
