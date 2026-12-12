//! Chords per half bar, the global key, roman numerals and the chord loop.

use std::collections::HashMap;

use super::config::{
    BASS_ROOT_BONUS, CHORD_CHANGE_PENALTY, CHORD_MIN_ENERGY_SHARE, CHORD_MIN_PEAKINESS,
    CHORD_SKIP_BEATS, CHORD_TEMPLATES, KEY_BAR_WEIGHT, KEY_EDGE_CHORD_WEIGHT, KEY_OTHER_WEIGHT,
    KEY_PHRASE_BARS, KEY_PHRASE_WEIGHT, KEY_RELATIVE_MARGIN, MAJOR_NUMERALS, MAX_LOOP_CHORDS,
    MID_BAR_CHANGE_SHARE, MIN_LOOP_CHORDS, MIN_LOOP_REPEATS, MINOR_NUMERALS,
};
use super::frames::Chroma;
use super::grid::beat_end;
use super::stats::{frame_range, mean, normalized, unit};
use super::types::{ChordQuality, ChordSpan, KeyInfo, Mode, ProgressionLoop};
use crate::config::{
    EPSILON, KEY_MIN_PEAKINESS, KRUMHANSL_MAJOR, KRUMHANSL_MINOR, PITCH_CLASSES,
    RELATIVE_MAJOR_SHIFT, RELATIVE_MINOR_SHIFT,
};
use crate::features::{chroma_peakiness, pearson};

/// Beats in a half bar of 4/4, the finest chord resolution.
pub(super) const HALF_BAR_BEATS: usize = 2;

/// A chord: root pitch class and index into `CHORD_TEMPLATES`.
pub(super) type Label = (u8, usize);

/// The chord chosen for one half bar.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct HalfBarChord {
    /// Root and template.
    pub label: Label,
    /// Template match, 0 to 1.
    pub score: f32,
}

/// Chroma summed over each beat, skipping the start where the long window
/// still hears the previous beat.
pub(super) fn beat_chroma(
    frames: &[Chroma],
    hop_secs: f32,
    beats: &[f64],
    period: f64,
) -> Vec<Chroma> {
    (0..beats.len())
        .map(|index| {
            let start = beats.get(index).copied().unwrap_or(0.0);
            let end = beat_end(beats, index, period);
            let from = start + CHORD_SKIP_BEATS * (end - start);
            let range = frame_range(frames.len(), hop_secs, from, end);
            let mut sum = [0.0_f32; PITCH_CLASSES];
            let picked = if range.is_empty() {
                let nearest = ((start / f64::from(hop_secs)).round() as usize)
                    .min(frames.len().saturating_sub(1));
                frames.get(nearest..nearest + 1).unwrap_or(&[])
            } else {
                frames.get(range).unwrap_or(&[])
            };
            for frame in picked {
                for (total, value) in sum.iter_mut().zip(frame) {
                    *total += value;
                }
            }
            sum
        })
        .collect()
}

/// Chords per half bar by template matching and Viterbi smoothing.
///
/// Each tonal half bar scores every root and template of `CHORD_TEMPLATES`
/// as cosine similarity times the template's prior (triads first), plus
/// `BASS_ROOT_BONUS` when the bass plays the root. A Viterbi pass charges
/// `CHORD_CHANGE_PENALTY` per change, so one stray half bar does not split a
/// held chord. Half bars that are quiet or flat (drums only) get `None`.
pub(super) fn detect_chords(chroma: &[Chroma], bass: &[Option<u8>]) -> Vec<Option<HalfBarChord>> {
    let templates = templates();
    let loudest = chroma
        .iter()
        .map(|c| c.iter().sum::<f32>())
        .fold(0.0, f32::max);
    let tonal: Vec<bool> = chroma
        .iter()
        .map(|c| {
            c.iter().sum::<f32>() > CHORD_MIN_ENERGY_SHARE * loudest
                && chroma_peakiness(c) >= CHORD_MIN_PEAKINESS
        })
        .collect();
    let emissions: Vec<Vec<f32>> = chroma
        .iter()
        .zip(&tonal)
        .enumerate()
        .map(|(index, (c, is_tonal))| {
            if !is_tonal {
                return Vec::new();
            }
            let unit_chroma = normalized(c);
            let bass_pc = bass.get(index).copied().flatten();
            templates
                .iter()
                .map(|(label, template, prior)| {
                    let similarity: f32 =
                        unit_chroma.iter().zip(template).map(|(a, b)| a * b).sum();
                    let bonus = if bass_pc == Some(label.0) {
                        BASS_ROOT_BONUS
                    } else {
                        0.0
                    };
                    similarity * prior + bonus
                })
                .collect()
        })
        .collect();
    let mut out = vec![None; chroma.len()];
    let mut start = 0;
    while start < chroma.len() {
        if !tonal.get(start).copied().unwrap_or(false) {
            start += 1;
            continue;
        }
        let end = (start..chroma.len())
            .find(|i| !tonal.get(*i).copied().unwrap_or(false))
            .unwrap_or(chroma.len());
        let path = viterbi(emissions.get(start..end).unwrap_or(&[]));
        for (offset, state) in path.into_iter().enumerate() {
            let index = start + offset;
            let score = emissions
                .get(index)
                .and_then(|row| row.get(state))
                .copied()
                .unwrap_or(0.0);
            if let (Some(slot), Some((label, ..))) = (out.get_mut(index), templates.get(state)) {
                *slot = Some(HalfBarChord {
                    label: *label,
                    score: unit(score),
                });
            }
        }
        start = end;
    }
    out
}

/// Every root and template as unit vectors, with the template's prior.
fn templates() -> Vec<(Label, Chroma, f32)> {
    let mut all = Vec::with_capacity(PITCH_CLASSES * CHORD_TEMPLATES.len());
    for root in 0..PITCH_CLASSES {
        for (index, (_, intervals, prior)) in CHORD_TEMPLATES.iter().enumerate() {
            let mut template = [0.0_f32; PITCH_CLASSES];
            for interval in *intervals {
                if let Some(slot) =
                    template.get_mut((root + usize::from(*interval)) % PITCH_CLASSES)
                {
                    *slot = 1.0;
                }
            }
            all.push(((root as u8, index), normalized(&template), *prior));
        }
    }
    all
}

fn viterbi(emissions: &[Vec<f32>]) -> Vec<usize> {
    let Some(first) = emissions.first() else {
        return Vec::new();
    };
    let mut score = first.clone();
    let mut back: Vec<Vec<usize>> = Vec::with_capacity(emissions.len());
    for row in emissions.iter().skip(1) {
        let (best_state, best_score) = argmax(&score);
        let mut next = Vec::with_capacity(row.len());
        let mut from = Vec::with_capacity(row.len());
        for (state, emission) in row.iter().enumerate() {
            let stay = score.get(state).copied().unwrap_or(f32::MIN);
            let (origin, previous) = if stay >= best_score - CHORD_CHANGE_PENALTY {
                (state, stay)
            } else {
                (best_state, best_score - CHORD_CHANGE_PENALTY)
            };
            next.push(previous + emission);
            from.push(origin);
        }
        score = next;
        back.push(from);
    }
    let mut state = argmax(&score).0;
    let mut path = vec![state];
    for from in back.iter().rev() {
        state = from.get(state).copied().unwrap_or(state);
        path.push(state);
    }
    path.reverse();
    path
}

fn argmax(values: &[f32]) -> (usize, f32) {
    values.iter().copied().enumerate().fold(
        (0, f32::MIN),
        |best, (i, v)| if v > best.1 { (i, v) } else { best },
    )
}

/// Chord quality of a label.
pub(super) fn quality(label: Label) -> ChordQuality {
    CHORD_TEMPLATES
        .get(label.1)
        .map_or(ChordQuality::Major, |(quality, ..)| *quality)
}

/// Merges equal neighbouring half bars into spans (numerals unset).
pub(super) fn chord_spans(halves: &[Option<HalfBarChord>]) -> Vec<ChordSpan> {
    let mut spans: Vec<ChordSpan> = Vec::new();
    let mut scores: Vec<Vec<f32>> = Vec::new();
    let mut previous: Option<Label> = None;
    for (index, half) in halves.iter().enumerate() {
        let Some(chord) = half else {
            previous = None;
            continue;
        };
        if previous == Some(chord.label)
            && let (Some(span), Some(list)) = (spans.last_mut(), scores.last_mut())
        {
            span.beats += HALF_BAR_BEATS as u32;
            list.push(chord.score);
            continue;
        }
        spans.push(ChordSpan {
            start_beat: (index * HALF_BAR_BEATS) as u32,
            beats: HALF_BAR_BEATS as u32,
            root: chord.label.0,
            quality: quality(chord.label),
            numeral: None,
            confidence: 0.0,
        });
        scores.push(vec![chord.score]);
        previous = Some(chord.label);
    }
    for (span, list) in spans.iter_mut().zip(&scores) {
        span.confidence = unit(mean(list));
    }
    spans
}

/// Global key from summed chroma, with the relative major and minor told
/// apart by chords.
///
/// Krumhansl-Kessler correlation over all 24 keys picks a winner. Relative
/// keys share their notes, so when the winner's relative scores within
/// `KEY_RELATIVE_MARGIN`, the key whose tonic chord sits on more weighted
/// spots wins: the first and last chord, phrase starts every
/// `KEY_PHRASE_BARS` bars, then other bar starts. `None` when the chroma is
/// too flat to hold a key.
pub(super) fn estimate_key(
    chroma: &Chroma,
    spans: &[ChordSpan],
    beats_per_bar: usize,
) -> Option<KeyInfo> {
    if chroma_peakiness(chroma) < KEY_MIN_PEAKINESS {
        return None;
    }
    let score = |tonic: u8, mode: Mode| {
        let profile = match mode {
            Mode::Major => &KRUMHANSL_MAJOR,
            Mode::Minor => &KRUMHANSL_MINOR,
        };
        let rotated: Chroma = std::array::from_fn(|class| {
            profile
                .get((class + PITCH_CLASSES - usize::from(tonic)) % PITCH_CLASSES)
                .copied()
                .unwrap_or(0.0)
        });
        pearson(chroma, &rotated)
    };
    let mut best = (0_u8, Mode::Major, f32::MIN);
    for mode in [Mode::Major, Mode::Minor] {
        for tonic in 0..PITCH_CLASSES as u8 {
            let value = score(tonic, mode);
            if value > best.2 {
                best = (tonic, mode, value);
            }
        }
    }
    let (tonic, mode, value) = best;
    let relative = match mode {
        Mode::Major => (
            (tonic + RELATIVE_MINOR_SHIFT) % PITCH_CLASSES as u8,
            Mode::Minor,
        ),
        Mode::Minor => (
            (tonic + RELATIVE_MAJOR_SHIFT) % PITCH_CLASSES as u8,
            Mode::Major,
        ),
    };
    let relative_score = score(relative.0, relative.1);
    let chosen = if value - relative_score < KEY_RELATIVE_MARGIN
        && tonic_weight(spans, relative, beats_per_bar)
            > tonic_weight(spans, (tonic, mode), beats_per_bar)
    {
        (relative.0, relative.1, relative_score)
    } else {
        best
    };
    Some(KeyInfo {
        tonic: chosen.0,
        mode: chosen.1,
        confidence: unit(chosen.2),
    })
}

fn tonic_weight(spans: &[ChordSpan], (tonic, mode): (u8, Mode), beats_per_bar: usize) -> f32 {
    let bar = beats_per_bar.max(1) as u32;
    let last = spans.len().saturating_sub(1);
    spans
        .iter()
        .enumerate()
        .filter(|(_, span)| span.root == tonic && fits_mode(span.quality, mode))
        .map(|(index, span)| {
            if index == 0 || index == last {
                KEY_EDGE_CHORD_WEIGHT
            } else if span.start_beat % (bar * KEY_PHRASE_BARS) == 0 {
                KEY_PHRASE_WEIGHT
            } else if span.start_beat % bar == 0 {
                KEY_BAR_WEIGHT
            } else {
                KEY_OTHER_WEIGHT
            }
        })
        .sum()
}

fn fits_mode(quality: ChordQuality, mode: Mode) -> bool {
    use ChordQuality::*;
    match mode {
        Mode::Major => matches!(quality, Major | Major7 | Dominant7 | Power | Sus2 | Sus4),
        Mode::Minor => matches!(quality, Minor | Minor7 | Power | Sus2 | Sus4),
    }
}

/// Roman numeral of a chord in a key, spelled so the compose
/// `chord_progression` parser reads back the same root and quality. A power
/// chord has no compose suffix and reads as a plain upper-case numeral.
pub(super) fn numeral(root: u8, quality: ChordQuality, key: KeyInfo) -> String {
    use ChordQuality::*;
    let interval = usize::from(
        (root + PITCH_CLASSES as u8 - key.tonic % PITCH_CLASSES as u8) % PITCH_CLASSES as u8,
    );
    let table = match key.mode {
        Mode::Major => &MAJOR_NUMERALS,
        Mode::Minor => &MINOR_NUMERALS,
    };
    let base = table.get(interval).copied().unwrap_or("I");
    let lower = matches!(quality, Minor | Minor7 | Diminished);
    let letters = if lower {
        base.to_lowercase()
    } else {
        base.to_owned()
    };
    let suffix = match quality {
        Major | Minor | Power => "",
        Diminished => "dim",
        Augmented => "+",
        Sus2 => "sus2",
        Sus4 => "sus4",
        Major7 => "maj7",
        Minor7 | Dominant7 => "7",
    };
    format!("{letters}{suffix}")
}

/// The most repeated chord loop of `MIN_LOOP_CHORDS..=MAX_LOOP_CHORDS`
/// chords.
///
/// Chords count per bar, or per half bar when more than
/// `MID_BAR_CHANGE_SHARE` of bars change chord mid-bar. Every window of
/// every length is a candidate; candidates that repeat a shorter loop or
/// hold one chord are skipped. The winner covers the most chords with
/// non-overlapping repeats (ties go to the shorter loop) and is rotated to
/// start on the tonic chord when it holds one.
pub(super) fn find_progression(
    halves: &[Option<HalfBarChord>],
    key: Option<KeyInfo>,
) -> Option<ProgressionLoop> {
    let bars = halves.len() / 2;
    let both: Vec<(Option<HalfBarChord>, Option<HalfBarChord>)> = (0..bars)
        .map(|bar| {
            (
                halves.get(2 * bar).copied().flatten(),
                halves.get(2 * bar + 1).copied().flatten(),
            )
        })
        .collect();
    let full = both
        .iter()
        .filter(|(a, b)| a.is_some() && b.is_some())
        .count();
    let split = both
        .iter()
        .filter(|(a, b)| matches!((a, b), (Some(x), Some(y)) if x.label != y.label))
        .count();
    let per_half = full > 0 && split as f32 > MID_BAR_CHANGE_SHARE * full as f32;
    let units: Vec<Option<HalfBarChord>> = if per_half {
        halves.to_vec()
    } else {
        both.iter().map(|(a, b)| a.or(*b)).collect()
    };
    let beats_per_chord = if per_half {
        HALF_BAR_BEATS
    } else {
        2 * HALF_BAR_BEATS
    } as u32;
    let labels: Vec<Option<Label>> = units.iter().map(|u| u.map(|c| c.label)).collect();

    let mut best: Option<(Vec<Label>, Vec<usize>)> = None;
    for length in MIN_LOOP_CHORDS..=MAX_LOOP_CHORDS {
        let mut seen: HashMap<Vec<Label>, Vec<usize>> = HashMap::new();
        for start in 0..labels.len().saturating_sub(length - 1) {
            let Some(window) = labels
                .get(start..start + length)
                .and_then(|w| w.iter().copied().collect::<Option<Vec<Label>>>())
            else {
                continue;
            };
            if is_periodic(&window) || window.iter().all(|l| *l == window[0]) {
                continue;
            }
            seen.entry(window).or_default().push(start);
        }
        for (gram, starts) in seen {
            let repeats = non_overlapping(&starts, gram.len());
            if repeats.len() < MIN_LOOP_REPEATS {
                continue;
            }
            let coverage = repeats.len() * gram.len();
            let better = best.as_ref().is_none_or(|(g, r)| {
                let current = r.len() * g.len();
                coverage > current || (coverage == current && gram.len() < g.len())
            });
            if better {
                best = Some((gram, repeats));
            }
        }
    }
    let (gram, repeats) = best?;
    let rotation = key
        .and_then(|k| {
            gram.iter()
                .position(|label| label.0 == k.tonic && fits_mode(quality(*label), k.mode))
        })
        .unwrap_or(0);
    let first = repeats.first().copied().unwrap_or(0) + rotation;
    let loop_scores: Vec<f32> = repeats
        .iter()
        .flat_map(|start| {
            (*start..*start + gram.len()).filter_map(|i| units.get(i).copied().flatten())
        })
        .map(|chord| chord.score)
        .collect();
    let confidence = unit(mean(&loop_scores));
    let chords: Vec<ChordSpan> = (0..gram.len())
        .filter_map(|offset| {
            let label = *gram.get((offset + rotation) % gram.len())?;
            Some(ChordSpan {
                start_beat: ((first + offset) as u32) * beats_per_chord,
                beats: beats_per_chord,
                root: label.0,
                quality: quality(label),
                numeral: key.map(|k| numeral(label.0, quality(label), k)),
                confidence,
            })
        })
        .collect();
    let numerals = key.map_or_else(
        || {
            chords
                .iter()
                .map(|c| chord_name(c.root, c.quality))
                .collect::<Vec<_>>()
                .join("-")
        },
        |_| {
            chords
                .iter()
                .filter_map(|c| c.numeral.clone())
                .collect::<Vec<_>>()
                .join("-")
        },
    );
    let tonal_units = units.iter().flatten().count().max(1);
    Some(ProgressionLoop {
        numerals,
        chords,
        beats_per_chord,
        repeats: repeats.len() as u32,
        confidence: unit(confidence * (repeats.len() * gram.len()) as f32 / tonal_units as f32),
    })
}

/// Letter name such as `Am` or `Fmaj7`, used when there is no key.
fn chord_name(root: u8, quality: ChordQuality) -> String {
    use ChordQuality::*;
    let name = crate::config::PITCH_CLASS_NAMES
        .get(usize::from(root % PITCH_CLASSES as u8))
        .copied()
        .unwrap_or("C");
    let suffix = match quality {
        Major => "",
        Minor => "m",
        Diminished => "dim",
        Augmented => "aug",
        Sus2 => "sus2",
        Sus4 => "sus4",
        Major7 => "maj7",
        Minor7 => "m7",
        Dominant7 => "7",
        Power => "5",
    };
    format!("{name}{suffix}")
}

/// True when the sequence is a shorter loop played more than once.
fn is_periodic(window: &[Label]) -> bool {
    (1..window.len()).any(|period| {
        window.len().is_multiple_of(period)
            && window
                .iter()
                .enumerate()
                .all(|(i, label)| window.get(i % period) == Some(label))
    })
}

fn non_overlapping(starts: &[usize], length: usize) -> Vec<usize> {
    let mut kept: Vec<usize> = Vec::new();
    for start in starts {
        if kept.last().is_none_or(|last| *start >= last + length) {
            kept.push(*start);
        }
    }
    kept
}

/// Sum of several beats' chroma; zeros for silence.
pub(super) fn total_chroma(beats: &[Chroma]) -> Chroma {
    let mut total = [0.0_f32; PITCH_CLASSES];
    for beat in beats {
        for (sum, value) in total.iter_mut().zip(beat) {
            *sum += value;
        }
    }
    if total.iter().sum::<f32>() <= EPSILON {
        return [0.0; PITCH_CLASSES];
    }
    total
}
