//! Pattern automation in the piano roll event lane, FL's event editor
//! channel targets: a drag draws events on the snap grid and a right-drag
//! erases them. The events belong to the pattern and play wherever it plays.

use std::borrow::Cow;

use gpui::{Context, Pixels, Point};
use studio_core::{
    Automation, AutomationField, AutomationPoint, AutomationTarget, ChannelAutomation, CurveShape,
    DEFAULT_AUTOMATION_COLOR, Edit, EditLabel, SnapRound,
};
use studio_state::AppState;

use super::Editor;
use super::edits::apply_batch;
use crate::piano_roll::config::LANE_AUTOMATION_LABEL;
use crate::piano_roll::lane_target::LaneTarget;
use crate::piano_roll::velocity_lane;

impl Editor {
    /// The events the lane shows for `param`: the drawn ones during a drag.
    pub(in crate::shared) fn lane_events(&self, param: ChannelAutomation) -> &[AutomationPoint] {
        if let Some(points) = &self.preview.envelope {
            return points;
        }
        self.model
            .envelopes
            .iter()
            .find(|envelope| envelope.param == param)
            .map_or(&[], |envelope| &envelope.points)
    }

    /// Draws the event under `position` on the snap grid, or with `erase`
    /// removes the events near it. `bypass` turns snapping off.
    pub(in crate::shared) fn draw_envelope(
        &mut self,
        position: Point<Pixels>,
        erase: bool,
        bypass: bool,
    ) {
        let layout = self.layout.get();
        let x = f32::from(position.x - velocity_lane::bounds(layout).left());
        let time = self.snapped(position, bypass, SnapRound::Floor);
        let value = velocity_lane::from_position(layout, position);
        let viewport = self.viewport;
        let Some(points) = self.preview.envelope.as_mut() else {
            return;
        };
        if erase {
            points.retain(|point| (viewport.x(point.time) - x).abs() > velocity_lane::HIT_WIDTH);
            return;
        }
        points.retain(|point| point.time != time);
        let at = points.partition_point(|point| point.time < time);
        points.insert(
            at,
            AutomationPoint {
                time,
                value,
                shape: CurveShape::Hold,
                tension: 0.0,
            },
        );
    }

    /// Saves the drawn events of `param` as one undo step: a new pattern
    /// envelope for the first events, none when every event is erased.
    pub(in crate::shared) fn commit_envelope(
        &mut self,
        param: ChannelAutomation,
        points: Vec<AutomationPoint>,
        cx: &mut Context<Self>,
    ) {
        let Some(channel) = self.settings.channel else {
            return;
        };
        let pattern = self.settings.pattern;
        let existing = self
            .model
            .envelopes
            .iter()
            .find(|envelope| envelope.param == param);
        let edit = match existing {
            Some(envelope) if envelope.points == points => return,
            Some(envelope) if points.is_empty() => Edit::RemoveAutomation { id: envelope.id },
            Some(envelope) => Edit::SetAutomation {
                id: envelope.id,
                field: AutomationField::Points(points),
            },
            None if points.is_empty() => return,
            None => {
                let label = LaneTarget::ALL
                    .into_iter()
                    .find(|target| target.automation() == Some(param))
                    .map_or("", LaneTarget::label);
                let project = AppState::global(cx).project.clone();
                project.update(cx, |store, cx| {
                    let result = store.apply_with(
                        |project| {
                            let name = project
                                .pattern(pattern)
                                .map_or_else(String::new, |found| found.name.clone());
                            let automation = Automation {
                                id: project.allocate_automation_id(),
                                name: format!("{name} {label}"),
                                color: DEFAULT_AUTOMATION_COLOR,
                                target: AutomationTarget::Channel { channel, param },
                                points,
                                pattern: Some(pattern),
                            };
                            let index = project.automation.len();
                            let edit = Edit::AddAutomation { automation, index };
                            let inverse = studio_core::apply(project, edit)?;
                            let label = EditLabel(Cow::Borrowed(LANE_AUTOMATION_LABEL));
                            Ok::<_, studio_core::EditError>(((), Some((label, inverse))))
                        },
                        cx,
                    );
                    if let Err(error) = result {
                        tracing::warn!(%error, "add pattern automation failed");
                    }
                });
                return;
            }
        };
        let project = AppState::global(cx).project.clone();
        project.update(cx, |store, cx| {
            apply_batch(store, LANE_AUTOMATION_LABEL, vec![edit], cx);
        });
    }
}
