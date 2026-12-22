//! Rebuilds songs in a reference track's style.
//!
//! [`analyze_reference`] runs the song analyzer on a reference audio file
//! (cached by path, size and modification time) and derives a
//! [`StyleProfile`] with a confidence per field. [`plan_from_reference`]
//! turns the profile into a staged `CommandPlan` of existing control
//! commands: tempo, palette presets, patterns per section from the compose
//! generators, the arrangement and a master chain. [`compare_to_reference`]
//! analyzes a render and scores it against the profile, with suggestions
//! phrased as tool calls.
//!
//! Style, not copy: the tempo, key, chord loop, groove, structure, sound
//! roles and mix targets carry over; melodies are generated anew and the
//! reference audio never enters the project.

mod cache;
mod compare;
pub mod config;
mod error;
mod notes;
mod plan;
mod profile;
mod types;

use std::path::Path;
use std::sync::Arc;

use studio_analysis::song::SongAnalysis;
use studio_core::Project;
use studio_plugin::Registry;

pub use cache::analyze_cached;
pub use compare::{SlotParam, Targets, compare_profiles, targets};
pub use error::ReferenceError;
pub use plan::{Planned, loudness_of, plan_from_reference, render};
pub use profile::{clean_drums, key_name, numeral, profile_from_analysis, summary};
pub use types::*;

/// Analyzes `path` (from the cache when unchanged) and derives its profile
/// with `overrides` applied.
pub fn analyze_reference(
    path: &Path,
    overrides: &Overrides,
) -> Result<(Arc<SongAnalysis>, StyleProfile), ReferenceError> {
    let (analysis, _) = analyze_cached(path)?;
    let profile = profile_from_analysis(&analysis, overrides)?;
    Ok((analysis, profile))
}

/// `analyze_reference` as the tool's response.
pub fn analyze(request: &AnalyzeRequest) -> Result<AnalyzeResponse, ReferenceError> {
    let (analysis, profile) = analyze_reference(&request.path, &request.overrides)?;
    Ok(AnalyzeResponse {
        summary: summary(&profile),
        profile,
        analysis: analysis.as_ref().clone(),
    })
}

/// Plans a song on `project` in the style of the request's reference.
/// Returns the response and the project the plan leads to.
pub fn plan(
    project: &Project,
    registry: Arc<Registry>,
    request: &PlanRequest,
) -> Result<(PlanResponse, Project), ReferenceError> {
    let (_, profile) = analyze_reference(&request.path, &request.overrides)?;
    let planned = plan_from_reference(project, registry, &profile, &request.options)?;
    let summary = format!("{}\n{}", summary(&profile), planned.notes.join("\n"));
    Ok((
        PlanResponse {
            profile,
            plan: planned.plan,
            summary,
        },
        planned.project,
    ))
}

/// Analyzes the audio file at `rendered` and compares it with the
/// reference at `reference` (with `overrides`). `targets` names the master
/// effects suggestions may adjust.
pub fn compare_to_reference(
    reference: &Path,
    overrides: &Overrides,
    rendered: &Path,
    targets: &Targets,
) -> Result<CompareResponse, ReferenceError> {
    let (_, profile) = analyze_reference(reference, overrides)?;
    let analysis = studio_analysis::song::analyze_song(rendered).map_err(|source| {
        ReferenceError::Analysis {
            path: rendered.to_path_buf(),
            source,
        }
    })?;
    // The render is read with the reference's meter and half-time reading,
    // never its tempo, key or chords.
    let render_overrides = Overrides {
        time_signature: overrides.time_signature,
        half_time: overrides.half_time,
        genre: Some(profile.genre.value),
        ..Overrides::default()
    };
    let rendered_profile = profile_from_analysis(&analysis, &render_overrides)?;
    Ok(compare_profiles(
        reference,
        &profile,
        rendered_profile,
        targets,
    ))
}

/// One MCP tool per entry point, with input schemas.
pub fn tool_specs() -> Vec<ToolSpec> {
    use config::tools::*;
    fn schema<T: schemars::JsonSchema>() -> serde_json::Value {
        serde_json::to_value(schemars::schema_for!(T)).unwrap_or_default()
    }
    let described = |text: &str| format!("{text}{LOOP_POINTER}");
    vec![
        ToolSpec {
            name: ANALYZE,
            description: format!("{ANALYZE_DESCRIPTION}{LOOP}"),
            input_schema: schema::<AnalyzeRequest>(),
        },
        ToolSpec {
            name: PLAN,
            description: described(PLAN_DESCRIPTION),
            input_schema: schema::<PlanRequest>(),
        },
        ToolSpec {
            name: BUILD,
            description: described(BUILD_DESCRIPTION),
            input_schema: schema::<BuildRequest>(),
        },
        ToolSpec {
            name: COMPARE,
            description: described(COMPARE_DESCRIPTION),
            input_schema: schema::<CompareRequest>(),
        },
    ]
}

#[cfg(test)]
mod tests {
    #[test]
    fn every_tool_has_an_object_schema() {
        let specs = super::tool_specs();
        assert_eq!(specs.len(), 4);
        for spec in specs {
            assert_eq!(spec.input_schema["type"], "object", "{}", spec.name);
            assert!(spec.description.contains("compare_to_reference"));
        }
    }
}
