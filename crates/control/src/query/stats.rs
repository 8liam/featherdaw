//! Groove density: hits per bar, velocity, stacked hits and what plays in
//! each song section.

use std::collections::{BTreeMap, BTreeSet};

use studio_core::rack::channel_steps;
use studio_core::time::{step_to_tick, ticks_per_bar, ticks_per_step};
use studio_core::{
    Channel, ChannelId, ChannelKind, ClipSource, EditError, Note, Pattern, PatternId, PatternLane,
    Project, Tick,
};

use super::config::{COMMON_STEPS_SHOWN, DRUM_WORDS, SECTION_BLOCK_BARS};
use super::snapshot::song_length;
use crate::error::ControlError;
use crate::view::{
    HitsPerBar, LaneStats, OverlapStats, PatternStats, PatternStatsView, SectionElement,
    SectionStats, StepCount, VelocityStats,
};

/// Hit density of one pattern or every pattern, and of every song section.
pub(super) fn pattern_stats(
    project: &Project,
    only: Option<PatternId>,
    drum_only: bool,
) -> Result<PatternStatsView, ControlError> {
    let counted = |channel: ChannelId| !drum_only || is_drum(project, channel);
    let patterns = match only {
        Some(id) => {
            let pattern = project.pattern(id).ok_or(EditError::PatternNotFound(id))?;
            vec![one_pattern(project, pattern, &counted)]
        }
        None => project
            .patterns
            .iter()
            .map(|pattern| one_pattern(project, pattern, &counted))
            .collect(),
    };
    Ok(PatternStatsView {
        ticks_per_bar: ticks_per_bar(project.time_signature),
        ticks_per_step: ticks_per_step(),
        drum_only,
        patterns,
        sections: sections(project, &counted),
    })
}

/// Whether a channel looks like a drum: a drum word in its name or its
/// sample's file name. A layer is a drum when one of its children is.
fn is_drum(project: &Project, id: ChannelId) -> bool {
    let Some(channel) = project.channel(id) else {
        return false;
    };
    match &channel.kind {
        ChannelKind::Layer { children } => {
            names_drum(project, channel)
                || children
                    .iter()
                    .filter_map(|child| project.channel(*child))
                    .any(|child| names_drum(project, child))
        }
        ChannelKind::AudioClip { .. } => false,
        _ => names_drum(project, channel),
    }
}

fn names_drum(project: &Project, channel: &Channel) -> bool {
    let sample = match channel.kind {
        ChannelKind::Sampler {
            sample: Some(id), ..
        } => project
            .sample(id)
            .and_then(|sample| sample.path.file_stem())
            .map(|stem| stem.to_string_lossy().to_lowercase()),
        _ => None,
    };
    let name = channel.name.to_lowercase();
    DRUM_WORDS
        .iter()
        .any(|word| name.contains(word) || sample.as_ref().is_some_and(|file| file.contains(word)))
}

fn channel_name(project: &Project, id: ChannelId) -> String {
    project
        .channel(id)
        .map_or_else(String::new, |channel| channel.name.clone())
}

/// Every hit a lane plays in one pass of a pattern `length` long, with its
/// start. A channel with `loop_steps` shorter than the pattern repeats its
/// first steps, and its notes past the loop stay silent, as in playback.
fn hits<'a>(project: &Project, lane: &'a PatternLane, length: Tick) -> Vec<(Tick, &'a Note)> {
    let every = project
        .channel(lane.channel)
        .filter(|channel| channel.loop_steps.is_some())
        .map_or(length, |channel| {
            let steps = length.0.div_ceil(ticks_per_step().0.max(1));
            let steps = channel_steps(channel, u32::try_from(steps).unwrap_or(u32::MAX));
            step_to_tick(u64::from(steps)).min(length)
        });
    let pass = usize::try_from(every.0.max(1)).unwrap_or(usize::MAX);
    lane.notes
        .iter()
        .filter(|note| !note.muted && note.start < every)
        .flat_map(|note| {
            (note.start.0..length.0)
                .step_by(pass)
                .map(move |start| (Tick(start), note))
        })
        .collect()
}

fn per_bar(counts: &[u32]) -> HitsPerBar {
    let total: u32 = counts.iter().sum();
    HitsPerBar {
        mean: ratio(total, counts.len() as f64),
        min: counts.iter().copied().min().unwrap_or(0),
        max: counts.iter().copied().max().unwrap_or(0),
    }
}

fn ratio(count: u32, bars: f64) -> f32 {
    if bars <= 0.0 {
        return 0.0;
    }
    (f64::from(count) / bars) as f32
}

fn velocity(played: &[(Tick, &Note)]) -> Option<VelocityStats> {
    if played.is_empty() {
        return None;
    }
    let notes: Vec<&Note> = played.iter().map(|(_, note)| *note).collect();
    let count = notes.len() as f32;
    let mean = notes.iter().map(|note| note.velocity).sum::<f32>() / count;
    let variance = notes
        .iter()
        .map(|note| (note.velocity - mean).powi(2))
        .sum::<f32>()
        / count;
    Some(VelocityStats {
        mean,
        spread: variance.sqrt(),
        min: notes
            .iter()
            .map(|note| note.velocity)
            .fold(f32::MAX, f32::min),
        max: notes
            .iter()
            .map(|note| note.velocity)
            .fold(f32::MIN, f32::max),
    })
}

fn one_pattern(
    project: &Project,
    pattern: &Pattern,
    counted: &impl Fn(ChannelId) -> bool,
) -> PatternStats {
    let length = pattern.length_ticks(project.time_signature);
    let bar = ticks_per_bar(project.time_signature).0.max(1);
    let step = ticks_per_step().0.max(1);
    let bars = usize::try_from(length.0.div_ceil(bar).max(1)).unwrap_or(usize::MAX);
    let mut all_bars = vec![0_u32; bars];
    let mut lanes_at: BTreeMap<u64, u32> = BTreeMap::new();
    let mut lanes = Vec::new();
    for lane in pattern.lanes.iter().filter(|lane| counted(lane.channel)) {
        let played = hits(project, lane, length);
        let mut lane_bars = vec![0_u32; bars];
        let mut steps: BTreeMap<u32, u32> = BTreeMap::new();
        let mut starts = BTreeSet::new();
        for (start, _) in &played {
            let index = usize::try_from(start.0 / bar).unwrap_or(usize::MAX);
            if let Some(count) = lane_bars.get_mut(index) {
                *count += 1;
            }
            let in_bar = u32::try_from((start.0 % bar) / step).unwrap_or(u32::MAX);
            *steps.entry(in_bar).or_default() += 1;
            starts.insert(start.0);
        }
        for start in starts {
            *lanes_at.entry(start).or_default() += 1;
        }
        for (total, count) in all_bars.iter_mut().zip(&lane_bars) {
            *total += count;
        }
        let mut common: Vec<StepCount> = steps
            .into_iter()
            .map(|(step, hits)| StepCount { step, hits })
            .collect();
        common.sort_by(|a, b| b.hits.cmp(&a.hits).then(a.step.cmp(&b.step)));
        common.truncate(COMMON_STEPS_SHOWN);
        lanes.push(LaneStats {
            channel: lane.channel,
            name: channel_name(project, lane.channel),
            drum: is_drum(project, lane.channel),
            hits: u32::try_from(played.len()).unwrap_or(u32::MAX),
            hits_per_bar: per_bar(&lane_bars),
            velocity: velocity(&played),
            common_steps: common,
        });
    }
    let stacked: Vec<u32> = lanes_at.into_values().filter(|lanes| *lanes > 1).collect();
    let stacked_ticks = u32::try_from(stacked.len()).unwrap_or(u32::MAX);
    PatternStats {
        id: pattern.id,
        name: pattern.name.clone(),
        length,
        bars: u32::try_from(bars).unwrap_or(u32::MAX),
        hits: all_bars.iter().sum(),
        hits_per_bar: per_bar(&all_bars),
        overlaps: OverlapStats {
            stacked_ticks,
            per_bar: ratio(stacked_ticks, bars as f64),
            max_lanes: stacked.into_iter().max().unwrap_or(0),
        },
        lanes,
    }
}

/// Section bounds: one per marker up to the next, plus the stretch before
/// the first marker; blocks of `SECTION_BLOCK_BARS` without markers.
fn bounds(project: &Project, end: Tick) -> Vec<(Option<String>, Tick, Tick)> {
    let mut markers: Vec<_> = project
        .playlist
        .markers
        .iter()
        .filter(|marker| marker.at < end)
        .collect();
    markers.sort_by_key(|marker| marker.at);
    if markers.is_empty() {
        let block = ticks_per_bar(project.time_signature)
            .0
            .max(1)
            .saturating_mul(SECTION_BLOCK_BARS);
        return (0..end.0.div_ceil(block))
            .map(|index| {
                let start = index * block;
                (
                    None,
                    Tick(start),
                    Tick(start.saturating_add(block).min(end.0)),
                )
            })
            .collect();
    }
    let mut out = Vec::new();
    if let Some(first) = markers.first().filter(|first| first.at > Tick::ZERO) {
        out.push((None, Tick::ZERO, first.at));
    }
    for (index, marker) in markers.iter().enumerate() {
        let next = markers.get(index + 1).map_or(end, |next| next.at);
        if next > marker.at {
            out.push((Some(marker.name.clone()), marker.at, next));
        }
    }
    out
}

/// One hit in the song: its tick and channel.
struct SongHit {
    tick: u64,
    channel: ChannelId,
}

/// Every hit pattern clips play, at song ticks. Patterns loop inside their
/// clips the way the engine plays them. Muted clips, tracks and channels
/// play nothing.
fn song_hits(project: &Project) -> Vec<SongHit> {
    let mut out = Vec::new();
    for clip in &project.playlist.clips {
        let ClipSource::Pattern { pattern, offset } = clip.source else {
            continue;
        };
        let track_muted = project.track(clip.track).is_none_or(|track| track.muted);
        let Some(pattern) = project
            .pattern(pattern)
            .filter(|_| !clip.muted && !track_muted)
        else {
            continue;
        };
        let length = pattern.length_ticks(project.time_signature).0.max(1);
        let window_end = offset.0.saturating_add(clip.length.0);
        for lane in &pattern.lanes {
            if project
                .channel(lane.channel)
                .is_none_or(|channel| channel.muted)
            {
                continue;
            }
            for (start, _) in hits(project, lane, Tick(length)) {
                let first_pass = offset.0.saturating_sub(start.0).div_ceil(length);
                let mut inner = start.0 + first_pass * length;
                while inner < window_end {
                    out.push(SongHit {
                        tick: clip.start.0 + inner - offset.0,
                        channel: lane.channel,
                    });
                    inner += length;
                }
            }
        }
    }
    out
}

fn sections(project: &Project, counted: &impl Fn(ChannelId) -> bool) -> Vec<SectionStats> {
    let end = song_length(project);
    let tempo = studio_project::tempo_map(project);
    let bar = ticks_per_bar(project.time_signature).0.max(1) as f64;
    let hits = song_hits(project);
    bounds(project, end)
        .into_iter()
        .map(|(name, start, stop)| {
            let bars = (stop.0 - start.0) as f64 / bar;
            let mut per_channel: BTreeMap<ChannelId, u32> = BTreeMap::new();
            for hit in hits
                .iter()
                .filter(|hit| (start.0..stop.0).contains(&hit.tick))
            {
                *per_channel.entry(hit.channel).or_default() += 1;
            }
            let mut elements: Vec<SectionElement> = per_channel
                .into_iter()
                .map(|(channel, hits)| SectionElement {
                    channel,
                    name: channel_name(project, channel),
                    drum: is_drum(project, channel),
                    hits,
                    hits_per_bar: ratio(hits, bars),
                })
                .collect();
            elements.sort_by(|a, b| b.hits.cmp(&a.hits).then(a.channel.cmp(&b.channel)));
            let drum_hits: u32 = elements.iter().filter(|e| e.drum).map(|e| e.hits).sum();
            elements.retain(|element| counted(element.channel));
            let counted_hits: u32 = elements.iter().map(|element| element.hits).sum();
            let (patterns, audio) = clips_in(project, start, stop);
            SectionStats {
                name,
                start,
                end: stop,
                start_secs: tempo.seconds_at_tick(start),
                end_secs: tempo.seconds_at_tick(stop),
                bars: bars as f32,
                hits_per_bar: ratio(counted_hits, bars),
                drum_hits_per_bar: ratio(drum_hits, bars),
                patterns,
                audio,
                elements,
            }
        })
        .collect()
}

/// Names of the patterns and audio channels with an audible clip that
/// overlaps `start..end`.
fn clips_in(project: &Project, start: Tick, end: Tick) -> (Vec<String>, Vec<String>) {
    let mut patterns = BTreeSet::new();
    let mut audio = BTreeSet::new();
    for clip in &project.playlist.clips {
        let track_muted = project.track(clip.track).is_none_or(|track| track.muted);
        let clip_end = clip.start.saturating_add(clip.length);
        if clip.muted || track_muted || clip.start >= end || clip_end <= start {
            continue;
        }
        match clip.source {
            ClipSource::Pattern { pattern, .. } => {
                if let Some(pattern) = project.pattern(pattern) {
                    patterns.insert(pattern.name.clone());
                }
            }
            ClipSource::Audio { channel, .. } => {
                audio.insert(channel_name(project, channel));
            }
            ClipSource::Automation { .. } => {}
        }
    }
    (patterns.into_iter().collect(), audio.into_iter().collect())
}
