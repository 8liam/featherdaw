//! Pattern commands.

use studio_core::{Edit, Pattern, PatternField, PatternId, PatternLength, Project, Rgb, Tick};

use super::types::Built;
use super::validate;
use crate::command::PatternSetting;
use crate::error::{ControlError, Invalid};
use crate::view::Response;

fn length_of(steps: Option<u32>) -> Result<PatternLength, Invalid> {
    match steps {
        None => Ok(PatternLength::Auto),
        Some(0) => Err(Invalid::ZeroSteps),
        Some(steps) => {
            validate::song_end(studio_core::step_to_tick(u64::from(steps)), Tick::ZERO)?;
            Ok(PatternLength::Steps(steps))
        }
    }
}

pub(super) fn create(
    project: &mut Project,
    name: Option<String>,
    color: Option<Rgb>,
    length_steps: Option<u32>,
    index: Option<usize>,
) -> Result<Built, ControlError> {
    let length = length_of(length_steps)?;
    let id = project.allocate_pattern_id();
    let count = project.patterns.len();
    // Numbered after the last pattern, so an insert does not repeat the
    // names after it.
    let mut pattern = Pattern::numbered(id, count + 1);
    let index = index.unwrap_or(count);
    if let Some(name) = name {
        pattern.name = name;
    }
    if let Some(color) = color {
        pattern.color = color;
    }
    pattern.length = length;
    let edits = vec![Edit::AddPattern { pattern, index }];
    Ok(Built::new(edits, Response::PatternCreated { pattern: id }))
}

pub(super) fn set(
    project: &Project,
    id: PatternId,
    setting: PatternSetting,
) -> Result<Built, ControlError> {
    validate::pattern(project, id)?;
    let field = match setting {
        PatternSetting::Name(name) => PatternField::Name(name),
        PatternSetting::Color(color) => PatternField::Color(color),
        PatternSetting::LengthSteps(steps) => PatternField::Length(length_of(steps)?),
    };
    Ok(Built::done(vec![Edit::SetPattern { id, field }]))
}

pub(super) fn reorder(project: &Project, id: PatternId, to: usize) -> Result<Built, ControlError> {
    validate::pattern(project, id)?;
    Ok(Built::done(vec![Edit::MovePattern { id, to }]))
}

pub(super) fn transpose(
    project: &Project,
    id: PatternId,
    semitones: i8,
) -> Result<Built, ControlError> {
    Ok(Built::done(studio_core::transpose_pattern(
        project, id, semitones,
    )?))
}

pub(super) fn delete(project: &Project, id: PatternId) -> Result<Built, ControlError> {
    validate::pattern(project, id)?;
    Ok(Built::done(vec![Edit::RemovePattern { id }]))
}
