//! Local sample library tools: folders, browse, filtered search, analysis.

use std::collections::BTreeMap;
use std::path::PathBuf;

use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};
use studio_analysis::{Analysis, BatchOutcome, Mode, Playback, SampleClass, analyze_folder};
use studio_control::{LibraryQuery, RequestPayload};
use studio_library::{EntryKind, SearchQuery};

use super::registry::{Effect, ToolRegistry, ToolResult};
use crate::backend::Studio;
use crate::config::{
    ANALYZE_FAILED_SHOWN, ANALYZE_LOG_EVERY, SEARCH_CANDIDATE_LIMIT, SEARCH_DEFAULT_LIMIT,
    SEARCH_MAX_LIMIT,
};
use crate::error::ToolError;
use crate::paths::{check_in_library, library_roots};

/// Sample class filter.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[allow(missing_docs)]
pub enum ClassFilter {
    Kick,
    Snare,
    Clap,
    Hat,
    Cymbal,
    Perc,
    Bass,
    Tonal,
    Vocal,
    Fx,
    Loop,
}

impl ClassFilter {
    fn matches(self, class: SampleClass) -> bool {
        let wanted = match self {
            Self::Kick => SampleClass::Kick,
            Self::Snare => SampleClass::Snare,
            Self::Clap => SampleClass::Clap,
            Self::Hat => SampleClass::Hat,
            Self::Cymbal => SampleClass::Cymbal,
            Self::Perc => SampleClass::Perc,
            Self::Bass => SampleClass::Bass,
            Self::Tonal => SampleClass::Tonal,
            Self::Vocal => SampleClass::Vocal,
            Self::Fx => SampleClass::Fx,
            Self::Loop => SampleClass::Loop,
        };
        wanted == class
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
    /// Sample class from audio analysis.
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
    /// Musical key.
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
        if self
            .class
            .is_some_and(|class| !class.matches(analysis.class))
        {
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
            let Some(key) = analysis.key else {
                return false;
            };
            let mode = match filter.mode {
                ModeFilter::Major => Mode::Major,
                ModeFilter::Minor => Mode::Minor,
            };
            let same = |tonic: u8, found: Mode| tonic == filter.root.value() && found == mode;
            let relative = key.relative();
            let direct = same(key.tonic.0, key.mode);
            let related = filter.relative.unwrap_or(true) && same(relative.tonic.0, relative.mode);
            if !direct && !related {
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

/// Short analysis summary for search results.
fn summary(analysis: &Analysis) -> Value {
    json!({
        "class": analysis.class,
        "playback": analysis.playback,
        "bpm": analysis.tempo.map(|tempo| tempo.bpm),
        "key": analysis.key.map(|key| key.to_string()),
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
            "no library folders are set up; add one in the openstudio browser first".into(),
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
    let (analysis, cached) = studio.analysis_cache()?.get_or_analyze(&path)?;
    Ok(json!({"path": path, "cached": cached, "analysis": analysis}))
}

/// Registers the library tools.
pub fn register(registry: &mut ToolRegistry) {
    registry.add_plain(
        "library_folders",
        "Folders the user added to the openstudio browser. All sounds come from these; nothing is downloaded.",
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
         snare, clap, hat, cymbal, perc, bass, tonal, vocal, fx, loop), one-shot or loop, tempo \
         range and key. Analysis filters only see analyzed files; run analyze_folder first. \
         Returns absolute paths for add_sampler_channel.",
        Effect::Read,
        search,
    );
    registry.add::<AnalyzeFolderArgs, _>(
        "analyze_folder",
        "Analyze every audio file in a library folder (or all of them): class, one-shot or loop, \
         tempo, key, loudness. Results are cached, so a second run is fast. Can take minutes on \
         a large library.",
        Effect::Read,
        analyze,
    );
    registry.add::<PathArgs, _>(
        "sample_analysis",
        "Full analysis of one library audio file: duration, peak, RMS and loudness, tempo, key, \
         class, one-shot or loop, spectral features. Every estimate is a heuristic.",
        Effect::Read,
        sample_analysis,
    );
}
