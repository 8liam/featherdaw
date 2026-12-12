//! Notes of one section pattern, from the profile and the compose
//! generators. Melodies are generated, never transcribed.

use studio_compose::{
    BassRequest, Chord, ChordExtension, ChordPartRequest, ChordRhythm, ComposedNote, DrumLane,
    GridLane, GrooveRequest, MotifRequest, bassline, build_groove, chord_part, groove_notes, motif,
};
use studio_core::Tick;

use crate::config::plan::{
    CLAP_KEY, ENERGY_VELOCITY_FLOOR, FILL_MIN_BARS, LEAD_HIGH, LEAD_LOW, OPEN_HAT_KEY, RIM_KEY,
    TICKS_PER_STEP,
};
use crate::config::profile::{SOLID_HIT, STEPS_PER_BEAT, SUSTAINED_TEXTURE};
use crate::error::ReferenceError;
use crate::types::{Part, Similarity, StyleProfile};

/// What every section pattern shares.
pub struct Song<'a> {
    /// The profile followed.
    pub profile: &'a StyleProfile,
    /// close or loose.
    pub similarity: Similarity,
    /// Sixteenth steps per bar.
    pub steps_per_bar: u32,
}

/// One section pattern to fill.
pub struct Section<'a> {
    /// Bars in the pattern.
    pub bars: u32,
    /// Parts that play.
    pub parts: &'a [Part],
    /// Energy 0 to 1.
    pub energy: f32,
    /// Seed for this section group.
    pub seed: u64,
}

/// A drum note with the part it belongs to and its drum key, when the
/// lane differs from the part's default key.
pub struct DrumHit {
    /// Part (channel) that plays it.
    pub part: Part,
    /// Kit key override, `None` for the part's own key.
    pub key: Option<u8>,
    /// The note.
    pub note: ComposedNote,
}

impl Song<'_> {
    fn steps_per_chord(&self) -> u32 {
        // The analyzer counts chord lengths in quarter-note beats.
        self.profile.progression.value.beats_per_chord.max(1) * STEPS_PER_BEAT as u32
    }

    fn chords_for(&self, steps: u32) -> Vec<Chord> {
        let chords = &self.profile.progression.value.chords;
        let count = steps.div_ceil(self.steps_per_chord()) as usize;
        chords.iter().copied().cycle().take(count).collect()
    }

    fn close(&self) -> bool {
        self.similarity == Similarity::Close
    }

    /// A reference lane as groove probabilities: solid hits always play in
    /// close mode.
    /// One bar of a reference drum lane, cut or wrapped to this meter's bar
    /// (the reference grid is one 4/4 bar of sixteenths).
    fn lane(&self, values: &[f32]) -> Vec<f32> {
        if values.is_empty() {
            return Vec::new();
        }
        (0..self.steps_per_bar as usize)
            .filter_map(|step| values.get(step % values.len()))
            .map(|value| {
                if self.close() && *value >= SOLID_HIT {
                    1.0
                } else {
                    *value
                }
            })
            .collect()
    }

    /// Drum hits of `section`.
    pub fn drums(&self, section: &Section) -> Result<Vec<DrumHit>, ReferenceError> {
        let drums = &self.profile.drums.value;
        let lanes: Vec<(Part, DrumLane, &[f32])> = [
            (Part::Kick, DrumLane::Kick, drums.kick.as_slice()),
            (Part::Snare, DrumLane::Snare, drums.snare.as_slice()),
            (Part::Hats, DrumLane::ClosedHat, drums.hats.as_slice()),
        ]
        .into_iter()
        .filter(|(part, ..)| section.parts.contains(part))
        .collect();
        if lanes.is_empty() {
            return Ok(Vec::new());
        }
        let steps = section.bars * self.steps_per_bar;
        let request = GrooveRequest {
            seed: section.seed,
            fills: Some(!self.close() && section.bars >= FILL_MIN_BARS),
            swing: self.close().then_some(drums.swing),
            grid: lanes
                .iter()
                .map(|(_, lane, values)| GridLane {
                    lane: *lane,
                    steps: self.lane(values),
                })
                .collect(),
            ..GrooveRequest::new(self.profile.genre.value, steps)
        };
        let groove = build_groove(&request)?;
        let in_grid = |lane: DrumLane| lanes.iter().any(|(_, own, _)| *own == lane);
        let mut hits = Vec::new();
        for (lane, notes) in groove_notes(&groove, None, section.seed) {
            let target = if in_grid(lane) {
                lanes
                    .iter()
                    .find(|(_, own, _)| *own == lane)
                    .map(|(part, ..)| (*part, None))
            } else if self.close() {
                None
            } else {
                loose_lane(lane, section.parts)
            };
            let Some((part, key)) = target else { continue };
            hits.extend(notes.into_iter().map(|note| DrumHit {
                part,
                key,
                note: scaled(note, section.energy),
            }));
        }
        Ok(hits)
    }

    /// Chord notes of `section`.
    pub fn chords(&self, section: &Section) -> Result<Vec<ComposedNote>, ReferenceError> {
        let steps = section.bars * self.steps_per_bar;
        let held = self.close() && self.profile.sounds.value.sustain >= SUSTAINED_TEXTURE;
        let request = ChordPartRequest {
            key: Some(self.profile.key.value),
            genre: Some(self.profile.genre.value),
            voice_leading: Some(true),
            rhythm: held.then_some(ChordRhythm::Sustained),
            extension: self.close().then_some(ChordExtension::None),
            seed: section.seed,
            ..ChordPartRequest::new(self.chords_for(steps), self.steps_per_chord())
        };
        let notes = chord_part(&request)?.notes;
        Ok(fit(notes, steps, section.energy))
    }

    /// Bass notes of `section`, locked to the reference kick.
    pub fn bass(&self, section: &Section) -> Result<Vec<ComposedNote>, ReferenceError> {
        let steps = section.bars * self.steps_per_bar;
        let bass = &self.profile.bass.value;
        let request = BassRequest {
            steps_per_chord: self.steps_per_chord(),
            genre: Some(self.profile.genre.value),
            kick: Some(self.lane(&self.profile.drums.value.kick)),
            beats: if self.close() {
                bass.beats.clone()
            } else {
                None
            },
            busyness: Some(bass.busyness),
            seed: section.seed,
            ..BassRequest::new(self.chords_for(steps))
        };
        Ok(fit(bassline(&request)?, steps, section.energy))
    }

    /// A new lead motif over one chord loop, repeated through `section`.
    pub fn lead(&self, section: &Section) -> Result<Vec<ComposedNote>, ReferenceError> {
        let steps = section.bars * self.steps_per_bar;
        let chords = self.profile.progression.value.chords.clone();
        let loop_steps = (chords.len().max(1) as u32) * self.steps_per_chord();
        let request = MotifRequest {
            steps: loop_steps,
            low: LEAD_LOW,
            high: LEAD_HIGH,
            chords: Some(chords),
            steps_per_chord: self.steps_per_chord(),
            genre: Some(self.profile.genre.value),
            ..MotifRequest::new(self.profile.key.value, section.seed)
        };
        let phrase = motif(&request)?;
        let loop_ticks = u64::from(loop_steps) * TICKS_PER_STEP;
        let repeats = steps.div_ceil(loop_steps.max(1));
        let notes = (0..u64::from(repeats))
            .flat_map(|repeat| {
                phrase.iter().map(move |note| ComposedNote {
                    start: Tick(note.start.0 + repeat * loop_ticks),
                    ..*note
                })
            })
            .collect();
        Ok(fit(notes, steps, section.energy))
    }
}

/// Where a genre lane outside the reference grid goes in loose mode.
fn loose_lane(lane: DrumLane, parts: &[Part]) -> Option<(Part, Option<u8>)> {
    let (part, key) = match lane {
        DrumLane::Clap => (Part::Snare, Some(CLAP_KEY)),
        DrumLane::OpenHat => (Part::Hats, Some(OPEN_HAT_KEY)),
        DrumLane::Perc => (Part::Snare, Some(RIM_KEY)),
        DrumLane::Kick | DrumLane::Snare | DrumLane::ClosedHat | DrumLane::Crash => return None,
    };
    parts.contains(&part).then_some((part, key))
}

/// Velocity scaled by section energy.
fn scaled(note: ComposedNote, energy: f32) -> ComposedNote {
    let scale = ENERGY_VELOCITY_FLOOR + (1.0 - ENERGY_VELOCITY_FLOOR) * energy.clamp(0.0, 1.0);
    ComposedNote {
        velocity: (note.velocity * scale).clamp(0.0, 1.0),
        ..note
    }
}

/// Notes cut to the pattern's `steps`, with energy-scaled velocity.
fn fit(notes: Vec<ComposedNote>, steps: u32, energy: f32) -> Vec<ComposedNote> {
    let end = u64::from(steps) * TICKS_PER_STEP;
    notes
        .into_iter()
        .filter(|note| note.start.0 < end)
        .map(|note| ComposedNote {
            length: Tick(note.length.0.min(end - note.start.0).max(1)),
            ..scaled(note, energy)
        })
        .collect()
}
