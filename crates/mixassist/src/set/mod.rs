//! Prerecorded set builder: analyze finished tracks, order them, lay them
//! on alternating playlist tracks with crossfade automation, render.

mod fades;
mod order;
mod render;

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use studio_analysis::{Analysis, analyze_file};
use studio_control::{
    AutomationTargetSpec, ClipPlacement, Command, EffectSetting, MixerSetting, ProcessorOwner,
};
use studio_core::{EffectSlotId, MixerTrackIndex, PPQ, PlaylistTrackId, Project, Tick};
use studio_plugin::Registry;
use studio_plugin::builtin::{FILTER_ID, LIMITER_ID};
use studio_project::config::MIXER_VOLUME_MAX;

pub use order::{OrderItem, bpm_diff_pct, key_distance, order_indices};
pub use render::set_render;

use self::fades::{FadeSpan, bass_swap_points, volume_points};
use crate::camelot::Camelot;
use crate::config::order::{ENERGY_PER_BPM, UNKNOWN_LOUDNESS_LUFS};
use crate::config::param_names::{FILTER_CUTOFF, FILTER_MODE, FILTER_RESONANCE, LIMITER_CEILING};
use crate::config::{
    BASS_OPEN_HZ, BASS_SWAP_CUTOFF_HZ, BPM_FOLD_MAX, BPM_FOLD_MIN, BPM_MISMATCH_PCT, DEFAULT_BPM,
    DEFAULT_OVERLAP_BARS, FILTER_HIGH_PASS, FILTER_RESONANCE_FLAT, LIMITER_CEILING_DBFS,
    MAX_OVERLAP_SHARE, SET_FADE_TRACK_NAMES, SET_GAIN_MIN_DB, SET_TRACK_NAMES, TEMPO_DECIMALS,
};
use crate::error::MixError;
use crate::measure::{from_db, to_db};
use crate::mixer::{audio_placed, effect_added, find_effect, free_inserts, track_added};
use crate::params::Params;
use crate::plan::{Recorder, apply_plan, responses};
use crate::types::{
    CrossfadeCurve, SetBuildRequest, SetBuildResponse, SetPlanRequest, SetPlanResponse,
    SetTrackView, TransitionView,
};

/// One input track after analysis.
struct Analyzed {
    input_index: usize,
    path: PathBuf,
    analysis: Analysis,
    bpm: f32,
    bpm_known: bool,
    camelot: Option<Camelot>,
}

/// Folds a tempo into `BPM_FOLD_MIN..BPM_FOLD_MAX` by doubling or halving.
pub fn fold_bpm(bpm: f32) -> f32 {
    if !bpm.is_finite() || bpm <= 0.0 {
        return DEFAULT_BPM;
    }
    let mut bpm = bpm;
    while bpm < BPM_FOLD_MIN {
        bpm *= 2.0;
    }
    while bpm >= BPM_FOLD_MAX {
        bpm /= 2.0;
    }
    bpm
}

fn secs_to_ticks(secs: f64, tempo: f64) -> u64 {
    (secs * tempo / 60.0 * f64::from(PPQ)).round().max(0.0) as u64
}

pub(crate) fn ticks_to_secs(ticks: u64, tempo: f64) -> f64 {
    ticks as f64 / f64::from(PPQ) * 60.0 / tempo
}

fn analyze(index: usize, path: &Path, bpm: Option<f32>) -> Result<Analyzed, MixError> {
    let analysis = analyze_file(path).map_err(|source| MixError::Analysis {
        path: path.to_path_buf(),
        source,
    })?;
    let detected = bpm.or(analysis.tempo.map(|tempo| tempo.bpm));
    Ok(Analyzed {
        input_index: index,
        path: path.to_path_buf(),
        bpm: detected.map_or(DEFAULT_BPM, fold_bpm),
        bpm_known: detected.is_some(),
        camelot: analysis.key.as_ref().map(Camelot::from_key),
        analysis,
    })
}

fn energy(track: &Analyzed) -> f32 {
    track
        .analysis
        .loudness_lufs
        .unwrap_or(UNKNOWN_LOUDNESS_LUFS)
        + (track.bpm - DEFAULT_BPM) * ENERGY_PER_BPM
}

fn name_of(path: &Path) -> String {
    path.file_stem()
        .unwrap_or(path.as_os_str())
        .to_string_lossy()
        .into_owned()
}

/// Knob positions of the high-pass cutoff: bass let through, bass held back.
struct SwapFilter {
    params: Params,
    open: f64,
    closed: f64,
}

/// What laying out the clips produced.
struct Layout {
    starts: Vec<u64>,
    lengths: Vec<u64>,
    overlaps: Vec<u64>,
    filters: Vec<Option<EffectSlotId>>,
}

/// Plans a set without changing `project`: analysis, order, loudness
/// matching and the commands that build it.
pub fn set_plan(
    project: &Project,
    registry: Arc<Registry>,
    request: &SetPlanRequest,
) -> Result<SetPlanResponse, MixError> {
    if request.tracks.is_empty() {
        return Err(MixError::NoTracks);
    }
    let overlap_bars = request.overlap_bars.unwrap_or(DEFAULT_OVERLAP_BARS);
    if !overlap_bars.is_finite() || overlap_bars < 0.0 {
        return Err(MixError::Invalid("overlap_bars must be zero or more"));
    }
    let analyzed = request
        .tracks
        .iter()
        .enumerate()
        .map(|(index, track)| analyze(index, &track.path, track.bpm))
        .collect::<Result<Vec<_>, _>>()?;
    let items: Vec<OrderItem> = analyzed
        .iter()
        .map(|track| OrderItem {
            bpm: track.bpm,
            camelot: track.camelot,
            energy: energy(track),
        })
        .collect();
    let tracks: Vec<&Analyzed> = order_indices(&items, request.order)
        .into_iter()
        .map(|index| &analyzed[index])
        .collect();
    let scale = 10_f64.powi(TEMPO_DECIMALS);
    let tempo = request
        .tempo
        .unwrap_or_else(|| (f64::from(tracks[0].bpm) * scale).round() / scale);
    if !tempo.is_finite() || tempo <= 0.0 {
        return Err(MixError::Invalid("tempo must be positive"));
    }
    let inserts = free_inserts(project);
    if inserts.len() < tracks.len() {
        return Err(MixError::NoFreeInserts {
            needed: tracks.len(),
            free: inserts.len(),
        });
    }
    let gains = match_loudness(&tracks, request.target_lufs);
    let overlap_secs = overlap_secs(project, &tracks, overlap_bars);
    let mut notes = Vec::new();
    let filter = match request.curve {
        CrossfadeCurve::BassSwap => swap_filter(&registry, &mut notes)?,
        _ => None,
    };
    let limiter = match request.master_limiter.unwrap_or(true) {
        true => Params::of(&registry, LIMITER_ID)?,
        false => None,
    };

    let mut recorder = Recorder::new(project, Arc::clone(&registry), "Set: tempo and tracks");
    recorder.run(Command::SetTempo { bpm: tempo })?;
    let lanes = add_lanes(&mut recorder, &SET_TRACK_NAMES)?;
    let fade_lanes = add_lanes(&mut recorder, &SET_FADE_TRACK_NAMES)?;
    recorder.next_stage("Set: clips and effects");
    let layout = lay_out(
        &mut recorder,
        &tracks,
        &inserts,
        &gains,
        &overlap_secs,
        tempo,
        lanes,
        filter.is_some(),
    )?;
    let limiter_slot = match &limiter {
        Some(_) => Some(master_limiter(&mut recorder)?),
        None => None,
    };
    recorder.next_stage("Set: fades");
    if let (Some(params), Some(slot)) = (&limiter, limiter_slot) {
        set_param(
            &mut recorder,
            slot,
            params.id(LIMITER_CEILING)?,
            LIMITER_CEILING_DBFS,
        )?;
    }
    for (position, track) in tracks.iter().enumerate() {
        let span = FadeSpan {
            length: layout.lengths[position],
            fade_in: position
                .checked_sub(1)
                .map_or(0, |previous| layout.overlaps[previous]),
            fade_out: layout.overlaps.get(position).copied().unwrap_or(0),
        };
        let place = Some(ClipPlacement {
            track: fade_lanes[position % 2],
            start: Tick(layout.starts[position]),
        });
        let level = f64::from(from_db(gains[position]) / MIXER_VOLUME_MAX);
        recorder.run(Command::CreateAutomation {
            name: Some(format!("{} volume", name_of(&track.path))),
            target: AutomationTargetSpec::MixerVolume {
                track: inserts[position],
            },
            points: volume_points(span, level, request.curve),
            place,
            pattern: None,
        })?;
        if let (Some(filter), Some(slot)) = (&filter, layout.filters[position]) {
            let cutoff = filter.params.id(FILTER_CUTOFF)?;
            set_param(
                &mut recorder,
                slot,
                filter.params.id(FILTER_MODE)?,
                FILTER_HIGH_PASS,
            )?;
            set_param(
                &mut recorder,
                slot,
                filter.params.id(FILTER_RESONANCE)?,
                FILTER_RESONANCE_FLAT,
            )?;
            set_param(&mut recorder, slot, cutoff, BASS_OPEN_HZ)?;
            recorder.run(Command::CreateAutomation {
                name: Some(format!("{} bass swap", name_of(&track.path))),
                target: AutomationTargetSpec::ProcessorParam {
                    owner: ProcessorOwner::Effect { slot },
                    param: cutoff,
                },
                points: bass_swap_points(span, filter.open, filter.closed),
                place,
                pattern: None,
            })?;
        }
    }
    let (plan, _) = recorder.finish();

    let views = track_views(&tracks, &inserts, &gains, &layout, tempo);
    let transitions = transitions(&tracks, &layout, tempo);
    notes.extend(set_notes(&tracks, &transitions, tempo));
    let summary = summary(&views, &transitions, &notes, tempo);
    Ok(SetPlanResponse {
        tracks: views,
        transitions,
        tempo,
        plan,
        notes,
        summary,
    })
}

/// Plans a set and applies it to `project`.
pub fn set_build(
    project: &mut Project,
    registry: Arc<Registry>,
    request: &SetBuildRequest,
) -> Result<SetBuildResponse, MixError> {
    let planned = set_plan(project, registry, request)?;
    let applied = apply_plan(project, &planned.plan)?;
    Ok(SetBuildResponse {
        planned,
        applied: responses(applied),
    })
}

/// Gain per track in dB that brings it to the target loudness.
fn match_loudness(tracks: &[&Analyzed], target: Option<f32>) -> Vec<f32> {
    let quietest = tracks
        .iter()
        .filter_map(|track| track.analysis.loudness_lufs)
        .min_by(f32::total_cmp);
    let target = target.or(quietest);
    let max_gain = to_db(MIXER_VOLUME_MAX);
    tracks
        .iter()
        .map(|track| match (target, track.analysis.loudness_lufs) {
            (Some(target), Some(lufs)) => (target - lufs).clamp(SET_GAIN_MIN_DB, max_gain),
            _ => 0.0,
        })
        .collect()
}

/// Crossfade lengths in seconds, at each outgoing track's tempo, at most
/// `MAX_OVERLAP_SHARE` of the shorter track.
fn overlap_secs(project: &Project, tracks: &[&Analyzed], bars: f32) -> Vec<f64> {
    let beats_per_bar = f64::from(project.time_signature.numerator);
    tracks
        .windows(2)
        .map(|pair| {
            let wanted = f64::from(bars) * beats_per_bar * 60.0 / f64::from(pair[0].bpm);
            let shorter = pair[0]
                .analysis
                .duration_secs
                .min(pair[1].analysis.duration_secs);
            wanted.min(shorter * MAX_OVERLAP_SHARE)
        })
        .collect()
}

fn swap_filter(
    registry: &Registry,
    notes: &mut Vec<String>,
) -> Result<Option<SwapFilter>, MixError> {
    let Some(params) = Params::of(registry, FILTER_ID)? else {
        notes.push("No built-in filter: the bass swap uses volume fades only.".to_owned());
        return Ok(None);
    };
    let cutoff = params.named(FILTER_CUTOFF)?;
    let open = cutoff.to_normalized(BASS_OPEN_HZ);
    let closed = cutoff.to_normalized(BASS_SWAP_CUTOFF_HZ);
    Ok(Some(SwapFilter {
        params,
        open,
        closed,
    }))
}

fn add_lanes(recorder: &mut Recorder, names: &[&str; 2]) -> Result<[PlaylistTrackId; 2], MixError> {
    let mut add = |name: &str| {
        let response = recorder.run(Command::AddPlaylistTrack {
            name: Some(name.to_owned()),
            index: None,
        })?;
        track_added(response)
    };
    Ok([add(names[0])?, add(names[1])?])
}

#[allow(
    clippy::too_many_arguments,
    reason = "one call site, all inputs differ"
)]
fn lay_out(
    recorder: &mut Recorder,
    tracks: &[&Analyzed],
    inserts: &[MixerTrackIndex],
    gains: &[f32],
    overlap_secs: &[f64],
    tempo: f64,
    lanes: [PlaylistTrackId; 2],
    with_filter: bool,
) -> Result<Layout, MixError> {
    let mut layout = Layout {
        starts: Vec::with_capacity(tracks.len()),
        lengths: Vec::with_capacity(tracks.len()),
        overlaps: Vec::with_capacity(overlap_secs.len()),
        filters: Vec::with_capacity(tracks.len()),
    };
    let mut start = 0_u64;
    for (position, track) in tracks.iter().enumerate() {
        let insert = inserts[position];
        let response = recorder.run(Command::PlaceAudioClip {
            track: lanes[position % 2],
            sample: track.path.clone(),
            start: Tick(start),
            length: None,
            mixer_track: Some(insert),
        })?;
        let (_, length) = audio_placed(response)?;
        recorder.run(Command::SetMixerTrack {
            track: insert,
            setting: MixerSetting::Name(name_of(&track.path)),
        })?;
        recorder.run(Command::SetMixerTrack {
            track: insert,
            setting: MixerSetting::Volume(from_db(gains[position]).min(MIXER_VOLUME_MAX)),
        })?;
        let filter = match with_filter {
            true => Some(effect_added(recorder.run(Command::AddEffect {
                track: insert,
                processor: FILTER_ID.to_owned(),
                index: None,
            })?)?),
            false => None,
        };
        layout.starts.push(start);
        layout.lengths.push(length.0);
        layout.filters.push(filter);
        if let Some(secs) = overlap_secs.get(position) {
            let overlap = secs_to_ticks(*secs, tempo).min(length.0 / 2);
            layout.overlaps.push(overlap);
            start += length.0 - overlap;
        }
    }
    Ok(layout)
}

/// The master limiter slot, added at the end of the chain if there is none.
fn master_limiter(recorder: &mut Recorder) -> Result<EffectSlotId, MixError> {
    if let Some(slot) = find_effect(recorder.sim(), MixerTrackIndex::MASTER, LIMITER_ID) {
        recorder.run(Command::SetEffect {
            slot,
            setting: EffectSetting::Enabled(true),
        })?;
        return Ok(slot);
    }
    effect_added(recorder.run(Command::AddEffect {
        track: MixerTrackIndex::MASTER,
        processor: LIMITER_ID.to_owned(),
        index: None,
    })?)
}

pub(crate) fn set_param(
    recorder: &mut Recorder,
    slot: EffectSlotId,
    param: u32,
    value: f64,
) -> Result<(), MixError> {
    recorder.run(Command::SetProcessorParam {
        owner: ProcessorOwner::Effect { slot },
        param,
        value: Some(value),
    })?;
    Ok(())
}

fn track_views(
    tracks: &[&Analyzed],
    inserts: &[MixerTrackIndex],
    gains: &[f32],
    layout: &Layout,
    tempo: f64,
) -> Vec<SetTrackView> {
    tracks
        .iter()
        .enumerate()
        .map(|(position, track)| SetTrackView {
            path: track.path.clone(),
            input_index: track.input_index,
            bpm: track.bpm,
            bpm_known: track.bpm_known,
            key: track.analysis.key.map(|key| key.to_string()),
            camelot: track.camelot.map(|camelot| camelot.to_string()),
            loudness_lufs: track.analysis.loudness_lufs,
            peak_dbfs: track.analysis.peak_dbfs,
            duration_secs: track.analysis.duration_secs,
            gain_db: gains[position],
            insert: inserts[position].0,
            start_tick: layout.starts[position],
            start_secs: ticks_to_secs(layout.starts[position], tempo),
        })
        .collect()
}

fn transitions(tracks: &[&Analyzed], layout: &Layout, tempo: f64) -> Vec<TransitionView> {
    tracks
        .windows(2)
        .enumerate()
        .map(|(from, pair)| {
            let diff = bpm_diff_pct(pair[0].bpm, pair[1].bpm);
            let distance = match (pair[0].camelot, pair[1].camelot) {
                (Some(a), Some(b)) => Some(a.distance(b)),
                _ => None,
            };
            let mut warnings = Vec::new();
            if diff > BPM_MISMATCH_PCT {
                warnings.push(format!(
                    "tempos differ by {diff:.1}% ({:.1} to {:.1} BPM); without time-stretch the beats drift during the crossfade",
                    pair[0].bpm, pair[1].bpm
                ));
            }
            if distance.is_some_and(|distance| distance > 1) {
                warnings.push("keys are not Camelot neighbours".to_owned());
            }
            TransitionView {
                from,
                to: from + 1,
                overlap_secs: ticks_to_secs(layout.overlaps[from], tempo),
                bpm_diff_pct: diff,
                key_distance: distance,
                harmonic: distance.is_some_and(|distance| distance <= 1),
                note: (!warnings.is_empty()).then(|| warnings.join("; ")),
            }
        })
        .collect()
}

fn set_notes(tracks: &[&Analyzed], transitions: &[TransitionView], tempo: f64) -> Vec<String> {
    let mut notes = vec![format!(
        "Project tempo {tempo} BPM sets the grid only; every track plays at its own speed."
    )];
    for track in tracks.iter().filter(|track| !track.bpm_known) {
        notes.push(format!(
            "{}: tempo not detected, assumed {DEFAULT_BPM} BPM.",
            name_of(&track.path)
        ));
    }
    for track in tracks
        .iter()
        .filter(|track| track.analysis.loudness_lufs.is_none())
    {
        notes.push(format!(
            "{}: no loudness reading, gain left at 0 dB.",
            name_of(&track.path)
        ));
    }
    let drifting = transitions
        .iter()
        .filter(|transition| transition.bpm_diff_pct > BPM_MISMATCH_PCT)
        .count();
    if drifting > 0 {
        notes.push(format!(
            "{drifting} crossfade(s) join tempos more than {BPM_MISMATCH_PCT}% apart."
        ));
    }
    notes
}

fn summary(
    tracks: &[SetTrackView],
    transitions: &[TransitionView],
    notes: &[String],
    tempo: f64,
) -> String {
    let mut text = format!("Set of {} tracks at {tempo} BPM\n", tracks.len());
    for (position, track) in tracks.iter().enumerate() {
        let _ = writeln!(
            text,
            "{}. {} | {:.1} BPM | {} ({}) | {} LUFS, gain {:+.1} dB | insert {} | starts {:.1} s",
            position + 1,
            name_of(&track.path),
            track.bpm,
            track.key.as_deref().unwrap_or("key unknown"),
            track.camelot.as_deref().unwrap_or("-"),
            track
                .loudness_lufs
                .map_or_else(|| "?".to_owned(), |lufs| format!("{lufs:.1}")),
            track.gain_db,
            track.insert,
            track.start_secs,
        );
    }
    for transition in transitions {
        let _ = writeln!(
            text,
            "{} > {}: {:.1} s crossfade, tempo {:.1}% apart, key distance {}{}",
            transition.from + 1,
            transition.to + 1,
            transition.overlap_secs,
            transition.bpm_diff_pct,
            transition
                .key_distance
                .map_or_else(|| "?".to_owned(), |distance| distance.to_string()),
            transition
                .note
                .as_ref()
                .map_or_else(String::new, |note| format!(" ({note})")),
        );
    }
    for note in notes {
        let _ = writeln!(text, "Note: {note}");
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tempos_fold_into_one_octave() {
        assert_eq!(fold_bpm(60.0), 120.0);
        assert_eq!(fold_bpm(256.0), 128.0);
        assert_eq!(fold_bpm(124.0), 124.0);
        assert_eq!(fold_bpm(f32::NAN), DEFAULT_BPM);
    }

    #[test]
    fn ticks_and_seconds_agree() {
        assert_eq!(secs_to_ticks(0.5, 120.0), u64::from(PPQ));
        assert!((ticks_to_secs(u64::from(PPQ), 120.0) - 0.5).abs() < 1e-12);
    }
}
