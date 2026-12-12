//! Building plans by running commands on a copy of the project, and
//! applying plans.

use std::sync::Arc;

use studio_control::{
    Applied, Command, RequestPayload, Response, Session, SessionCommand, apply, apply_batch,
    check_processors,
};
use studio_core::Project;
use studio_plugin::Registry;

use crate::error::MixError;
use crate::types::{ApplyResponse, CommandPlan, PlanStage};

/// Runs commands on a copy of the project as they are planned, so later
/// commands can use the ids earlier ones create. Other planners (such as
/// `studio-reference`) build their plans with it too. Ids come from the
/// project's counter, so the same commands on the same project give the
/// same ids when the plan is applied for real.
pub struct Recorder {
    sim: Project,
    /// The project before the current stage, which processor checks use.
    base: Project,
    registry: Arc<Registry>,
    stages: Vec<PlanStage>,
    label: String,
    current: Vec<Command>,
}

impl Recorder {
    /// A recorder whose first stage is labelled `label`.
    pub fn new(project: &Project, registry: Arc<Registry>, label: &str) -> Self {
        Self {
            sim: project.clone(),
            base: project.clone(),
            registry,
            stages: Vec::new(),
            label: label.to_owned(),
            current: Vec::new(),
        }
    }

    /// The project with every recorded command applied.
    pub fn sim(&self) -> &Project {
        &self.sim
    }

    /// Checks, applies and records one command.
    ///
    /// Processors are checked against the project before the current stage,
    /// as the headless session does, so a stage cannot set a parameter of
    /// an effect it adds.
    pub fn run(&mut self, command: Command) -> Result<Response, MixError> {
        check_processors(&self.registry, &self.base, &command)?;
        let applied = apply(&mut self.sim, command.clone())?;
        self.current.push(command);
        Ok(applied.response)
    }

    /// Closes the current stage and starts one labelled `label`.
    pub fn next_stage(&mut self, label: &str) {
        let commands = std::mem::take(&mut self.current);
        let finished = std::mem::replace(&mut self.label, label.to_owned());
        if !commands.is_empty() {
            self.stages.push(PlanStage {
                label: finished,
                commands,
            });
            self.base = self.sim.clone();
        }
    }

    /// Closes the last stage and returns the plan with the project it leads to.
    pub fn finish(mut self) -> (CommandPlan, Project) {
        self.next_stage("");
        (
            CommandPlan {
                stages: self.stages,
            },
            self.sim,
        )
    }
}

/// Applies a plan, one undo step per stage. If a stage fails, the stages
/// before it are rolled back and the project is unchanged. Returns each
/// stage's `Applied` so a caller with a history can record the steps.
pub fn apply_plan(project: &mut Project, plan: &CommandPlan) -> Result<Vec<Applied>, MixError> {
    let mut done: Vec<Applied> = Vec::with_capacity(plan.stages.len());
    for stage in &plan.stages {
        match apply_batch(project, Some(stage.label.clone()), stage.commands.clone()) {
            Ok(applied) => done.push(applied),
            Err(error) => {
                for applied in done.into_iter().rev() {
                    if let Some(undo) = applied.undo {
                        // The inverse of a stage that just applied fits the same state.
                        let _ = studio_core::apply(project, undo.inverse);
                    }
                }
                return Err(error.into());
            }
        }
    }
    Ok(done)
}

/// Applies a plan through a headless session, so each stage lands in its
/// undo history. If a stage fails, the stages before it are undone.
pub fn apply_plan_in_session(
    session: &mut Session,
    plan: &CommandPlan,
) -> Result<ApplyResponse, MixError> {
    let mut stages = Vec::with_capacity(plan.stages.len());
    for stage in &plan.stages {
        let payload = RequestPayload::Batch {
            label: Some(stage.label.clone()),
            commands: stage.commands.clone(),
        };
        match session.handle(payload) {
            Ok(response) => stages.push(response),
            Err(error) => {
                for _ in &stages {
                    session.handle(RequestPayload::Session(SessionCommand::Undo))?;
                }
                return Err(error.into());
            }
        }
    }
    Ok(ApplyResponse { stages })
}

/// Responses of applied stages.
pub(crate) fn responses(applied: Vec<Applied>) -> ApplyResponse {
    ApplyResponse {
        stages: applied
            .into_iter()
            .map(|applied| applied.response)
            .collect(),
    }
}
