//! Clip titles, envelope lines and waveform outlines kept between paints.
//!
//! Sampled values live in clip-local pixels, so scrolling reuses them. Built
//! envelope paths sit in window pixels and are reused while the clip stays put.

use std::cell::RefCell;
use std::collections::HashMap;
use std::ops::Range;
use std::rc::Rc;
use std::sync::{Arc, Weak};

use gpui::{Bounds, Path, PathBuilder, Pixels, SharedString, point, px};
use studio_core::{
    AutomationId, AutomationPoint, ChannelId, ClipId, PeakLevel, Tick, WaveformPeaks, clip_gain,
    value_at,
};
use studio_state::{ChangeScope, ProjectEvent};

use super::config::{
    ENVELOPE_STEP, ENVELOPE_WIDTH, LANE_CENTER, MAX_CACHED_CLIPS, MAX_ENVELOPE_SAMPLES,
    MAX_WAVE_COLUMNS, MAX_WAVE_LANES,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum TitleKey {
    Channel(ChannelId),
    Automation(AutomationId),
}

/// Where a clip's path was built, as raw `f32` bits so it compares exactly.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Placement([u32; 5]);

impl Placement {
    fn new(body: Bounds<Pixels>, visible: Bounds<Pixels>) -> Self {
        Self(
            [
                body.left(),
                body.top(),
                body.size.height,
                visible.left(),
                visible.right(),
            ]
            .map(|value| f32::from(value).to_bits()),
        )
    }
}

/// What an envelope line depends on besides its screen position.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct EnvelopeShape {
    pub(crate) automation: AutomationId,
    pub(crate) offset: Tick,
    pub(crate) length: Tick,
    pub(crate) width: u32,
}

struct Envelope {
    shape: EnvelopeShape,
    values: Rc<[f32]>,
    path: Option<(Placement, Path)>,
}

/// What a waveform outline depends on besides its screen position.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct WaveShape {
    /// Address of the peak data, so reloaded peaks rebuild the outline.
    pub(crate) peaks: usize,
    pub(crate) frames: (usize, usize),
    pub(crate) width: u32,
    pub(crate) look: WaveLook,
}

/// Clip settings that change how its waveform is drawn.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct WaveLook {
    /// Gain in millibels.
    pub(crate) gain_millibels: i16,
    /// Drawn from the last frame to the first.
    pub(crate) reverse: bool,
}

/// Lowest and highest mark of one pixel column per lane, as shares of the
/// lane height from its top.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct WaveColumns {
    pub(crate) lanes: usize,
    /// `lanes` entries per column.
    pub(crate) marks: Vec<(f32, f32)>,
}

struct Wave {
    shape: WaveShape,
    columns: Rc<WaveColumns>,
    /// Keeps the peak allocation reserved, so its address in `shape` can't
    /// be reused by other peaks while this entry lives.
    _peaks: Weak<WaveformPeaks>,
}

/// Per-editor cache of clip drawing data. Paint reads it through `&self`.
#[derive(Default)]
pub(crate) struct ClipCache {
    titles: RefCell<HashMap<TitleKey, SharedString>>,
    envelopes: RefCell<HashMap<ClipId, Envelope>>,
    waves: RefCell<HashMap<ClipId, Wave>>,
}

fn bounded<V>(map: &mut HashMap<ClipId, V>) {
    if map.len() >= MAX_CACHED_CLIPS {
        map.clear();
    }
}

impl ClipCache {
    fn title(&self, key: TitleKey, name: &str) -> SharedString {
        self.titles
            .borrow_mut()
            .entry(key)
            .or_insert_with(|| name.to_owned().into())
            .clone()
    }

    /// The caption of an audio clip of `channel`.
    pub(crate) fn channel_title(&self, channel: ChannelId, name: &str) -> SharedString {
        self.title(TitleKey::Channel(channel), name)
    }

    /// The caption of a clip of `automation`.
    pub(crate) fn automation_title(&self, automation: AutomationId, name: &str) -> SharedString {
        self.title(TitleKey::Automation(automation), name)
    }

    /// The envelope line of clip `id`, or `None` when the clip is too wide
    /// to sample whole.
    pub(crate) fn envelope(
        &self,
        id: ClipId,
        shape: EnvelopeShape,
        points: &[AutomationPoint],
        body: Bounds<Pixels>,
        visible: Bounds<Pixels>,
    ) -> Option<Path> {
        let width = f32::from_bits(shape.width);
        if width / ENVELOPE_STEP > MAX_ENVELOPE_SAMPLES as f32 {
            return None;
        }
        let placement = Placement::new(body, visible);
        let mut envelopes = self.envelopes.borrow_mut();
        if envelopes.get(&id).is_none_or(|entry| entry.shape != shape) {
            bounded(&mut envelopes);
            let values = envelope_values(points, shape.offset, shape.length, width).into();
            envelopes.insert(
                id,
                Envelope {
                    shape,
                    values,
                    path: None,
                },
            );
        }
        let entry = envelopes.get_mut(&id)?;
        if let Some((at, path)) = &entry.path
            && *at == placement
        {
            return Some(path.clone());
        }
        let path = envelope_path(&entry.values, width, body, visible)?;
        entry.path = Some((placement, path.clone()));
        Some(path)
    }

    /// Peak marks for each pixel column of clip `id` over `frames` drawn
    /// `width` pixels wide, or `None` when the clip is too wide to measure whole.
    pub(crate) fn waveform(
        &self,
        id: ClipId,
        peaks: &Arc<WaveformPeaks>,
        frames: Range<usize>,
        width: f32,
        look: WaveLook,
    ) -> Option<Rc<WaveColumns>> {
        if width > MAX_WAVE_COLUMNS as f32 {
            return None;
        }
        let shape = WaveShape {
            peaks: Arc::as_ptr(peaks) as usize,
            frames: (frames.start, frames.end),
            width: width.to_bits(),
            look,
        };
        let mut waves = self.waves.borrow_mut();
        if let Some(entry) = waves.get(&id)
            && entry.shape == shape
        {
            return Some(entry.columns.clone());
        }
        bounded(&mut waves);
        let columns = Rc::new(wave_columns(peaks, frames, width).with(look));
        waves.insert(
            id,
            Wave {
                shape,
                columns: columns.clone(),
                _peaks: Arc::downgrade(peaks),
            },
        );
        Some(columns)
    }

    /// Drops what a project change may have made stale. Audio captions and
    /// waveforms follow channels and samples; automation captions and lines
    /// follow the playlist, where automation edits land.
    pub(crate) fn invalidate(&self, event: ProjectEvent) {
        match event {
            ProjectEvent::Loaded | ProjectEvent::Changed(ChangeScope::All) => {
                self.titles.borrow_mut().clear();
                self.envelopes.borrow_mut().clear();
                self.waves.borrow_mut().clear();
            }
            ProjectEvent::Changed(ChangeScope::Channels) => {
                self.titles
                    .borrow_mut()
                    .retain(|key, _| !matches!(key, TitleKey::Channel(_)));
                self.waves.borrow_mut().clear();
            }
            ProjectEvent::Changed(ChangeScope::Samples) => self.waves.borrow_mut().clear(),
            ProjectEvent::Changed(ChangeScope::Playlist) => {
                self.titles
                    .borrow_mut()
                    .retain(|key, _| !matches!(key, TitleKey::Automation(_)));
                self.envelopes.borrow_mut().clear();
            }
            _ => {}
        }
    }
}

/// Envelope values every `ENVELOPE_STEP` pixels across a clip `width`
/// pixels wide, plus one at the right edge.
pub(crate) fn envelope_values(
    points: &[AutomationPoint],
    offset: Tick,
    length: Tick,
    width: f32,
) -> Vec<f32> {
    if points.is_empty() || length == Tick::ZERO || width <= 0.0 {
        return Vec::new();
    }
    let ticks_per_pixel = length.0 as f64 / f64::from(width);
    let steps = (width / ENVELOPE_STEP).ceil() as usize;
    (0..=steps)
        .map(|index| {
            let x = (index as f32 * ENVELOPE_STEP).min(width);
            value_at(points, offset.0 as f64 + f64::from(x) * ticks_per_pixel).unwrap_or(0.0)
        })
        .collect()
}

fn envelope_path(
    values: &[f32],
    width: f32,
    body: Bounds<Pixels>,
    visible: Bounds<Pixels>,
) -> Option<Path> {
    let first = f32::from(visible.left() - body.left()).max(0.0);
    let last = f32::from(visible.right() - body.left()).min(width);
    if values.is_empty() || last < first {
        return None;
    }
    let from = (first / ENVELOPE_STEP).floor() as usize;
    let to = ((last / ENVELOPE_STEP).ceil() as usize).min(values.len() - 1);
    let mut path = PathBuilder::stroke(px(ENVELOPE_WIDTH));
    for (index, value) in values.iter().enumerate().take(to + 1).skip(from) {
        let x = (index as f32 * ENVELOPE_STEP).min(width);
        let at = point(
            body.left() + px(x),
            body.bottom() - body.size.height * *value,
        );
        if index == from {
            path.move_to(at);
        } else {
            path.line_to(at);
        }
    }
    path.build().ok()
}

impl WaveColumns {
    /// The columns scaled by the gain, clipped at full scale, and turned
    /// around when the clip plays backwards.
    pub(crate) fn with(mut self, look: WaveLook) -> Self {
        if look.gain_millibels != 0 {
            let gain = clip_gain(look.gain_millibels);
            let scaled = |mark: f32| ((mark - LANE_CENTER) * gain + LANE_CENTER).clamp(0.0, 1.0);
            for (high, low) in &mut self.marks {
                (*high, *low) = (scaled(*high), scaled(*low));
            }
        }
        if look.reverse {
            // Turning the whole list around also swaps the lanes of each
            // column, so they are put back.
            self.marks.reverse();
            for column in self.marks.chunks_mut(self.lanes.max(1)) {
                column.reverse();
            }
        }
        self
    }
}

/// The coarsest level whose bins fit inside one pixel, or the finest level.
fn level_for_width(peaks: &WaveformPeaks, frames_per_pixel: f64) -> Option<&PeakLevel> {
    peaks
        .levels
        .iter()
        .filter(|level| level.frames_per_bin > 0)
        .take_while(|level| f64::from(level.frames_per_bin) <= frames_per_pixel)
        .last()
        .or_else(|| peaks.levels.iter().find(|level| level.frames_per_bin > 0))
}

/// Peak marks for each pixel column of `frames` drawn `width` pixels wide.
pub(crate) fn wave_columns(peaks: &WaveformPeaks, frames: Range<usize>, width: f32) -> WaveColumns {
    let lanes = usize::from(peaks.channels).min(MAX_WAVE_LANES);
    let empty = WaveColumns {
        lanes,
        marks: Vec::new(),
    };
    let end = frames.end.min(peaks.frames);
    let start = frames.start.min(end);
    let width = f64::from(width);
    if start == end || width <= 0.0 || lanes == 0 {
        return empty;
    }
    let frames_per_pixel = (end - start) as f64 / width;
    let Some(level) = level_for_width(peaks, frames_per_pixel) else {
        return empty;
    };
    let bin_width = level.frames_per_bin as usize;
    let columns = width.ceil() as usize;
    let mut marks = Vec::with_capacity(columns * lanes);
    for column in 0..columns {
        let first = (start + (column as f64 * frames_per_pixel) as usize).min(end - 1);
        let after = start + ((column + 1) as f64 * frames_per_pixel).ceil() as usize;
        let last = after.min(end).max(first + 1) - 1;
        let bins = level
            .bins
            .get(first / bin_width..(last / bin_width + 1).min(level.bins.len()))
            .unwrap_or_default();
        for lane in 0..lanes {
            let (low, high) = bins.iter().fold((1.0_f32, -1.0_f32), |(low, high), bin| {
                (low.min(bin[lane].min), high.max(bin[lane].max))
            });
            let (low, high) = if bins.is_empty() {
                (0.0, 0.0)
            } else {
                (low.clamp(-1.0, 1.0), high.clamp(-1.0, 1.0))
            };
            marks.push(((1.0 - high) / 2.0, (1.0 - low.min(high)) / 2.0));
        }
    }
    WaveColumns { lanes, marks }
}

#[cfg(test)]
mod tests {
    use gpui::size;
    use studio_core::{CurveShape, MinMax};

    use super::*;

    fn bounds(x: f32, width: f32) -> Bounds<Pixels> {
        Bounds::new(point(px(x), px(10.0)), size(px(width), px(40.0)))
    }

    fn ramp() -> Vec<AutomationPoint> {
        let point = |time, value| AutomationPoint {
            time: Tick(time),
            value,
            shape: CurveShape::Single,
            tension: 0.0,
        };
        vec![point(0, 0.0), point(100, 1.0)]
    }

    fn peaks() -> Arc<WaveformPeaks> {
        let bin = |level: f32| {
            let peak = MinMax {
                min: -level,
                max: level,
            };
            [peak, peak]
        };
        Arc::new(WaveformPeaks {
            frames: 400,
            channels: 1,
            levels: vec![PeakLevel {
                frames_per_bin: 100,
                bins: vec![bin(0.0), bin(0.5), bin(1.0), bin(0.25)],
            }],
        })
    }

    #[test]
    fn envelope_values_sample_every_step_up_to_the_edge() {
        let values = envelope_values(&ramp(), Tick::ZERO, Tick(100), 5.0);
        assert_eq!(values, [0.0, 0.4, 0.8, 1.0]);
        assert!(envelope_values(&[], Tick::ZERO, Tick(100), 5.0).is_empty());
    }

    #[test]
    fn wave_columns_hold_lane_shares() {
        let columns = wave_columns(&peaks(), 0..400, 4.0);
        assert_eq!(columns.lanes, 1);
        assert_eq!(
            columns.marks,
            [(0.5, 0.5), (0.25, 0.75), (0.0, 1.0), (0.375, 0.625)]
        );
    }

    #[test]
    fn a_wave_look_scales_and_turns_the_columns() {
        let look = |gain_millibels, reverse| WaveLook {
            gain_millibels,
            reverse,
        };
        let turned = wave_columns(&peaks(), 0..400, 4.0).with(look(0, true));
        assert_eq!(
            turned.marks,
            [(0.375, 0.625), (0.0, 1.0), (0.25, 0.75), (0.5, 0.5)]
        );
        let lanes = WaveColumns {
            lanes: 2,
            marks: vec![(0.1, 0.9), (0.2, 0.8), (0.3, 0.7), (0.4, 0.6)],
        };
        assert_eq!(
            lanes.with(look(0, true)).marks,
            [(0.3, 0.7), (0.4, 0.6), (0.1, 0.9), (0.2, 0.8)]
        );
        // Twenty decibels up is ten times the size, clipped at the lane edge.
        let loud = wave_columns(&peaks(), 0..400, 4.0).with(look(2_000, false));
        assert_eq!(loud.marks, [(0.5, 0.5), (0.0, 1.0), (0.0, 1.0), (0.0, 1.0)]);
    }

    #[test]
    fn titles_rebuild_only_after_their_scope_changes() {
        let cache = ClipCache::default();
        let channel = ChannelId(1);
        let automation = AutomationId(2);
        let first = cache.channel_title(channel, "Drums");
        assert_eq!(cache.channel_title(channel, "Renamed"), first);
        assert_eq!(cache.automation_title(automation, "Cutoff"), "Cutoff");
        cache.invalidate(ProjectEvent::Changed(ChangeScope::Playlist));
        assert_eq!(cache.channel_title(channel, "Renamed"), "Drums");
        assert_eq!(cache.automation_title(automation, "Tempo"), "Tempo");
        cache.invalidate(ProjectEvent::Changed(ChangeScope::Channels));
        assert_eq!(cache.channel_title(channel, "Renamed"), "Renamed");
        assert_eq!(cache.automation_title(automation, "Other"), "Tempo");
        cache.invalidate(ProjectEvent::Loaded);
        assert_eq!(cache.automation_title(automation, "Other"), "Other");
    }

    #[test]
    fn envelopes_reuse_values_and_paths_until_the_playlist_changes() {
        let cache = ClipCache::default();
        let id = ClipId(7);
        let shape = EnvelopeShape {
            automation: AutomationId(1),
            offset: Tick::ZERO,
            length: Tick(100),
            width: 50.0_f32.to_bits(),
        };
        let (body, visible) = (bounds(0.0, 50.0), bounds(0.0, 50.0));
        assert!(cache.envelope(id, shape, &ramp(), body, visible).is_some());
        let values = |cache: &ClipCache| cache.envelopes.borrow()[&id].values.clone();
        let first = values(&cache);
        // Scrolling moves the clip but keeps its sampled values.
        let moved = (bounds(30.0, 50.0), bounds(30.0, 40.0));
        assert!(
            cache
                .envelope(id, shape, &ramp(), moved.0, moved.1)
                .is_some()
        );
        assert!(Rc::ptr_eq(&first, &values(&cache)));
        cache.invalidate(ProjectEvent::Changed(ChangeScope::Tempo));
        assert!(Rc::ptr_eq(&first, &values(&cache)));
        cache.invalidate(ProjectEvent::Changed(ChangeScope::Playlist));
        assert!(cache.envelopes.borrow().is_empty());
        // Too wide to sample whole.
        let wide = EnvelopeShape {
            width: (ENVELOPE_STEP * (MAX_ENVELOPE_SAMPLES + 1) as f32).to_bits(),
            ..shape
        };
        assert!(cache.envelope(id, wide, &ramp(), body, visible).is_none());
    }

    #[test]
    fn waveforms_follow_their_peaks() {
        let cache = ClipCache::default();
        let id = ClipId(3);
        let peaks = peaks();
        let first = cache
            .waveform(id, &peaks, 0..400, 4.0, WaveLook::default())
            .unwrap();
        let again = cache
            .waveform(id, &peaks, 0..400, 4.0, WaveLook::default())
            .unwrap();
        assert!(Rc::ptr_eq(&first, &again));
        let zoomed = cache
            .waveform(id, &peaks, 0..400, 8.0, WaveLook::default())
            .unwrap();
        assert_eq!(zoomed.marks.len(), 8);
        let reloaded = Arc::new((*peaks).clone());
        let remeasured = cache
            .waveform(id, &reloaded, 0..400, 8.0, WaveLook::default())
            .unwrap();
        assert!(!Rc::ptr_eq(&zoomed, &remeasured));
        cache.invalidate(ProjectEvent::Changed(ChangeScope::Samples));
        assert!(cache.waves.borrow().is_empty());
        assert!(
            cache
                .waveform(
                    id,
                    &peaks,
                    0..400,
                    (MAX_WAVE_COLUMNS + 1) as f32,
                    WaveLook::default()
                )
                .is_none()
        );
    }
}
