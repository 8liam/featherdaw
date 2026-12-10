//! Mix assistant and set builder tools, adapted from `studio-mixassist`.
//!
//! Planning runs on a copy of the project ([`Studio::project_copy`]). Plans
//! are applied stage by stage through [`Studio::request`], one batch and one
//! undo step per stage, so the path rules and both modes apply as for every
//! other tool.

use std::sync::Arc;

use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;
use studio_control::{RequestPayload, SessionCommand};
use studio_core::Project;
use studio_mixassist::config::tools::{MIX_ANALYZE, MIX_APPLY, SET_BUILD, SET_PLAN, SET_RENDER};
use studio_mixassist::{
    ApplyResponse, CommandPlan, MixAnalyzeRequest, MixApplyRequest, SetBuildRequest,
    SetBuildResponse, SetPlanRequest, SetRenderRequest, tool_specs,
};
use studio_plugin::Registry;

use super::registry::{Effect, ToolRegistry, ToolResult, object_schema, parse};
use crate::backend::Studio;
use crate::config::{MIXASSIST_MODE_NOTE, MIXASSIST_PROVIDER, RENDER_EXTENSION};
use crate::error::ToolError;
use crate::extension::ToolProvider;
use crate::paths::{check_in_library, check_output};

/// The mix assistant and set builder as MCP tools.
pub struct MixAssistTools;

type Handler = Box<dyn Fn(&mut Studio, Value) -> ToolResult + Send + Sync>;

impl ToolProvider for MixAssistTools {
    fn name(&self) -> &'static str {
        MIXASSIST_PROVIDER
    }

    fn register(&self, registry: &mut ToolRegistry) {
        // Plans use built-in processors only, as headless sessions do.
        let processors = Arc::new(Registry::with_builtins());
        for spec in tool_specs() {
            let Some((effect, handler)) = handler(spec.name, &processors) else {
                tracing::warn!(tool = spec.name, "no adapter for mix assistant tool");
                continue;
            };
            registry.add_raw(
                spec.name,
                format!("{}{MIXASSIST_MODE_NOTE}", spec.description),
                object_schema(spec.input_schema),
                effect,
                handler,
            );
        }
    }
}

/// Wraps a typed handler that gets the built-in processor registry.
fn typed<A, F>(processors: &Arc<Registry>, run: F) -> Handler
where
    A: DeserializeOwned,
    F: Fn(&mut Studio, &Arc<Registry>, A) -> ToolResult + Send + Sync + 'static,
{
    let processors = Arc::clone(processors);
    Box::new(move |studio, args| run(studio, &processors, parse(args)?))
}

fn handler(name: &str, processors: &Arc<Registry>) -> Option<(Effect, Handler)> {
    Some(match name {
        MIX_ANALYZE => (Effect::Read, typed(processors, mix_analyze)),
        MIX_APPLY => (Effect::Edit, typed(processors, mix_apply)),
        SET_PLAN => (Effect::Read, typed(processors, set_plan)),
        SET_BUILD => (Effect::Edit, typed(processors, set_build)),
        SET_RENDER => (Effect::Edit, typed(processors, set_render)),
        _ => return None,
    })
}

fn json(value: &impl Serialize) -> ToolResult {
    Ok(serde_json::to_value(value)?)
}

fn mix_analyze(
    studio: &mut Studio,
    processors: &Arc<Registry>,
    request: MixAnalyzeRequest,
) -> ToolResult {
    let project = studio.project_copy()?;
    let response = studio_mixassist::mix_analyze(&project, Arc::clone(processors), &request)?;
    json(&response)
}

fn mix_apply(studio: &mut Studio, _: &Arc<Registry>, request: MixApplyRequest) -> ToolResult {
    let project = studio.project_copy()?;
    json(&run_plan(studio, project, &request.plan)?)
}

/// Set tracks must come from the library, as `place_audio_clip` requires.
fn check_tracks(studio: &Studio, request: &SetPlanRequest) -> Result<(), ToolError> {
    let config = studio.library_config()?;
    for track in &request.tracks {
        check_in_library(&track.path, &config)?;
    }
    Ok(())
}

fn set_plan(
    studio: &mut Studio,
    processors: &Arc<Registry>,
    request: SetPlanRequest,
) -> ToolResult {
    check_tracks(studio, &request)?;
    let project = studio.project_copy()?;
    let response = studio_mixassist::set_plan(&project, Arc::clone(processors), &request)?;
    json(&response)
}

fn set_build(
    studio: &mut Studio,
    processors: &Arc<Registry>,
    request: SetBuildRequest,
) -> ToolResult {
    check_tracks(studio, &request)?;
    let project = studio.project_copy()?;
    let planned = studio_mixassist::set_plan(&project, Arc::clone(processors), &request)?;
    let applied = run_plan(studio, project, &planned.plan)?;
    json(&SetBuildResponse { planned, applied })
}

fn set_render(
    studio: &mut Studio,
    processors: &Arc<Registry>,
    request: SetRenderRequest,
) -> ToolResult {
    check_output(&request.path, RENDER_EXTENSION)?;
    let project = studio.project_copy()?;
    let response = studio_mixassist::set_render(&project, Arc::clone(processors), &request)?;
    json(&response)
}

/// Applies `plan` one stage per batch. The plan is first applied to `copy`,
/// the project it is checked against, so a bad plan fails before anything
/// changes and every stage's response can be compared with the planned one.
/// When a stage is refused or returns other ids than planned, the stages
/// before it are undone.
fn run_plan(
    studio: &mut Studio,
    mut copy: Project,
    plan: &CommandPlan,
) -> Result<ApplyResponse, ToolError> {
    let expected = studio_mixassist::apply_plan(&mut copy, plan)?;
    let mut stages = Vec::with_capacity(plan.stages.len());
    for (stage, planned) in plan.stages.iter().zip(expected) {
        let payload = RequestPayload::Batch {
            label: Some(stage.label.clone()),
            commands: stage.commands.clone(),
        };
        match studio.request(payload) {
            Ok(response) if response == planned.response => stages.push(response),
            Ok(_) => {
                undo(studio, stages.len() + 1)?;
                return Err(ToolError::PlanDrift(stage.label.clone()));
            }
            Err(refused @ ToolError::Control { .. }) => {
                undo(studio, stages.len())?;
                return Err(refused);
            }
            // The connection broke: the state is unknown, so nothing is undone.
            Err(error) => return Err(error),
        }
    }
    Ok(ApplyResponse { stages })
}

fn undo(studio: &mut Studio, steps: usize) -> Result<(), ToolError> {
    for _ in 0..steps {
        studio.request(RequestPayload::Session(SessionCommand::Undo))?;
    }
    Ok(())
}
