//! Pattern clip previews built once per pattern revision instead of every frame.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use gpui::{Hsla, SharedString};
use studio_core::{Pattern, PatternId, Project, Tick, TimeSignature};
use studio_state::{ChangeScope, ProjectEvent};
use studio_ui::Theme;

use crate::shared::types::pattern_length;

/// One audible note, placed inside its lane's band.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct MiniNote {
    pub(crate) start: Tick,
    pub(crate) end: Tick,
    /// 0.0 is the top of the band and 1.0 the bottom.
    pub(crate) level: f32,
}

/// Audible notes of one channel lane, sorted by start.
#[derive(Debug, Default, PartialEq)]
pub(crate) struct MiniLane {
    pub(crate) notes: Vec<MiniNote>,
    /// Keys between the lowest and highest note.
    pub(crate) span: f32,
}

/// What a pattern clip shows: its name, color and note bands.
#[derive(Debug, PartialEq)]
pub(crate) struct PatternPreview {
    pub(crate) title: SharedString,
    pub(crate) color: Hsla,
    pub(crate) lanes: Vec<MiniLane>,
    /// Loop length: a longer clip repeats the pattern.
    pub(crate) length: Tick,
}

impl PatternPreview {
    pub(crate) fn new(pattern: &Pattern, signature: TimeSignature) -> Self {
        let lanes = pattern
            .lanes
            .iter()
            .filter_map(|lane| {
                let audible = || lane.notes.iter().filter(|note| !note.muted);
                let (low, high) = audible().fold((u8::MAX, u8::MIN), |(low, high), note| {
                    (low.min(note.key), high.max(note.key))
                });
                if low > high {
                    return None;
                }
                let span = f32::from(high - low);
                let notes = audible()
                    .map(|note| MiniNote {
                        start: note.start,
                        end: note.start.saturating_add(note.length),
                        level: if span == 0.0 {
                            0.5
                        } else {
                            1.0 - f32::from(note.key - low) / span
                        },
                    })
                    .collect();
                Some(MiniLane { notes, span })
            })
            .collect();
        Self {
            title: pattern.name.clone().into(),
            color: Theme::project_color(pattern.color),
            lanes,
            length: pattern_length(pattern, signature).max(Tick(1)),
        }
    }

    /// `lane`'s notes between `left` and `right`, counted from the pattern
    /// start, with the pattern repeated as playback repeats it.
    pub(crate) fn looped<'a>(
        &self,
        lane: &'a MiniLane,
        left: Tick,
        right: Tick,
    ) -> impl Iterator<Item = MiniNote> + 'a {
        let length = self.length.0;
        let notes = &lane.notes[..lane.notes.partition_point(|note| note.start.0 < length)];
        // One pass early: a note can ring over the loop point.
        let first = (left.0 / length).saturating_sub(1);
        (first..right.0.div_ceil(length))
            .flat_map(move |pass| {
                let shift = Tick(pass * length);
                notes.iter().map(move |note| MiniNote {
                    start: note.start.saturating_add(shift),
                    end: note.end.saturating_add(shift),
                    level: note.level,
                })
            })
            .filter(move |note| note.start < right && note.end > left)
    }
}

/// Previews by pattern. Paint reads it through `&self`, so it uses interior mutability.
#[derive(Default)]
pub(crate) struct PreviewCache {
    patterns: RefCell<HashMap<PatternId, Rc<PatternPreview>>>,
}

impl PreviewCache {
    pub(crate) fn pattern(&self, project: &Project, id: PatternId) -> Option<Rc<PatternPreview>> {
        if let Some(preview) = self.patterns.borrow().get(&id) {
            return Some(preview.clone());
        }
        let preview = Rc::new(PatternPreview::new(
            project.pattern(id)?,
            project.time_signature,
        ));
        self.patterns.borrow_mut().insert(id, preview.clone());
        Some(preview)
    }

    /// Drops previews whose pattern may have changed.
    pub(crate) fn invalidate(&self, event: ProjectEvent) {
        let mut patterns = self.patterns.borrow_mut();
        match event {
            ProjectEvent::Loaded
            | ProjectEvent::Changed(
                ChangeScope::All
                | ChangeScope::Patterns
                | ChangeScope::Channels
                | ChangeScope::Tempo,
            ) => patterns.clear(),
            ProjectEvent::Changed(ChangeScope::Pattern(id)) => {
                patterns.remove(&id);
            }
            _ => {}
        }
    }

    #[cfg(test)]
    pub(crate) fn len(&self) -> usize {
        self.patterns.borrow().len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use studio_core::{Note, NoteId};

    fn note(key: u8, start: u64, muted: bool) -> Note {
        Note {
            id: NoteId(u64::from(key) + start),
            start: Tick(start),
            length: Tick(12),
            key,
            velocity: 1.0,
            pan: 0.0,
            muted,
            expr: Default::default(),
        }
    }

    #[test]
    fn preview_skips_silent_lanes_and_levels_keys() {
        let mut project = Project::new_default();
        let pattern = &mut project.patterns[0];
        let channel = project.channels[0].id;
        pattern.lanes = vec![studio_core::PatternLane {
            channel,
            notes: vec![note(60, 0, false), note(72, 24, false), note(90, 48, true)],
        }];
        let preview = PatternPreview::new(pattern, project.time_signature);
        assert_eq!(preview.lanes.len(), 1);
        let lane = &preview.lanes[0];
        assert_eq!(lane.span, 12.0);
        assert_eq!(
            lane.notes.iter().map(|n| n.level).collect::<Vec<_>>(),
            [1.0, 0.0]
        );
    }

    #[test]
    fn notes_repeat_past_the_pattern_length() {
        let mut project = Project::new_default();
        let pattern = &mut project.patterns[0];
        pattern.length = studio_core::PatternLength::Steps(4);
        pattern.lanes = vec![studio_core::PatternLane {
            channel: project.channels[0].id,
            notes: vec![note(60, 0, false), note(60, 48, false), note(60, 96, false)],
        }];
        let preview = PatternPreview::new(pattern, project.time_signature);
        let starts = |left, right| -> Vec<u64> {
            preview
                .looped(&preview.lanes[0], Tick(left), Tick(right))
                .map(|note| note.start.0)
                .collect()
        };
        assert_eq!(starts(0, 96), [0, 48]);
        assert_eq!(starts(40, 250), [48, 96, 144, 192, 240]);
    }

    #[test]
    fn cache_reuses_until_its_pattern_changes() {
        let project = Project::new_default();
        let id = project.patterns[0].id;
        let cache = PreviewCache::default();
        let first = cache.pattern(&project, id).unwrap();
        assert!(Rc::ptr_eq(&first, &cache.pattern(&project, id).unwrap()));
        cache.invalidate(ProjectEvent::Changed(ChangeScope::Playlist));
        assert_eq!(cache.len(), 1);
        cache.invalidate(ProjectEvent::Changed(ChangeScope::Pattern(id)));
        assert_eq!(cache.len(), 0);
        cache.pattern(&project, id);
        cache.invalidate(ProjectEvent::Changed(ChangeScope::Channels));
        assert_eq!(cache.len(), 0);
        cache.pattern(&project, id);
        cache.invalidate(ProjectEvent::Loaded);
        assert_eq!(cache.len(), 0);
    }
}
