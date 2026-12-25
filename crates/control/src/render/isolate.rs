//! Renders of one mixer track on its own, and of several project copies
//! that share one set of decoded samples.

use std::collections::BTreeSet;
use std::ops::ControlFlow;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};

use studio_core::{ChannelKind, MixerTrackIndex, Project, SamplePool};
use studio_engine::config::MAX_BLOCK_FRAMES;
use studio_engine::{
    BitDepth, ExportOptions, LevelMode, RenderRange, RenderedAudio, render_offline,
};
use studio_plugin::{ProcessSetup, Registry};
use studio_project::compile_offline_hosted;
use studio_utils::parallel;

use super::render::{check_plugins, check_sample_rate, decode_samples, resolve_range};
use crate::config::RENDER_FILES_AT_ONCE;
use crate::error::ControlError;
use crate::model::{RangeSpec, TailSpec};

/// Tracks whose signal reaches `track` through routes or sends, sidechain
/// sends included.
fn feeders(project: &Project, track: MixerTrackIndex) -> BTreeSet<MixerTrackIndex> {
    let mut found = BTreeSet::new();
    let mut queue = vec![track];
    while let Some(target) = queue.pop() {
        for (index, strip) in project.mixer.tracks.iter().enumerate() {
            let index = MixerTrackIndex(index as u16);
            let feeds = index != MixerTrackIndex::MASTER
                && index != track
                && (strip.route_to == target || strip.sends.iter().any(|send| send.to == target));
            if feeds && found.insert(index) {
                queue.push(index);
            }
        }
    }
    found
}

/// Tracks the signal of `track` goes on to through routes and sends.
fn followers(project: &Project, track: MixerTrackIndex) -> BTreeSet<MixerTrackIndex> {
    let mut found = BTreeSet::new();
    let mut queue = vec![track];
    while let Some(source) = queue.pop() {
        let Some(strip) = project.mixer_track(source) else {
            continue;
        };
        let targets = strip.sends.iter().map(|send| send.to);
        for target in targets.chain([strip.route_to]) {
            if found.insert(target) {
                queue.push(target);
            }
        }
    }
    found
}

/// An insert nothing uses, to end a signal in.
fn unused_insert(project: &Project, keep: MixerTrackIndex) -> Option<MixerTrackIndex> {
    (1..project.mixer.tracks.len())
        .rev()
        .map(|index| MixerTrackIndex(index as u16))
        .find(|index| {
            *index != keep
                && project
                    .mixer_track(*index)
                    .is_some_and(|strip| strip.effects.is_empty() && strip.sends.is_empty())
                && project
                    .channels
                    .iter()
                    .all(|channel| channel.mixer_track != *index)
                && project.mixer.tracks.iter().all(|strip| {
                    strip.route_to != *index && strip.sends.iter().all(|send| send.to != *index)
                })
        })
}

/// A copy of `project` in which only the sound that passes through `track`
/// is heard.
///
/// A plain solo also plays the dry signal of every track that feeds
/// `track`: the kick that keys a ducked 808, or the lead behind a reverb
/// return. Here those feeders keep the routes and sends that lead to
/// `track` and lose the rest. Their direct output goes to a muted unused
/// insert; with all inserts in use it stays audible, as in a solo.
///
/// Parts that cannot be heard rest and their effects are off, so the copy
/// renders much faster than the song.
pub fn isolate_track(project: &Project, track: MixerTrackIndex) -> Project {
    let mut copy = project.clone();
    for (index, strip) in copy.mixer.tracks.iter_mut().enumerate() {
        strip.solo = index == usize::from(track.0);
    }
    if track == MixerTrackIndex::MASTER {
        return copy;
    }
    let feeders = feeders(project, track);
    let leads = |to: MixerTrackIndex| to == track || feeders.contains(&to);
    let sink = unused_insert(project, track);
    if let Some(strip) = sink.and_then(|sink| copy.mixer.tracks.get_mut(usize::from(sink.0))) {
        strip.muted = true;
        strip.volume = 0.0;
    }
    for index in &feeders {
        let Some(strip) = copy.mixer.tracks.get_mut(usize::from(index.0)) else {
            continue;
        };
        strip.sends.retain(|send| leads(send.to));
        if let Some(sink) = sink
            && !leads(strip.route_to)
        {
            strip.route_to = sink;
        }
    }
    let after = followers(project, track);
    rest_unheard(&mut copy, |to| leads(to) || after.contains(&to));
    copy
}

/// Mutes the notes of channels on tracks that are not `heard` and turns
/// those tracks' effects off. Notes keep their place, because they set the
/// length of their pattern. Layers and channels in cut groups play on: they
/// start or stop notes elsewhere.
fn rest_unheard(copy: &mut Project, heard: impl Fn(MixerTrackIndex) -> bool) {
    for (index, strip) in copy.mixer.tracks.iter_mut().enumerate().skip(1) {
        if !heard(MixerTrackIndex(index as u16)) {
            strip.effects_bypassed = true;
        }
    }
    let resting: BTreeSet<_> = copy
        .channels
        .iter()
        .filter(|channel| {
            !heard(channel.mixer_track)
                && channel.voice.cut == 0
                && !matches!(channel.kind, ChannelKind::Layer { .. })
        })
        .map(|channel| channel.id)
        .collect();
    let lanes = copy
        .patterns
        .iter_mut()
        .flat_map(|pattern| &mut pattern.lanes);
    for lane in lanes.filter(|lane| resting.contains(&lane.channel)) {
        for note in &mut lane.notes {
            note.muted = true;
        }
    }
}

/// Renders copies of one project into memory. The samples are decoded once.
pub struct SongRenderer {
    pool: SamplePool,
    registry: Arc<Registry>,
    sample_rate: u32,
    range: Option<RenderRange>,
    tail: TailSpec,
    /// Samples that could not be decoded and play silent.
    pub skipped_samples: Vec<PathBuf>,
}

impl SongRenderer {
    /// Decodes the samples of `project` for renders of `range`.
    pub fn new(
        project: &Project,
        registry: Arc<Registry>,
        sample_rate: u32,
        range: RangeSpec,
        tail: TailSpec,
    ) -> Result<Self, ControlError> {
        check_sample_rate(sample_rate)?;
        let range = resolve_range(project, range)?;
        let (pool, skipped_samples) = decode_samples(project, sample_rate);
        Ok(Self {
            pool,
            registry,
            sample_rate,
            range,
            tail,
            skipped_samples,
        })
    }

    /// Renders `project`, which is the project this was made for or a copy
    /// that uses the same samples. Blocking.
    pub fn render(&self, project: &Project) -> Result<RenderedAudio, ControlError> {
        let mut audio = self.render_each(std::slice::from_ref(project), |audio| audio)?;
        Ok(audio.pop().unwrap_or_default())
    }

    /// `render` for several projects at once: each result of `listen`, in the
    /// order of `projects`. `listen` runs on the thread that rendered, so
    /// audio it does not return is freed before the next render. Blocking.
    pub fn render_each<R: Send>(
        &self,
        projects: &[Project],
        listen: impl Fn(RenderedAudio) -> R + Sync,
    ) -> Result<Vec<R>, ControlError> {
        let setup = ProcessSetup {
            sample_rate: self.sample_rate,
            max_block_frames: MAX_BLOCK_FRAMES,
        };
        let options = ExportOptions {
            bit_depth: BitDepth::Float32,
            tail: self.tail.into(),
            range: self.range,
            dither: false,
            level: LevelMode::Off,
        };
        // The hosts stay on this thread, so hosted plugins shut down where
        // they were created.
        let (songs, hosts): (Vec<_>, Vec<_>) = projects
            .iter()
            .map(|project| {
                let (song, processors, host) =
                    compile_offline_hosted(project, &self.pool, Arc::clone(&self.registry), setup);
                (Mutex::new(Some((song, processors))), host)
            })
            .unzip();
        let workers = parallel::all_cores().min(RENDER_FILES_AT_ONCE);
        let heard = parallel::map(&songs, workers, |song| {
            let song = song.lock().unwrap_or_else(PoisonError::into_inner).take();
            let Some((song, processors)) = song else {
                return Ok(listen(RenderedAudio::default()));
            };
            // Progress never stops this render, so audio always comes back.
            let audio = render_offline(&song, processors, self.sample_rate, &options, |_| {
                ControlFlow::Continue(())
            })?;
            Ok(listen(audio.unwrap_or_default()))
        });
        let heard = heard
            .into_iter()
            .collect::<Result<Vec<R>, ControlError>>()?;
        hosts.iter().try_for_each(check_plugins)?;
        Ok(heard)
    }
}
