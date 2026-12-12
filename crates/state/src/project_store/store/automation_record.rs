//! Turning control moves captured during playback into automation edits.

use studio_core::{
    AutomationField, AutomationId, AutomationPoint, AutomationTarget, Clip, ClipSource, Edit,
    RECORDED_AUTOMATION_MIN_SPACING, RECORDED_AUTOMATION_TOLERANCE, RecordedPoint, Tick,
    overwrite_points, split_passes, thin_points, ticks_per_bar,
};
use studio_project::{ProcessorHost, automation_scale};

use super::ProjectStore;
use super::automation::automation_source;
use crate::engine_bridge::AutomationCapture;

/// Where an envelope's recorded points go and how far its clip reaches.
struct Lane {
    automation: AutomationId,
    /// Song tick of envelope time zero.
    origin: Tick,
    points: Vec<AutomationPoint>,
    clip: Clip,
    /// The envelope and clip are new edits, not project state.
    created: bool,
    changed: bool,
}

impl ProjectStore {
    /// Edits that write captured control moves into automation: into the
    /// target's existing envelope through its clip, or into a new envelope
    /// and clip at the first move. Each pass replaces the range it covers;
    /// points are thinned first. Targets that are gone are skipped.
    pub fn recorded_automation_edits(
        &mut self,
        captures: &[AutomationCapture],
        host: &ProcessorHost,
    ) -> Vec<Edit> {
        let mut targets: Vec<(AutomationTarget, Vec<&AutomationCapture>)> = Vec::new();
        for capture in captures {
            match targets
                .iter_mut()
                .find(|(target, _)| *target == capture.target)
            {
                Some((_, moves)) => moves.push(capture),
                None => targets.push((capture.target, vec![capture])),
            }
        }
        let mut edits = Vec::new();
        for (target, moves) in targets {
            let Some(scale) = self.scale(target, host) else {
                continue;
            };
            let song: Vec<RecordedPoint> = moves
                .iter()
                .map(|capture| RecordedPoint {
                    time: capture.time,
                    value: scale.to_normalized(capture.plain) as f32,
                })
                .collect();
            let Some(first) = song.first().copied() else {
                continue;
            };
            let Some(mut lane) = self.lane(target, first, host, &mut edits) else {
                continue;
            };
            for pass in split_passes(&song) {
                lane.record(pass);
            }
            lane.finish(self, &mut edits);
        }
        edits
    }

    fn scale(
        &self,
        target: AutomationTarget,
        host: &ProcessorHost,
    ) -> Option<studio_core::AutomationScale> {
        let descriptor = match target {
            AutomationTarget::Processor { owner, param } => Some(
                host.controller(owner)?
                    .params()
                    .iter()
                    .find(|descriptor| descriptor.id == param)?
                    .clone(),
            ),
            _ => None,
        };
        automation_scale(target, descriptor.as_ref())
    }

    /// The target's envelope and the clip recording maps through, creating
    /// both when the target has no envelope yet.
    fn lane(
        &mut self,
        target: AutomationTarget,
        first: RecordedPoint,
        host: &ProcessorHost,
        edits: &mut Vec<Edit>,
    ) -> Option<Lane> {
        let existing = self
            .project
            .automation
            .iter()
            .find(|automation| automation.target == target)
            .cloned();
        if let Some(automation) = existing {
            let clips = || {
                self.project.playlist.clips.iter().filter(|clip| {
                    matches!(clip.source,
                        ClipSource::Automation { automation: id, .. } if id == automation.id)
                })
            };
            let covering = clips()
                .filter(|clip| clip.start <= first.time)
                .max_by_key(|clip| clip.start)
                .or_else(|| clips().next())
                .copied();
            if let Some(clip) = covering {
                let ClipSource::Automation { offset, .. } = clip.source else {
                    return None;
                };
                return Some(Lane {
                    automation: automation.id,
                    origin: Tick(clip.start.0.saturating_sub(offset.0)),
                    points: automation.points,
                    clip,
                    created: false,
                    changed: false,
                });
            }
        }
        let (name, _) = automation_source(&self.project, host, target)?;
        let (id, new) = self.automation_clip_edits(target, name, first.value, first.time);
        let clip = new.iter().find_map(|edit| match edit {
            Edit::AddClips { clips } => clips.first().copied(),
            _ => None,
        })?;
        edits.extend(new);
        // The new envelope holds only what was recorded.
        Some(Lane {
            automation: id,
            origin: first.time,
            points: Vec::new(),
            clip,
            created: true,
            changed: true,
        })
    }
}

impl Lane {
    /// Writes one pass, given in song ticks, over the envelope.
    fn record(&mut self, pass: &[RecordedPoint]) {
        let mapped: Vec<RecordedPoint> = pass
            .iter()
            .filter(|point| point.time >= self.origin)
            .map(|point| RecordedPoint {
                time: Tick(point.time.0 - self.origin.0),
                value: point.value,
            })
            .collect();
        let thinned = thin_points(
            &mapped,
            RECORDED_AUTOMATION_TOLERANCE,
            RECORDED_AUTOMATION_MIN_SPACING,
        );
        if thinned.is_empty() {
            return;
        }
        self.points = overwrite_points(&self.points, &thinned);
        self.changed = true;
    }

    /// Pushes the envelope and clip edits, growing the clip to whole bars
    /// when the recording ran past its end.
    fn finish(mut self, store: &ProjectStore, edits: &mut Vec<Edit>) {
        if !self.changed {
            return;
        }
        let end = self.points.last().map_or(Tick::ZERO, |point| point.time);
        let clip_end = self.origin.0 + end.0 + 1;
        let grown = clip_end > self.clip.start.0 + self.clip.length.0;
        if grown {
            let bar = ticks_per_bar(store.project.time_signature).0.max(1);
            let length = clip_end - self.clip.start.0;
            self.clip.length = Tick(length.div_ceil(bar) * bar);
        }
        if self.created {
            for edit in edits.iter_mut() {
                match edit {
                    Edit::AddAutomation { automation, .. } if automation.id == self.automation => {
                        automation.points = std::mem::take(&mut self.points);
                    }
                    Edit::AddClips { clips } => {
                        for clip in clips.iter_mut().filter(|clip| clip.id == self.clip.id) {
                            *clip = self.clip;
                        }
                    }
                    _ => {}
                }
            }
            return;
        }
        edits.push(Edit::SetAutomation {
            id: self.automation,
            field: AutomationField::Points(self.points),
        });
        if grown {
            edits.push(Edit::ReplaceClips {
                clips: vec![self.clip],
            });
        }
    }
}

#[cfg(test)]
mod tests;
