//! Per-bar features and the sections built from them.

use super::config::{
    BAND_FEATURE_SCALE_DB, BRIDGE_MIN_SECTIONS, BUILD_RISE, CHORD_TEMPLATES, CHROMA_FEATURE_WEIGHT,
    DROP_ENERGY_SHARE, DRUMS_PLAYING, GROUP_MAX_DISTANCE, INTRO_ENERGY_SHARE, LEAD_MIN_PEAKINESS,
    LEAD_MIN_SHARE, MIN_SECTION_BARS, NOVELTY_FULL, NOVELTY_MIN, NOVELTY_PEAK_RADIUS,
    NOVELTY_WINDOW_BARS, OUTRO_ENERGY_DROP, PHRASE_BARS, SNAP_KEEP,
};
use super::drums::DrumActivity;
use super::frames::{Chroma, LongFrames};
use super::grid::Bar;
use super::harmony::HalfBarChord;
use super::mix::{band_levels, band_power, loudness};
use super::stats::{distance, frame_range, mean, normalized, unit};
use super::types::{ActiveParts, BarInfo, SectionInfo, SectionRole};
use crate::config::{EPSILON, PITCH_CLASSES};
use crate::features::{chroma_peakiness, to_db};

/// Everything per-bar features are read from.
pub(super) struct BarInputs<'a> {
    pub left: &'a [f32],
    pub right: &'a [f32],
    pub sample_rate: u32,
    pub long: &'a LongFrames,
    pub drums: &'a [DrumActivity],
    /// Bass note per grid beat.
    pub bass: &'a [Option<u8>],
    /// Chord per half bar.
    pub chords: &'a [Option<HalfBarChord>],
    /// Chord chroma per grid beat.
    pub beat_chroma: &'a [Chroma],
    /// Lead-register chroma per grid beat.
    pub beat_lead: &'a [Chroma],
    /// Onset times in seconds.
    pub onsets: &'a [f64],
    pub beats_per_bar: usize,
}

impl BarInputs<'_> {
    fn samples(&self, start: f64, end: f64) -> (&[f32], &[f32]) {
        let rate = f64::from(self.sample_rate);
        let length = self.left.len().min(self.right.len());
        let from = ((start * rate).round().max(0.0) as usize).min(length);
        let to = ((end * rate).round().max(0.0) as usize).clamp(from, length);
        (
            self.left.get(from..to).unwrap_or(&[]),
            self.right.get(from..to).unwrap_or(&[]),
        )
    }
}

/// Bar features: level, energy, onset density, bands and active parts.
pub(super) fn bar_infos(bars: &[Bar], inputs: &BarInputs) -> Vec<BarInfo> {
    let rms: Vec<f32> = bars
        .iter()
        .map(|bar| {
            let (left, right) = inputs.samples(bar.start, bar.end);
            let count = (left.len() + right.len()).max(1);
            let sum: f64 = left
                .iter()
                .chain(right)
                .map(|s| f64::from(*s).powi(2))
                .sum();
            (sum / count as f64).sqrt() as f32
        })
        .collect();
    let loudest = rms.iter().copied().fold(0.0_f32, f32::max);
    let per_bar = inputs.beats_per_bar.max(1);
    bars.iter()
        .zip(&rms)
        .enumerate()
        .map(|(index, (bar, level))| {
            let range = frame_range(
                inputs.long.bands.len(),
                inputs.long.hop_secs,
                bar.start,
                bar.end,
            );
            let onsets = inputs
                .onsets
                .iter()
                .filter(|t| (bar.start..bar.end).contains(*t))
                .count();
            let beats = index * per_bar..(index + 1) * per_bar;
            let drums = inputs.drums.get(index).copied().unwrap_or_default();
            BarInfo {
                index: index as u32,
                start_secs: bar.start,
                rms_dbfs: to_db(*level),
                energy: if loudest > EPSILON {
                    unit(level / loudest)
                } else {
                    0.0
                },
                onset_density: onsets as f32 / per_bar as f32,
                bands: band_levels(&band_power(inputs.long, range)),
                active: ActiveParts {
                    kick: drums.kick,
                    snare: drums.snare,
                    hats: drums.hats,
                    bass: share(
                        inputs.bass.get(beats.clone()).unwrap_or(&[]),
                        Option::is_some,
                    ),
                    harmony: harmony(inputs.chords.get(2 * index..2 * index + 2).unwrap_or(&[])),
                    lead: lead(inputs, beats, index),
                },
            }
        })
        .collect()
}

fn share<T>(values: &[T], test: impl Fn(&T) -> bool) -> f32 {
    if values.is_empty() {
        return 0.0;
    }
    values.iter().filter(|v| test(v)).count() as f32 / values.len() as f32
}

fn harmony(halves: &[Option<HalfBarChord>]) -> f32 {
    if halves.is_empty() {
        return 0.0;
    }
    unit(
        halves
            .iter()
            .map(|h| h.map_or(0.0, |c| c.score))
            .sum::<f32>()
            / halves.len() as f32,
    )
}

/// Share of the bar's beats with a clear pitch in the lead register that is
/// off the chord or moves from the previous beat. Rough: a melody that sits
/// on one chord tone for a whole bar reads as harmony.
fn lead(inputs: &BarInputs, beats: std::ops::Range<usize>, bar: usize) -> f32 {
    let count = beats.len().max(1);
    let mut previous: Option<usize> = None;
    let mut moving = 0_usize;
    for beat in beats {
        let (Some(lead), Some(chord)) = (inputs.beat_lead.get(beat), inputs.beat_chroma.get(beat))
        else {
            continue;
        };
        let energy: f32 = lead.iter().sum();
        if chroma_peakiness(lead) < LEAD_MIN_PEAKINESS
            || energy < LEAD_MIN_SHARE * chord.iter().sum::<f32>()
        {
            previous = None;
            continue;
        }
        let top = lead
            .iter()
            .enumerate()
            .max_by(|a, b| a.1.total_cmp(b.1))
            .map_or(0, |(pc, _)| pc);
        let half = inputs
            .chords
            .get(2 * bar + (beat % inputs.beats_per_bar.max(1)) / 2)
            .copied()
            .flatten();
        let off_chord = half.is_none_or(|c| !chord_tone(c, top));
        if off_chord || previous.is_some_and(|p| p != top) {
            moving += 1;
        }
        previous = Some(top);
    }
    moving as f32 / count as f32
}

fn chord_tone(chord: HalfBarChord, pitch_class: usize) -> bool {
    let (root, template) = chord.label;
    CHORD_TEMPLATES
        .get(template)
        .is_some_and(|(_, intervals, _)| {
            intervals
                .iter()
                .any(|i| (usize::from(root) + usize::from(*i)) % PITCH_CLASSES == pitch_class)
        })
}

/// Bar feature vector for novelty and grouping: energy, active parts,
/// bands over `BAND_FEATURE_SCALE_DB`, unit chroma times `CHROMA_FEATURE_WEIGHT`.
fn features(bar: &BarInfo, chroma: &Chroma) -> Vec<f32> {
    let a = bar.active;
    let b = bar.bands;
    let mut out = vec![
        bar.energy, a.kick, a.snare, a.hats, a.bass, a.harmony, a.lead,
    ];
    out.extend(
        [b.sub, b.bass, b.low_mid, b.mid, b.high_mid, b.air]
            .map(|db| (db / BAND_FEATURE_SCALE_DB).max(-1.0)),
    );
    out.extend(normalized(chroma).map(|v| v * CHROMA_FEATURE_WEIGHT));
    out
}

fn mean_vector(rows: &[Vec<f32>]) -> Vec<f32> {
    let width = rows.first().map_or(0, Vec::len);
    (0..width)
        .map(|i| {
            mean(
                &rows
                    .iter()
                    .filter_map(|r| r.get(i).copied())
                    .collect::<Vec<_>>(),
            )
        })
        .collect()
}

/// Sections from bar-feature novelty, snapped to phrases, grouped and labelled.
///
/// Novelty at bar `b` is the distance between the mean features of the
/// `NOVELTY_WINDOW_BARS` bars before and after it. Local maxima over
/// `NOVELTY_MIN` become boundaries, strongest first, at least
/// `MIN_SECTION_BARS` apart. A boundary moves to the nearest
/// `PHRASE_BARS` multiple one bar away when novelty there is at least
/// `SNAP_KEEP` of its own. Sections whose mean features sit within
/// `GROUP_MAX_DISTANCE` of an earlier group's first section share its
/// letter. Roles come from energy, drums and position.
pub(super) fn sections(
    bars: &[BarInfo],
    spans: &[Bar],
    bar_chroma: &[Chroma],
    inputs: &BarInputs,
) -> Vec<SectionInfo> {
    if bars.is_empty() {
        return Vec::new();
    }
    let rows: Vec<Vec<f32>> = bars
        .iter()
        .zip(bar_chroma)
        .map(|(bar, chroma)| features(bar, chroma))
        .collect();
    let novelty: Vec<f32> = (0..rows.len())
        .map(|b| {
            let left = rows
                .get(b.saturating_sub(NOVELTY_WINDOW_BARS)..b)
                .unwrap_or(&[]);
            let right = rows
                .get(b..(b + NOVELTY_WINDOW_BARS).min(rows.len()))
                .unwrap_or(&[]);
            if left.is_empty() || right.is_empty() {
                0.0
            } else {
                distance(&mean_vector(left), &mean_vector(right))
            }
        })
        .collect();
    let starts = boundaries(&novelty);
    let mut out: Vec<SectionInfo> = Vec::with_capacity(starts.len());
    let mut groups: Vec<(Vec<f32>, String)> = Vec::new();
    for (index, start) in starts.iter().enumerate() {
        let end = starts.get(index + 1).copied().unwrap_or(bars.len());
        let members = bars.get(*start..end).unwrap_or(&[]);
        let vector = mean_vector(rows.get(*start..end).unwrap_or(&[]));
        let group = match groups
            .iter()
            .find(|(first, _)| distance(first, &vector) <= GROUP_MAX_DISTANCE)
        {
            Some((_, letter)) => letter.clone(),
            None => {
                let letter = group_letter(groups.len());
                groups.push((vector, letter.clone()));
                letter
            }
        };
        let begin = spans.get(*start).map_or(0.0, |b| b.start);
        let finish = spans.get(end.saturating_sub(1)).map_or(begin, |b| b.end);
        let (left, right) = inputs.samples(begin, finish);
        let range = frame_range(inputs.long.bands.len(), inputs.long.hop_secs, begin, finish);
        out.push(SectionInfo {
            start_bar: *start as u32,
            bar_count: (end - start) as u32,
            start_secs: begin,
            role: SectionRole::Verse,
            group,
            energy: mean(&members.iter().map(|b| b.energy).collect::<Vec<_>>()),
            active: mean_active(members),
            loudness: loudness(left, right, inputs.sample_rate),
            bands: band_levels(&band_power(inputs.long, range)),
            confidence: if index == 0 {
                1.0
            } else {
                unit(novelty.get(*start).copied().unwrap_or(0.0) / NOVELTY_FULL)
            },
        });
    }
    assign_roles(&mut out, bars);
    out
}

fn boundaries(novelty: &[f32]) -> Vec<usize> {
    let bars = novelty.len();
    let mut candidates: Vec<(usize, f32)> = Vec::new();
    for (bar, value) in novelty.iter().copied().enumerate() {
        if value < NOVELTY_MIN {
            continue;
        }
        let from = bar.saturating_sub(NOVELTY_PEAK_RADIUS);
        let to = (bar + NOVELTY_PEAK_RADIUS + 1).min(bars);
        let peak = novelty
            .get(from..to)
            .is_some_and(|w| w.iter().all(|other| *other <= value));
        if !peak {
            continue;
        }
        let phrase = ((bar as f32 / PHRASE_BARS as f32).round() as usize) * PHRASE_BARS;
        let snapped = if phrase != bar
            && phrase.abs_diff(bar) <= 1
            && novelty.get(phrase).is_some_and(|v| *v >= SNAP_KEEP * value)
        {
            phrase
        } else {
            bar
        };
        candidates.push((snapped, value));
    }
    candidates.sort_by(|a, b| b.1.total_cmp(&a.1));
    let mut chosen: Vec<usize> = vec![0];
    for (bar, _) in candidates {
        let fits = bar >= MIN_SECTION_BARS
            && bar + MIN_SECTION_BARS <= bars
            && chosen.iter().all(|c| c.abs_diff(bar) >= MIN_SECTION_BARS);
        if fits {
            chosen.push(bar);
        }
    }
    chosen.sort_unstable();
    chosen
}

fn group_letter(index: usize) -> String {
    const LETTERS: usize = 26;
    let letter = char::from(b'A' + (index % LETTERS) as u8);
    if index < LETTERS {
        letter.to_string()
    } else {
        format!("{letter}{}", index / LETTERS)
    }
}

fn mean_active(bars: &[BarInfo]) -> ActiveParts {
    let avg = |pick: fn(&ActiveParts) -> f32| {
        mean(&bars.iter().map(|b| pick(&b.active)).collect::<Vec<_>>())
    };
    ActiveParts {
        kick: avg(|a| a.kick),
        snare: avg(|a| a.snare),
        hats: avg(|a| a.hats),
        bass: avg(|a| a.bass),
        harmony: avg(|a| a.harmony),
        lead: avg(|a| a.lead),
    }
}

fn drums(active: &ActiveParts) -> f32 {
    active.kick.max(active.snare).max(active.hats)
}

fn assign_roles(sections: &mut [SectionInfo], bars: &[BarInfo]) {
    let loudest = sections.iter().map(|s| s.energy).fold(0.0_f32, f32::max);
    let count = sections.len();
    let energies: Vec<f32> = sections.iter().map(|s| s.energy).collect();
    for index in 0..count {
        let Some(section) = sections.get(index) else {
            continue;
        };
        let playing = drums(&section.active) >= DRUMS_PLAYING;
        let previous = index.checked_sub(1).and_then(|i| energies.get(i)).copied();
        let role = if count > 1
            && index == 0
            && (section.energy < INTRO_ENERGY_SHARE * loudest || !playing)
        {
            SectionRole::Intro
        } else if count > 1
            && index + 1 == count
            && previous.is_some_and(|p| section.energy < OUTRO_ENERGY_DROP * p)
        {
            SectionRole::Outro
        } else if playing && section.energy >= DROP_ENERGY_SHARE * loudest {
            SectionRole::Drop
        } else if !playing {
            SectionRole::Breakdown
        } else {
            SectionRole::Verse
        };
        if let Some(slot) = sections.get_mut(index) {
            slot.role = role;
        }
    }
    for index in 0..count.saturating_sub(1) {
        let next_is_drop = sections
            .get(index + 1)
            .is_some_and(|s| s.role == SectionRole::Drop);
        let Some(section) = sections.get(index) else {
            continue;
        };
        if !next_is_drop || matches!(section.role, SectionRole::Intro | SectionRole::Drop) {
            continue;
        }
        let start = section.start_bar as usize;
        let members = bars
            .get(start..start + section.bar_count as usize)
            .unwrap_or(&[]);
        let half = members.len() / 2;
        let first = mean(
            &members
                .iter()
                .take(half)
                .map(|b| b.energy)
                .collect::<Vec<_>>(),
        );
        let last = mean(
            &members
                .iter()
                .skip(half)
                .map(|b| b.energy)
                .collect::<Vec<_>>(),
        );
        if half > 0
            && last > first * BUILD_RISE
            && let Some(slot) = sections.get_mut(index)
        {
            slot.role = SectionRole::Build;
        }
    }
    let mut seen: Vec<(String, usize)> = Vec::new();
    for section in sections.iter() {
        match seen.iter_mut().find(|(g, _)| *g == section.group) {
            Some(entry) => entry.1 += 1,
            None => seen.push((section.group.clone(), 1)),
        }
    }
    for index in 1..count.saturating_sub(1) {
        let Some(section) = sections.get_mut(index) else {
            continue;
        };
        let unique = seen.iter().any(|(g, n)| *g == section.group && *n == 1);
        if unique && count >= BRIDGE_MIN_SECTIONS && section.role == SectionRole::Verse {
            section.role = SectionRole::Bridge;
        }
    }
}
