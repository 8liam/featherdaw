//! Loop Slicer: plays the slices of one loop from consecutive keys. The blob
//! holds the loop file and the slice starts; slicing runs where the loop is
//! loaded (the app or the control crate), decoding in factory creation, never
//! on the audio thread.
//!
//! Each slice repitches by resampling. Its formant shift runs a spectral
//! envelope warp per voice; Chop Mode keeps the formants where the loop had
//! them while the pitch moves, for vocal chops and pitched-down tags. The
//! warp's latency is pre-rolled from the slice at note-on, so chops stay on
//! the beat.
//!
//! Slices start on the note's own frame with an attack of at least 1 ms and
//! fade out over their last 1.5 ms, or over their own Fade Out when that is
//! longer. Slice n plays from base key + n unless the blob maps the keys.

mod layout;
pub(super) use layout::layout;
mod config;
mod reader;
mod state;
#[cfg(test)]
mod tests;

use super::dsp::FormantWarp;
use super::instrument::*;
use super::sample_kit::{Bank, BlobController, CUT_FADE_MS, balance, load, same_default};
use super::sampler::sample::Sample;
use super::segments::{self, Segmented};
use crate::config::CHANNELS;
use crate::{
    EventKind, NoteEvent, ParamDescriptor, ParamId, PluginError, ProcessBlock, ProcessSetup,
    Processor, ProcessorFactory, ProcessorId, ProcessorInfo, ProcessorInstance, ProcessorState,
};

use crate::ParamUnit::{Milliseconds, None as Unitless, Percent, Semitones};
use Scale::{Linear, Log, Steps, Toggle};
pub use config::MAX_SLICES;
use config::{
    CENTS_PER_SEMITONE, CUT_GROUPS, MAX_KEY, MIN_ATTACK_MS, OVERVIEW_COLUMNS, VOICES, WARP_UNITY,
};
use reader::{SliceReader, SliceSpan};
pub use state::{SliceKey, SlicerLoop, slice_sources};

pub const SLICER_ID: &str = "openstudio.slicer";

const GLOBALS: [Param; 5] = [
    Param("Base Key (MIDI)", 0.0, 127.0, 60.0, Steps(Unitless)),
    Param("Attack", 0.5, 1_000.0, 1.0, Log(Milliseconds)),
    Param("Release", 1.0, 5_000.0, 40.0, Log(Milliseconds)),
    Param("Cut Itself", 0.0, 1.0, 1.0, Toggle),
    Param("Level", 0.0, 1.0, 0.85, Linear(Percent)),
];
const FIELDS: [Param; 4] = [
    Param("Pitch", -24.0, 24.0, 0.0, Linear(Semitones)),
    Param("Gain", 0.0, 1.0, 1.0, Linear(Percent)),
    Param("Pan", -1.0, 1.0, 0.0, Linear(Percent)),
    Param("Reverse", 0.0, 1.0, 0.0, Toggle),
];
const BANK: Bank = Bank {
    globals: &GLOBALS,
    fields: &FIELDS,
    count: MAX_SLICES,
    group: "Slice",
    default_for: same_default,
};
/// Chop mode settings, appended after the first bank so saved ids keep
/// their meaning. Off and zero by default, so old projects sound the same.
const CHOP_GLOBALS: [Param; 1] = [Param("Chop Mode", 0.0, 1.0, 0.0, Toggle)];
const CHOP_FIELDS: [Param; 2] = [
    Param("Fine", -100.0, 100.0, 0.0, Linear(Unitless)),
    Param("Formant", -12.0, 12.0, 0.0, Linear(Semitones)),
];
const CHOP_BANK: Bank = Bank {
    globals: &CHOP_GLOBALS,
    fields: &CHOP_FIELDS,
    count: MAX_SLICES,
    group: "Slice",
    default_for: same_default,
};
/// First id of the chop bank: one past the last id of the first.
const CHOP_BASE: usize = GLOBALS.len() + MAX_SLICES * FIELDS.len();

/// Per-slice shape settings, appended after the chop bank. At their defaults
/// a slice follows the loop's envelope, joins no cut group and keeps its
/// length.
const SHAPE_FIELDS: [Param; 4] = [
    // 0 follows the loop's own Attack and Release.
    Param("Attack", 0.0, 1_000.0, 0.0, Linear(Milliseconds)),
    Param("Release", 0.0, 5_000.0, 0.0, Linear(Milliseconds)),
    Param("Cut Group", 0.0, CUT_GROUPS, 0.0, Steps(Unitless)),
    Param("Stretch", 0.25, 4.0, 1.0, Log(Percent)),
];
const SHAPE_BANK: Bank = Bank {
    globals: &[],
    fields: &SHAPE_FIELDS,
    count: MAX_SLICES,
    group: "Slice",
    default_for: same_default,
};
/// First id of the shape bank: one past the last id of the chop bank.
const SHAPE_BASE: usize = CHOP_BASE + CHOP_GLOBALS.len() + MAX_SLICES * CHOP_FIELDS.len();

/// Per-slice fade into the slice's end, appended after the shape bank.
const FADE_FIELDS: [Param; 1] = [Param("Fade Out", 0.0, 1_000.0, 0.0, Linear(Milliseconds))];
const FADE_BANK: Bank = Bank {
    globals: &[],
    fields: &FADE_FIELDS,
    count: MAX_SLICES,
    group: "Slice",
    default_for: same_default,
};
/// First id of the fade bank: one past the last id of the shape bank.
const FADE_BASE: usize = SHAPE_BASE + MAX_SLICES * SHAPE_FIELDS.len();

/// Id of the base key parameter: the key that plays slice 1.
pub const SLICER_BASE_KEY: ParamId = ParamId(0);
/// Id of Chop Mode, which keeps the formants while the pitch moves.
pub const SLICER_CHOP_MODE: ParamId = ParamId(CHOP_BASE as u32);
const ATTACK: usize = 1;
const RELEASE: usize = 2;
const CUT: usize = 3;
const LEVEL: usize = 4;
const PITCH: usize = 0;
const GAIN: usize = 1;
const PAN: usize = 2;
const REVERSE: usize = 3;
const CHOP: usize = CHOP_BASE;
const FINE: usize = 0;
const FORMANT: usize = 1;
const SLICE_ATTACK: usize = 0;
const SLICE_RELEASE: usize = 1;
const CUT_GROUP: usize = 2;
const STRETCH: usize = 3;
const FADE_OUT: usize = 0;

/// Every parameter: the first bank, then the chop, shape and fade banks
/// after it.
fn descriptors() -> Vec<ParamDescriptor> {
    let mut all = BANK.descriptors();
    for (base, bank) in [
        (CHOP_BASE, &CHOP_BANK),
        (SHAPE_BASE, &SHAPE_BANK),
        (FADE_BASE, &FADE_BANK),
    ] {
        all.extend(bank.descriptors().into_iter().map(|mut descriptor| {
            descriptor.id = ParamId(descriptor.id.0 + base as u32);
            descriptor
        }));
    }
    all
}

/// Id of a chop bank `field` of `slice`.
fn chop_id(slice: usize, field: usize) -> usize {
    CHOP_BASE + CHOP_BANK.id(slice, field)
}

/// Id of a shape bank `field` of `slice`.
fn shape_id(slice: usize, field: usize) -> usize {
    SHAPE_BASE + SHAPE_BANK.id(slice, field)
}

/// Id of a fade bank `field` of `slice`.
fn fade_id(slice: usize, field: usize) -> usize {
    FADE_BASE + FADE_BANK.id(slice, field)
}

/// Ids of every setting of `slice`, always in the same order.
fn slice_ids(slice: usize) -> impl Iterator<Item = ParamId> {
    (0..FIELDS.len())
        .map(move |field| BANK.id(slice, field))
        .chain((0..CHOP_FIELDS.len()).map(move |field| chop_id(slice, field)))
        .chain((0..SHAPE_FIELDS.len()).map(move |field| shape_id(slice, field)))
        .chain((0..FADE_FIELDS.len()).map(move |field| fade_id(slice, field)))
        .map(|id| ParamId(id as u32))
}

/// Gives slice n the settings slice `sources[n]` had, and slices past the
/// end of `sources` their defaults, so settings stay with their audio when
/// markers are added or removed.
pub fn move_slice_params(state: &mut ProcessorState, sources: &[usize]) {
    let old = state.clone();
    for slice in 0..MAX_SLICES {
        let values: Vec<Option<f64>> = match sources.get(slice) {
            Some(source) if *source < MAX_SLICES => {
                slice_ids(*source).map(|id| old.param(id)).collect()
            }
            _ => vec![None; slice_ids(slice).count()],
        };
        for (id, value) in slice_ids(slice).zip(values) {
            state.set_param(id, value);
        }
    }
}

/// The key that plays slice 1 for a slicer saved as `state`.
pub fn slicer_base_key(state: &ProcessorState) -> u8 {
    let value = state
        .param(SLICER_BASE_KEY)
        .unwrap_or(GLOBALS[SLICER_BASE_KEY.0 as usize].3);
    value.clamp(0.0, 127.0).round() as u8
}

/// Settings of one slice, for a chop. Everything a chop does not set goes
/// back to its default.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SliceSettings {
    /// Play backwards.
    pub reverse: bool,
    /// Whole semitones, -24 to 24.
    pub semitones: f64,
    /// Fine tune, -100 to 100 cents.
    pub cents: f64,
    /// Formant shift in semitones, -12 to 12.
    pub formant: f64,
    /// Length against the slice as recorded, 0.25 to 4.
    pub stretch: f64,
    /// 0 to 1.
    pub gain: f64,
    /// 0 to 1000 ms; 0 follows the slicer's attack.
    pub fade_in_ms: f64,
    /// 0 to 1000 ms.
    pub fade_out_ms: f64,
}

impl Default for SliceSettings {
    fn default() -> Self {
        Self {
            reverse: false,
            semitones: 0.0,
            cents: 0.0,
            formant: 0.0,
            stretch: 1.0,
            gain: 1.0,
            fade_in_ms: 0.0,
            fade_out_ms: 0.0,
        }
    }
}

/// Saves `settings` in `state`, one per slice from the first; slices past
/// the end go back to their defaults.
pub fn set_slice_settings(state: &mut ProcessorState, settings: &[SliceSettings]) {
    move_slice_params(state, &[]);
    let default = SliceSettings::default();
    for (slice, set) in settings.iter().enumerate().take(MAX_SLICES) {
        for (id, value, plain) in [
            (
                BANK.id(slice, REVERSE),
                f64::from(u8::from(set.reverse)),
                0.0,
            ),
            (BANK.id(slice, PITCH), set.semitones, default.semitones),
            (BANK.id(slice, GAIN), set.gain, default.gain),
            (chop_id(slice, FINE), set.cents, default.cents),
            (chop_id(slice, FORMANT), set.formant, default.formant),
            (shape_id(slice, STRETCH), set.stretch, default.stretch),
            (
                shape_id(slice, SLICE_ATTACK),
                set.fade_in_ms,
                default.fade_in_ms,
            ),
            (
                fade_id(slice, FADE_OUT),
                set.fade_out_ms,
                default.fade_out_ms,
            ),
        ] {
            if value != plain {
                state.set_param(ParamId(id as u32), Some(value));
            }
        }
    }
}

pub(super) fn factory() -> impl ProcessorFactory {
    SlicerFactory(info(SLICER_ID, "Loop Slicer"))
}

struct SlicerFactory(ProcessorInfo);

impl ProcessorFactory for SlicerFactory {
    fn info(&self) -> &ProcessorInfo {
        &self.0
    }

    fn create(&self, state: &ProcessorState) -> Result<ProcessorInstance, PluginError> {
        let layout = if state.blob.0.is_empty() {
            None
        } else {
            Some(
                SlicerLoop::from_blob(&state.blob).ok_or_else(|| PluginError::InvalidState {
                    id: ProcessorId::new(SLICER_ID),
                    reason: "expected a loop slicer JSON blob".into(),
                })?,
            )
        };
        let audio = layout.as_ref().and_then(|layout| load(&layout.path));
        let overview = audio.as_ref().map(|audio| audio.overview(OVERVIEW_COLUMNS));
        let params = descriptors();
        let mut processor = Slicer::new(audio, layout.as_ref(), params.clone());
        for param in &params {
            let value = state.param(param.id).unwrap_or(param.default);
            processor.set_param(param.id, value);
        }
        Ok(ProcessorInstance {
            processor: Box::new(processor),
            controller: Box::new(BlobController {
                params,
                blob: state.blob.clone(),
                overview,
            }),
        })
    }
}

#[derive(Default)]
struct SliceVoice {
    head: SliceReader,
    /// Index of the slice, for its envelope.
    slice: usize,
    /// Its cut group, 0 for none.
    group: f64,
    gains: [f64; CHANNELS],
    /// Formant warp of the voice's own `FormantWarp`, or `None` to play the
    /// slice as read.
    warp: Option<f64>,
    /// Frames still to flush out of the warp once the slice has ended.
    tail: usize,
}

struct Slicer {
    audio: Option<Sample>,
    /// Source frame range of each slice.
    regions: Vec<(usize, usize)>,
    /// Slice and repitch in semitones of each key, by its distance from the
    /// base key plus `MAX_KEY`.
    keys: Vec<Option<(usize, f64)>>,
    params: Vec<f64>,
    limits: Vec<ParamDescriptor>,
    rate: f64,
    voices: Voices<SliceVoice>,
    /// One formant warp per voice slot, allocated in `prepare`.
    warps: Vec<FormantWarp>,
}

/// The next frame of a voice: read straight, or through its formant warp,
/// which is `latency` frames behind and flushed with silence at the end.
fn next_frame(
    data: &mut SliceVoice,
    warp: Option<&mut FormantWarp>,
    audio: &Sample,
) -> Option<[f64; CHANNELS]> {
    let read = data.head.read(audio);
    let (Some(amount), Some(warp)) = (data.warp, warp) else {
        return read;
    };
    if read.is_none() {
        data.tail = data.tail.checked_sub(1)?;
    }
    let input = read.unwrap_or_default().map(|sample| sample as f32);
    Some(warp.tick(input, amount).map(f64::from))
}

/// The envelope of `slice`: its own times, or the loop's where they are 0.
fn envelope(params: &[f64], slice: usize, rate: f64) -> Adsr {
    let time = |field: usize, shared: usize| match params[shape_id(slice, field)] {
        own if own > 0.0 => own,
        _ => params[shared],
    };
    let attack = time(SLICE_ATTACK, ATTACK).max(MIN_ATTACK_MS);
    let release = time(SLICE_RELEASE, RELEASE);
    Adsr::new([attack, 1.0, 1.0, release], rate)
}

/// What each key plays: the key map of `layout`, or `slices` slices on
/// consecutive keys from the base key.
fn key_table(layout: Option<&SlicerLoop>, slices: usize) -> Vec<Option<(usize, f64)>> {
    let mut table = vec![None; (2 * MAX_KEY + 1) as usize];
    let mapped = layout.map_or(&[][..], |layout| &layout.keys);
    for key in mapped {
        let index = usize::try_from(i32::from(key.offset) + MAX_KEY);
        if let Some(slot) = index.ok().and_then(|index| table.get_mut(index)) {
            let semitones = f64::from(key.cents) / CENTS_PER_SEMITONE;
            *slot = Some((usize::from(key.slice), semitones));
        }
    }
    if mapped.is_empty() {
        let first = MAX_KEY as usize;
        for (slice, slot) in table[first..].iter_mut().take(slices).enumerate() {
            *slot = Some((slice, 0.0));
        }
    }
    table
}

impl Slicer {
    fn new(
        audio: Option<Sample>,
        layout: Option<&SlicerLoop>,
        limits: Vec<ParamDescriptor>,
    ) -> Self {
        let regions = match (&audio, layout) {
            (Some(audio), Some(layout)) => {
                // The decoder keeps the file's rate, so this scale is 1 unless
                // the file changed since it was sliced.
                let scale = audio.rate / f64::from(layout.sample_rate);
                let length = audio.frames.len();
                let frame = |at: u64| ((at as f64 * scale).round() as usize).min(length);
                (0..layout.starts.len())
                    .map(|index| (frame(layout.starts[index]), frame(layout.slice_end(index))))
                    .filter(|(first, end)| end > first)
                    .collect()
            }
            _ => Vec::new(),
        };
        Self {
            audio,
            keys: key_table(layout, regions.len()),
            regions,
            params: limits.iter().map(|param| param.default).collect(),
            limits,
            rate: DEFAULT_RATE,
            voices: Voices::default(),
            warps: Vec::new(),
        }
    }

    fn field(&self, slice: usize, field: usize) -> f64 {
        self.params[BANK.id(slice, field)]
    }

    fn note_on(&mut self, note: NoteEvent) {
        let Some(audio) = &self.audio else { return };
        let base = self.params[SLICER_BASE_KEY.0 as usize] as i32;
        let Some(&Some((slice, repitch))) = usize::try_from(i32::from(note.key) - base + MAX_KEY)
            .ok()
            .and_then(|index| self.keys.get(index))
        else {
            return;
        };
        let Some(&(first, end)) = self.regions.get(slice) else {
            return;
        };
        // A grouped slice cuts its own group; Cut Itself makes one more group
        // of every slice outside the groups.
        let group = self.params[shape_id(slice, CUT_GROUP)];
        if group > 0.0 || self.params[CUT] > 0.0 {
            let fade = CUT_FADE_MS * 0.001 * self.rate;
            for slot in &mut self.voices.slots {
                if slot.data.group == group {
                    slot.data.head.cut(fade);
                }
            }
        }
        let direction = if self.field(slice, REVERSE) > 0.0 {
            -1.0
        } else {
            1.0
        };
        // The slice's fine tune plus the note's own fine pitch.
        let cents = self.params[chop_id(slice, FINE)] + f64::from(note.fine_pitch);
        let fine = cents / CENTS_PER_SEMITONE;
        let pitch = ratio(self.field(slice, PITCH) + repitch + fine);
        let step = direction * audio.rate / self.rate * pitch;
        let gain = self.field(slice, GAIN) * f64::from(note.velocity.clamp(0.0, 1.0));
        let [left, right] = balance(self.field(slice, PAN));
        // Resampling moves the formants with the pitch; chop mode moves them
        // back, and the formant shift moves them on from there.
        let kept = if self.params[CHOP] > 0.0 { pitch } else { 1.0 };
        let warp = kept / ratio(self.params[chop_id(slice, FORMANT)]);
        let warp = ((warp - 1.0).abs() > WARP_UNITY).then_some(warp);
        let span = SliceSpan {
            first,
            end,
            step,
            stretch: self.params[shape_id(slice, STRETCH)],
            fade_out_ms: self.params[fade_id(slice, FADE_OUT)],
        };
        let slot = self.voices.start(note, VOICES);
        slot.data = SliceVoice {
            head: SliceReader::start(span, self.rate),
            slice,
            group,
            gains: [left * gain, right * gain],
            warp,
            tail: 0,
        };
        let started: *const Slot<SliceVoice> = slot;
        let Some(index) = self
            .voices
            .slots
            .iter()
            .position(|slot| std::ptr::eq(slot, started))
        else {
            return;
        };
        let data = &mut self.voices.slots[index].data;
        match self.warps.get_mut(index) {
            Some(formants) if warp.is_some() => {
                // Fill the warp's latency from the slice, so its output lines
                // up with the note.
                formants.reset();
                data.tail = formants.latency();
                for _ in 0..formants.latency() {
                    next_frame(data, Some(formants), audio);
                }
            }
            _ => data.warp = None,
        }
    }
}

impl Segmented for Slicer {
    fn event(&mut self, event: &EventKind) {
        match *event {
            EventKind::NoteOn(note) => self.note_on(note),
            EventKind::NoteOff(note) => self.voices.release(Some(note)),
            EventKind::AllNotesOff => self.voices.release(None),
            EventKind::Param { id, value } => self.set_param(id, value),
            EventKind::PitchBend { .. } | EventKind::NoteExpression(_) => {}
        }
    }

    fn render(&mut self, _inputs: [&[f32]; CHANNELS], [left, right]: [&mut [f32]; CHANNELS]) {
        left.fill(0.0);
        right.fill(0.0);
        let Some(audio) = &self.audio else { return };
        let level = self.params[LEVEL];
        for (index, slot) in self.voices.slots.iter_mut().enumerate() {
            if slot.note.is_none() {
                continue;
            }
            let amp = envelope(&self.params, slot.data.slice, self.rate);
            let mut warp = self.warps.get_mut(index);
            for (left, right) in left.iter_mut().zip(right.iter_mut()) {
                if !slot.amp.active() {
                    break;
                }
                let Some(frame) = next_frame(&mut slot.data, warp.as_deref_mut(), audio) else {
                    slot.amp = Envelope::default();
                    break;
                };
                let gain = slot.amp.next(amp) * level;
                *left += (frame[0] * slot.data.gains[0] * gain) as f32;
                *right += (frame[1] * slot.data.gains[1] * gain) as f32;
            }
        }
        for sample in left.iter_mut().chain(right) {
            *sample = output(f64::from(*sample));
        }
    }
}

impl Processor for Slicer {
    fn prepare(&mut self, setup: &ProcessSetup) {
        let rate = f64::from(setup.sample_rate.max(1));
        if rate != self.rate || self.warps.is_empty() {
            self.warps = (0..VOICES)
                .map(|_| {
                    let mut warp = FormantWarp::default();
                    warp.allocate(rate);
                    warp
                })
                .collect();
        }
        self.rate = rate;
    }

    fn reset(&mut self) {
        self.voices = Voices::default();
    }

    fn process(&mut self, block: &mut ProcessBlock<'_>) {
        segments::run(self, block);
    }

    fn set_param(&mut self, id: ParamId, value: f64) {
        let index = id.0 as usize;
        if let (Some(slot), Some(limit)) = (self.params.get_mut(index), self.limits.get(index)) {
            *slot = limit.clamp(value);
        }
    }
}
