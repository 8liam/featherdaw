//! Mix assistant and set builder tools, adapted from `studio-mixassist`.
//!
//! Planning runs on a copy of the project ([`Studio::project_copy`]). Plans
//! are applied stage by stage through [`Studio::request`], one batch and one
//! undo step per stage, so the path rules and both modes apply as for every
//! other tool.

use std::sync::Arc;

use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json as json_value};
use studio_control::{RequestPayload, Response, SessionCommand};
use studio_core::Project;
use studio_mixassist::config::tools::{MIX_ANALYZE, MIX_APPLY, SET_BUILD, SET_PLAN, SET_RENDER};
use studio_mixassist::{
    ApplyResponse, CommandPlan, MixAnalyzeRequest, MixApplyRequest, PlanStage, SetBuildRequest,
    SetBuildResponse, SetPlanRequest, SetRenderRequest, tool_specs,
};
use studio_plugin::Registry;

use super::registry::{
    Effect, ToolRegistry, ToolResult, object_schema, parse, replace_def, strip_def_descriptions,
};
use crate::backend::Studio;
use crate::config::{MIXASSIST_LIVE_HINT, MIXASSIST_PROVIDER, RENDER_EXTENSION};
use crate::error::ToolError;
use crate::extension::ToolProvider;
use crate::paths::{check_in_library, check_output};

/// Name of `Command` in the `$defs` of `mix_apply_suggestions`.
const COMMAND_DEF: &str = "Command";

/// A command as a planner returned it: an object with its `op`. Parsing
/// still checks every field.
fn planned_command_schema() -> Value {
    json_value!({
        "type": "object",
        "properties": {"op": {"type": "string"}},
        "required": ["op"]
    })
}

/// The mix assistant and set builder as MCP tools.
pub struct MixAssistTools;

type Handler = Box<dyn Fn(&mut Studio, Value) -> ToolResult + Send + Sync>;

impl ToolProvider for MixAssistTools {
    fn name(&self) -> &'static str {
        MIXASSIST_PROVIDER
    }

    fn register(&self, registry: &mut ToolRegistry) {
        // Plans use built-in processors only.
        let processors = Arc::new(Registry::with_builtins());
        for spec in tool_specs() {
            let Some((effect, handler)) = handler(spec.name, &processors) else {
                tracing::warn!(tool = spec.name, "no adapter for mix assistant tool");
                continue;
            };
            let mut schema = object_schema(spec.input_schema);
            // The client passes back a planner's commands, which `apply_batch`
            // spells out; repeating them doubles the tool list's largest schema.
            if spec.name == MIX_APPLY {
                replace_def(&mut schema, COMMAND_DEF, planned_command_schema());
                strip_def_descriptions(&mut schema);
            }
            registry.add_raw(
                spec.name,
                format!("{}{MIXASSIST_LIVE_HINT}", spec.description),
                schema,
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
pub(super) fn run_plan(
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
                undo(studio, &plan.stages[..=stages.len()])?;
                return Err(ToolError::PlanDrift(stage.label.clone()));
            }
            Err(refused @ ToolError::Control { .. }) => {
                undo(studio, &plan.stages[..stages.len()])?;
                return Err(refused);
            }
            // The connection broke: the state is unknown, so nothing is undone.
            Err(error) => return Err(error),
        }
    }
    Ok(ApplyResponse { stages })
}

/// Undoes `applied`, last stage first. History is shared with the user, so
/// each undo must report the stage's label. On another label the step was
/// not ours: it is redone and the rollback stops.
fn undo(studio: &mut Studio, applied: &[PlanStage]) -> Result<(), ToolError> {
    for stage in applied.iter().rev() {
        if stage.commands.is_empty() {
            continue;
        }
        let found = match studio.request(RequestPayload::Session(SessionCommand::Undo))? {
            Response::History { label } => label,
            other => return Err(ToolError::Unexpected(format!("{other:?}"))),
        };
        if found.as_deref() != Some(stage.label.as_str()) {
            if found.is_some() {
                studio.request(RequestPayload::Session(SessionCommand::Redo))?;
            }
            return Err(ToolError::RollbackStopped {
                stage: stage.label.clone(),
                found,
            });
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::panic, reason = "test")]

    use studio_control::{Command, RequestPayload, Response, SessionCommand};
    use studio_mixassist::PlanStage;

    use super::undo;
    use crate::backend::Studio;
    use crate::error::ToolError;

    fn tempo(studio: &mut Studio) -> f64 {
        match studio.project_copy() {
            Ok(project) => project.tempo.0,
            Err(error) => panic!("{error}"),
        }
    }

    #[test]
    fn rollback_stops_at_a_step_that_is_not_a_stage() {
        studio_utils::paths::isolate_config_dir();
        let mut studio = Studio::default();
        let stage = PlanStage {
            label: "Stage A".into(),
            commands: vec![Command::SetTempo { bpm: 100.0 }],
        };
        studio
            .request(RequestPayload::Batch {
                label: Some(stage.label.clone()),
                commands: stage.commands.clone(),
            })
            .unwrap();
        // The user edits after the stage; that step is on top of history.
        studio
            .request(RequestPayload::Command(Command::SetTempo { bpm: 120.0 }))
            .unwrap();

        let stopped = undo(&mut studio, std::slice::from_ref(&stage));
        assert!(matches!(
            stopped,
            Err(ToolError::RollbackStopped { stage, found: Some(_) }) if stage == "Stage A"
        ));
        assert_eq!(tempo(&mut studio), 120.0);
        // The stage is still there to undo by hand.
        let undone = studio
            .request(RequestPayload::Session(SessionCommand::Undo))
            .unwrap();
        assert!(matches!(undone, Response::History { .. }));
        assert_eq!(tempo(&mut studio), 100.0);
    }
}
