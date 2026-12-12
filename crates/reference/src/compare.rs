//! Scores a render against a reference profile and suggests next steps.

use std::path::Path;

use serde_json::json;
use studio_analysis::song::BandLevels;
use studio_core::{EffectSlotId, MixerTrackIndex, Project};
use studio_mixassist::Params;
use studio_mixassist::config::param_names::LIMITER_GAIN;
use studio_plugin::Registry;
use studio_plugin::builtin::{EQ_ID, LIMITER_ID, STEREO_ID};

use crate::config::compare::*;
use crate::config::plan::{EQ_GAIN_SUFFIX, EQ_HIGH_SHELF, EQ_LOW_SHELF, MASTER_EQ_PEAKS};
use crate::config::tools::BUILD;
use crate::error::ReferenceError;
use crate::profile::key_name;
use crate::types::{CompareResponse, Diffs, DimensionScore, StyleProfile, Suggestion};

/// One processor parameter of a master effect, with its current value.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SlotParam {
    /// Effect slot.
    pub slot: EffectSlotId,
    /// Parameter id.
    pub param: u32,
    /// Current plain value.
    pub value: f64,
}

/// What the suggestions can name in the open project.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Targets {
    /// Master EQ gain per reference band, in `BAND_NAMES` order.
    pub eq_gains: Vec<Option<SlotParam>>,
    /// Master limiter gain.
    pub limiter_gain: Option<SlotParam>,
    /// Mixer insert named "Chords", for width moves.
    pub chords_insert: Option<MixerTrackIndex>,
}

/// Reference bands, in order.
const BAND_NAMES: [&str; 6] = ["sub", "bass", "low_mid", "mid", "high_mid", "air"];

fn band_values(bands: &BandLevels) -> [f32; 6] {
    [
        bands.sub,
        bands.bass,
        bands.low_mid,
        bands.mid,
        bands.high_mid,
        bands.air,
    ]
}

/// The master EQ band that moves each reference band.
fn eq_band(index: usize) -> &'static str {
    match index {
        0 | 1 => EQ_LOW_SHELF,
        5 => EQ_HIGH_SHELF,
        peak => MASTER_EQ_PEAKS
            .get(peak.saturating_sub(2))
            .map_or(EQ_HIGH_SHELF, |(name, _)| name),
    }
}

/// Finds the master EQ and limiter of `project` and the chords insert.
pub fn targets(project: &Project, registry: &Registry) -> Result<Targets, ReferenceError> {
    let master = project.mixer_track(MixerTrackIndex::MASTER);
    let find = |processor: &str| {
        master.and_then(|track| {
            track
                .effects
                .iter()
                .find(|slot| slot.processor.processor.0 == processor)
        })
    };
    let param = |processor: &'static str,
                 name: &str|
     -> Result<Option<SlotParam>, ReferenceError> {
        let (Some(slot), Some(params)) = (find(processor), Params::of(registry, processor)?) else {
            return Ok(None);
        };
        let descriptor = params.named(name)?;
        let value = slot
            .processor
            .state
            .params
            .iter()
            .find(|value| value.id == descriptor.id)
            .map_or(descriptor.default, |value| value.value);
        Ok(Some(SlotParam {
            slot: slot.id,
            param: descriptor.id.0,
            value,
        }))
    };
    let mut eq_gains = Vec::with_capacity(BAND_NAMES.len());
    for index in 0..BAND_NAMES.len() {
        eq_gains.push(param(
            EQ_ID,
            &format!("{}{EQ_GAIN_SUFFIX}", eq_band(index)),
        )?);
    }
    let chords_insert = project
        .mixer
        .tracks
        .iter()
        .position(|track| track.name == "Chords")
        .and_then(|index| u16::try_from(index).ok())
        .map(MixerTrackIndex);
    Ok(Targets {
        eq_gains,
        limiter_gain: param(LIMITER_ID, LIMITER_GAIN)?,
        chords_insert,
    })
}

fn linear(error: f32, exact: f32, zero: f32) -> f32 {
    if error <= exact {
        1.0
    } else {
        (1.0 - (error - exact) / (zero - exact)).clamp(0.0, 1.0)
    }
}

/// Best share of matching chords over every rotation of the rendered loop.
/// Chords match on root and on minor or major family, so added sevenths
/// still count.
fn loop_match(reference: &StyleProfile, rendered: &StyleProfile) -> f32 {
    let family = |chord: &studio_compose::Chord| {
        let third = chord.intervals().get(1).copied().unwrap_or(4);
        (chord.root.value(), third)
    };
    let ours: Vec<_> = reference
        .progression
        .value
        .chords
        .iter()
        .map(family)
        .collect();
    let theirs: Vec<_> = rendered
        .progression
        .value
        .chords
        .iter()
        .map(family)
        .collect();
    if ours.is_empty() || theirs.is_empty() {
        return 0.0;
    }
    let span = ours.len().max(theirs.len());
    let best = (0..theirs.len())
        .map(|rotation| {
            (0..span)
                .filter(|index| {
                    ours[index % ours.len()] == theirs[(index + rotation) % theirs.len()]
                })
                .count()
        })
        .max()
        .unwrap_or(0);
    let share = best as f32 / span as f32;
    if reference.progression.value.beats_per_chord == rendered.progression.value.beats_per_chord {
        share
    } else {
        share / 2.0
    }
}

fn grid_distance(reference: &StyleProfile, rendered: &StyleProfile) -> f32 {
    let lanes = |profile: &StyleProfile| -> Vec<f32> {
        let drums = &profile.drums.value;
        drums
            .kick
            .iter()
            .chain(&drums.snare)
            .chain(&drums.hats)
            .copied()
            .collect()
    };
    let (ours, theirs) = (lanes(reference), lanes(rendered));
    let count = ours.len().max(theirs.len()).max(1);
    (0..count)
        .map(|index| {
            (ours.get(index).copied().unwrap_or(0.0) - theirs.get(index).copied().unwrap_or(0.0))
                .abs()
        })
        .sum::<f32>()
        / count as f32
}

fn resample(curve: &[f32], points: usize) -> Vec<f32> {
    if curve.is_empty() {
        return vec![0.0; points];
    }
    (0..points)
        .map(|point| {
            let at = point as f32 / (points.max(2) - 1) as f32 * (curve.len() - 1) as f32;
            let low = at.floor() as usize;
            let high = (low + 1).min(curve.len() - 1);
            let t = at - low as f32;
            curve[low] * (1.0 - t) + curve[high] * t
        })
        .collect()
}

fn correlation(a: &[f32], b: &[f32]) -> Option<f32> {
    let count = a.len().min(b.len());
    if count < 2 {
        return None;
    }
    let mean = |values: &[f32]| values.iter().take(count).sum::<f32>() / count as f32;
    let (mean_a, mean_b) = (mean(a), mean(b));
    let (mut cov, mut var_a, mut var_b) = (0.0, 0.0, 0.0);
    for (x, y) in a.iter().zip(b).take(count) {
        cov += (x - mean_a) * (y - mean_b);
        var_a += (x - mean_a).powi(2);
        var_b += (y - mean_b).powi(2);
    }
    (var_a > f32::EPSILON && var_b > f32::EPSILON).then(|| cov / (var_a * var_b).sqrt())
}

fn key_score(reference: &StyleProfile, rendered: &StyleProfile) -> f32 {
    // A genre default is no reading of the render.
    if rendered.key.source == crate::types::Source::Default {
        return 0.0;
    }
    let (ours, theirs) = (reference.key.value, rendered.key.value);
    let minor = |key: studio_compose::Key| key.scale.intervals().get(2) == Some(&3);
    let tonic = |key: studio_compose::Key| key.root.value();
    if tonic(ours) == tonic(theirs) && minor(ours) == minor(theirs) {
        return 1.0;
    }
    // The relative key shares every note.
    let relative = |key: studio_compose::Key| {
        if minor(key) {
            (tonic(key) + 3) % 12
        } else {
            (tonic(key) + 9) % 12
        }
    };
    if minor(ours) != minor(theirs) && relative(ours) == tonic(theirs) {
        RELATIVE_KEY_SCORE
    } else if tonic(ours) == tonic(theirs) {
        PARALLEL_KEY_SCORE
    } else {
        0.0
    }
}

/// Compares `rendered` with `reference`. `path` is the reference file, used
/// in rebuild suggestions; `targets` names the master effects to adjust.
pub fn compare_profiles(
    path: &Path,
    reference: &StyleProfile,
    rendered: StyleProfile,
    targets: &Targets,
) -> CompareResponse {
    let tempo_bpm = rendered.tempo.value - reference.tempo.value;
    let key = key_score(reference, &rendered);
    let chord_loop_match = loop_match(reference, &rendered);
    let drum_grid_distance = grid_distance(reference, &rendered);
    let energy_correlation = correlation(
        &resample(&reference.energy_curve, ENERGY_POINTS),
        &resample(&rendered.energy_curve, ENERGY_POINTS),
    );
    let (ours, theirs) = (
        band_values(&reference.mix.value.bands),
        band_values(&rendered.mix.value.bands),
    );
    let band_diffs: Vec<f32> = ours.iter().zip(&theirs).map(|(a, b)| b - a).collect();
    let mean_band = band_diffs.iter().map(|diff| diff.abs()).sum::<f32>() / band_diffs.len() as f32;
    let loudness_lu = rendered
        .mix
        .value
        .integrated_lufs
        .zip(reference.mix.value.integrated_lufs)
        .map(|(theirs, ours)| theirs - ours);
    let width = rendered.mix.value.stereo_width - reference.mix.value.stereo_width;

    let text = |value: f32| format!("{value:.2}");
    let lufs = |profile: &StyleProfile| {
        profile
            .mix
            .value
            .integrated_lufs
            .map_or_else(|| "unknown".to_owned(), |lufs| format!("{lufs:.1} LUFS"))
    };
    let dimensions = vec![
        DimensionScore {
            name: "tempo".into(),
            score: linear(tempo_bpm.abs(), TEMPO_EXACT_BPM, TEMPO_ZERO_BPM),
            weight: WEIGHT_TEMPO,
            reference: format!("{:.1} BPM", reference.tempo.value),
            rendered: format!("{:.1} BPM", rendered.tempo.value),
        },
        DimensionScore {
            name: "key".into(),
            score: key,
            weight: WEIGHT_KEY,
            reference: key_name(reference.key.value),
            rendered: key_name(rendered.key.value),
        },
        DimensionScore {
            name: "chord_loop".into(),
            score: chord_loop_match,
            weight: WEIGHT_CHORDS,
            reference: reference.progression.value.names.join(" "),
            rendered: rendered.progression.value.names.join(" "),
        },
        DimensionScore {
            name: "drum_grid".into(),
            score: linear(drum_grid_distance, 0.0, DRUM_ZERO_DISTANCE),
            weight: WEIGHT_DRUMS,
            reference: "cleaned grid".into(),
            rendered: format!("mean distance {drum_grid_distance:.2}"),
        },
        DimensionScore {
            name: "energy_curve".into(),
            score: energy_correlation.map_or(0.5, |r| r.max(0.0)),
            weight: WEIGHT_ENERGY,
            reference: format!("{} bars", reference.energy_curve.len()),
            rendered: format!(
                "{} bars, correlation {}",
                rendered.energy_curve.len(),
                energy_correlation.map_or_else(|| "flat".to_owned(), text)
            ),
        },
        DimensionScore {
            name: "band_balance".into(),
            score: linear(mean_band, 0.0, BANDS_ZERO_DB),
            weight: WEIGHT_BANDS,
            reference: format!("{ours:.1?} dB"),
            rendered: format!("{theirs:.1?} dB"),
        },
        DimensionScore {
            name: "loudness".into(),
            score: loudness_lu.map_or(0.5, |diff| linear(diff.abs(), 0.0, LOUDNESS_ZERO_LU)),
            weight: WEIGHT_LOUDNESS,
            reference: lufs(reference),
            rendered: lufs(&rendered),
        },
        DimensionScore {
            name: "width".into(),
            score: linear(width.abs(), 0.0, WIDTH_ZERO),
            weight: WEIGHT_WIDTH,
            reference: text(reference.mix.value.stereo_width),
            rendered: text(rendered.mix.value.stereo_width),
        },
    ];
    let score = dimensions
        .iter()
        .map(|dimension| dimension.score * dimension.weight)
        .sum::<f32>();
    let diffs = Diffs {
        tempo_bpm,
        key_match: key >= 1.0,
        chord_loop_match,
        drum_grid_distance,
        energy_correlation: energy_correlation.unwrap_or(0.0),
        band_db: BandLevels {
            sub: band_diffs[0],
            bass: band_diffs[1],
            low_mid: band_diffs[2],
            mid: band_diffs[3],
            high_mid: band_diffs[4],
            air: band_diffs[5],
        },
        loudness_lu,
        width,
    };
    let suggestions = suggestions(path, reference, &dimensions, &diffs, &band_diffs, targets);
    let summary = format!(
        "Score {score:.0}/100. {}. {} suggestion(s).",
        dimensions
            .iter()
            .map(|dimension| format!("{} {:.0}%", dimension.name, dimension.score * 100.0))
            .collect::<Vec<_>>()
            .join(", "),
        suggestions.len()
    );
    CompareResponse {
        score,
        dimensions,
        diffs,
        suggestions,
        rendered,
        summary,
    }
}

fn set_param(target: SlotParam, value: f64, reason: String) -> Suggestion {
    Suggestion {
        tool: "set_processor_param".into(),
        arguments: json!({
            "owner": studio_control::ProcessorOwner::Effect { slot: target.slot },
            "param": target.param,
            "value": value,
        }),
        reason,
    }
}

fn suggestions(
    path: &Path,
    reference: &StyleProfile,
    dimensions: &[DimensionScore],
    diffs: &Diffs,
    band_diffs: &[f32],
    targets: &Targets,
) -> Vec<Suggestion> {
    let mut out = Vec::new();
    let low = |name: &str| {
        dimensions
            .iter()
            .any(|dimension| dimension.name == name && dimension.score < REBUILD_BELOW)
    };
    if diffs.tempo_bpm.abs() > TEMPO_EXACT_BPM {
        out.push(Suggestion {
            tool: "set_tempo".into(),
            arguments: json!({"bpm": reference.tempo.value}),
            reason: format!("tempo is {:+.1} BPM off the reference", diffs.tempo_bpm),
        });
    }
    if !diffs.key_match || low("chord_loop") || low("drum_grid") {
        out.push(Suggestion {
            tool: BUILD.into(),
            arguments: json!({
                "path": path,
                "overrides": {
                    "key": reference.key.value,
                    "progression": reference.progression.value.numerals,
                },
                "options": {"similarity": "close"},
            }),
            reason: "key, chord loop or drums drifted from the reference: rebuild in a new \
                     project (new_project first) with them pinned"
                .into(),
        });
    }
    // Low shelf moves once, for sub and bass together.
    let mut moved = Vec::new();
    for (index, diff) in band_diffs.iter().enumerate() {
        let band = eq_band(index);
        if diff.abs() < BAND_SUGGEST_DB || moved.contains(&band) {
            continue;
        }
        moved.push(band);
        let change = (-diff).clamp(-BAND_SUGGEST_MAX_DB, BAND_SUGGEST_MAX_DB);
        let verb = if change > 0.0 { "raise" } else { "lower" };
        let reason = format!(
            "{} band is {diff:+.1} dB against the reference balance: {verb} the master EQ {band} \
             by {:.1} dB",
            BAND_NAMES[index],
            change.abs()
        );
        match targets.eq_gains.get(index).copied().flatten() {
            Some(target) => out.push(set_param(target, target.value + f64::from(change), reason)),
            None => out.push(Suggestion {
                tool: "add_effect".into(),
                arguments: json!({"track": 0, "processor": EQ_ID}),
                reason: format!("{reason} (add a master EQ first)"),
            }),
        }
    }
    if let Some(diff) = diffs.loudness_lu
        && diff.abs() >= LOUDNESS_SUGGEST_LU
    {
        let reason = format!("{diff:+.1} LU against the reference loudness");
        match targets.limiter_gain {
            Some(target) => out.push(set_param(
                target,
                (target.value - f64::from(diff)).max(0.0),
                format!("{reason}: change the master limiter gain"),
            )),
            None => out.push(Suggestion {
                tool: "add_effect".into(),
                arguments: json!({"track": 0, "processor": LIMITER_ID}),
                reason: format!("{reason}: add a master limiter"),
            }),
        }
    }
    if diffs.width <= -WIDTH_SUGGEST {
        let track = targets.chords_insert.map_or(0, |insert| insert.0);
        out.push(Suggestion {
            tool: "add_effect".into(),
            arguments: json!({"track": track, "processor": STEREO_ID}),
            reason: format!(
                "the render is {:.2} narrower than the reference: widen the chords",
                -diffs.width
            ),
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn correlation_and_resampling_follow_the_shape() {
        let a = resample(&[0.2, 0.2, 0.9, 0.9], 8);
        let b = resample(&[0.1, 0.1, 0.1, 1.0, 1.0, 1.0], 8);
        assert!(correlation(&a, &b).unwrap_or(0.0) > 0.8);
        assert!(correlation(&[0.5; 8], &b).is_none());
    }

    #[test]
    fn linear_scores_clamp() {
        assert_eq!(linear(0.2, 0.5, 8.0), 1.0);
        assert_eq!(linear(9.0, 0.5, 8.0), 0.0);
        assert!((linear(4.25, 0.5, 8.0) - 0.5).abs() < 1e-6);
    }
}
