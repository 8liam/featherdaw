//! Mixer strips, routing and summing.

use studio_core::{
    MAX_CHANNELS, MAX_EFFECT_SLOTS, MAX_MIXER_SENDS, MAX_MIXER_TRACKS, RenderChannel, RenderEffect,
    RenderMixerTrack, StereoPeak,
};
use studio_utils::gain::pan_law;

use super::delay::{DelayFeeder, DelayLines, Tap, crossfade_frames};
use super::live_loudness::LiveLoudness;
use super::meter::{decay_over, fall_stereo, mean_square_coefficient, smooth_power};
use super::smoothing::{Smoothed, ramp_frames};
use super::stereo;
use crate::config::{MASTER_TRACK, MAX_DELAY_COMPENSATION_FRAMES, OUTPUT_CHANNELS};
use crate::processors::rack::ProcessorRack;

#[derive(Clone, Copy)]
struct Strip {
    settings: RenderMixerTrack,
    left: Smoothed,
    right: Smoothed,
    /// Gain of each entry of `settings.sends`.
    sends: [Smoothed; MAX_MIXER_SENDS],
    /// Wet share each entry of `settings.effects` plays at, so mix changes
    /// and switching an effect on or off fade instead of clicking.
    wet: [Smoothed; MAX_EFFECT_SLOTS],
    meter: StereoPeak,
    /// Mean square per side after the fader, smoothed over `RMS_SECONDS`.
    power: StereoPeak,
    /// Loudest sample of the last stretch, after the effects and stereo
    /// tools and before the fader. Peak controllers follow it.
    level: f32,
    /// Frames the bus input trails the song once every source lines up.
    arrival: usize,
    /// How long the bus input waits, so it lines up with routed signals
    /// that went through latent effects.
    input_delay: Tap,
    /// How long the output waits on its way to `route_to`.
    route_delay: Tap,
    /// How long the output waits on its way to each send destination.
    send_delays: [Tap; MAX_MIXER_SENDS],
    /// How long the dry signal of each effect waits, so it lines up with
    /// the wet signal of an effect mixed below 100%.
    dry_delays: [Tap; MAX_EFFECT_SLOTS],
}

const UNITY: RenderMixerTrack = RenderMixerTrack {
    volume: 1.0,
    pan: 0.0,
    muted: false,
    solo: false,
    route_to: 0,
    effects: [None; MAX_EFFECT_SLOTS],
    sends: [None; MAX_MIXER_SENDS],
    stereo: studio_core::RenderStereo::NEUTRAL,
};

/// Tracks as bits of a mask, so reachability needs no allocation.
type TrackSet = u64;
const _: () = assert!(MAX_MIXER_TRACKS <= TrackSet::BITS as usize);

/// Preallocated stereo buses for every mixer track. `RenderSong::mixer` is
/// indexed by mixer track number; the processing order is derived here.
pub(crate) struct Mixer {
    strips: [Strip; MAX_MIXER_TRACKS],
    buses: Vec<f32>,
    /// The sidechain input of every track, laid out like `buses`: the sum of
    /// the sidechain sends it receives.
    sidechains: Vec<f32>,
    /// Tracks that receive at least one sidechain send.
    keyed: TrackSet,
    bus_len: usize,
    count: usize,
    order: [usize; MAX_MIXER_TRACKS],
    sample_rate: u32,
    ramp: u32,
    /// Delay compensation lines: the input of each track, then its output,
    /// then the metronome.
    delays: DelayLines,
    /// The `ProcessorRack::revision` value the delays were computed for, or
    /// `None` after the routing changed.
    compensated: Option<u64>,
    /// Frames the master output trails the song: what every path waits plus
    /// the master's own effects.
    latency: usize,
    /// How long the metronome waits.
    click_delay: Tap,
    /// Frames a delay change crossfades over.
    fade: u32,
    /// Whether the next delays apply at once, with nothing to fade from.
    snap_delays: bool,
    /// The instrument of each song channel.
    instruments: [Option<Instrument>; MAX_CHANNELS],
    /// One instrument's output on its way to the bus.
    instrument_out: Vec<f32>,
    /// The delayed dry signal of the effect running now.
    dry: Vec<f32>,
    /// The track printed while recording, if any.
    print_track: Option<usize>,
    /// That track after its effects and stereo tools, before its fader,
    /// laid out like one bus.
    print: Vec<f32>,
    /// Momentary loudness of the master output.
    loudness: LiveLoudness,
}

/// Delay line holding a track's output, after the input lines.
const fn output_line(track: usize) -> usize {
    MAX_MIXER_TRACKS + track
}

/// Delay line holding the metronome, after the output lines.
const CLICK_LINE: usize = MAX_MIXER_TRACKS * 2;
/// Delay line holding an instrument channel's output, after the metronome.
const fn channel_line(channel: usize) -> usize {
    CLICK_LINE + 1 + channel
}

/// Delay line holding the dry signal of a partly mixed effect, after the
/// channels.
const fn dry_line(track: usize, effect: usize) -> usize {
    channel_line(MAX_CHANNELS) + track * MAX_EFFECT_SLOTS + effect
}

/// Everything that can use a delay line.
const DELAY_USERS: usize = dry_line(MAX_MIXER_TRACKS, 0);

/// A channel played by an instrument processor.
#[derive(Clone, Copy)]
struct Instrument {
    slot: u32,
    /// Bus the channel writes into.
    track: usize,
    /// How long its output waits, so it lines up with the slowest source
    /// of that bus.
    delay: Tap,
}

impl Mixer {
    /// A mixer and the UI thread's end of its delay line memory.
    pub(crate) fn new(sample_rate: u32, max_block_frames: usize) -> (Self, DelayFeeder) {
        let bus_len = max_block_frames * OUTPUT_CHANNELS;
        let (delays, feeder) = DelayLines::new(DELAY_USERS, max_block_frames);
        let mut mixer = Self {
            strips: [Strip {
                settings: UNITY,
                left: Smoothed::default(),
                right: Smoothed::default(),
                sends: [Smoothed::default(); MAX_MIXER_SENDS],
                wet: [Smoothed::default(); MAX_EFFECT_SLOTS],
                meter: StereoPeak::default(),
                power: StereoPeak::default(),
                level: 0.0,
                arrival: 0,
                input_delay: Tap::default(),
                route_delay: Tap::default(),
                send_delays: [Tap::default(); MAX_MIXER_SENDS],
                dry_delays: [Tap::default(); MAX_EFFECT_SLOTS],
            }; MAX_MIXER_TRACKS],
            buses: vec![0.0; bus_len * MAX_MIXER_TRACKS],
            sidechains: vec![0.0; bus_len * MAX_MIXER_TRACKS],
            keyed: 0,
            bus_len,
            count: 1,
            order: [MASTER_TRACK; MAX_MIXER_TRACKS],
            sample_rate,
            ramp: ramp_frames(sample_rate),
            delays,
            compensated: None,
            latency: 0,
            click_delay: Tap::default(),
            fade: crossfade_frames(sample_rate),
            snap_delays: true,
            instruments: [None; MAX_CHANNELS],
            instrument_out: vec![0.0; bus_len],
            dry: vec![0.0; bus_len],
            print_track: None,
            print: vec![0.0; bus_len],
            loudness: LiveLoudness::new(sample_rate),
        };
        mixer.load(&[], &[], true);
        (mixer, feeder)
    }

    /// Takes over the strips and instrument channels of a new song. `snap`
    /// skips the ramps.
    pub(crate) fn load(
        &mut self,
        tracks: &[RenderMixerTrack],
        channels: &[RenderChannel],
        snap: bool,
    ) {
        self.count = tracks.len().clamp(1, MAX_MIXER_TRACKS);
        for (index, strip) in self.strips.iter_mut().enumerate() {
            let settings = tracks.get(index).copied().unwrap_or(UNITY);
            // A different processor in a position starts at its own mix
            // rather than fading from the one it replaced.
            for ((wet, old), new) in strip
                .wet
                .iter_mut()
                .zip(strip.settings.effects)
                .zip(settings.effects)
            {
                if old.map(|effect| effect.slot) != new.map(|effect| effect.slot) {
                    wet.snap(new.map_or(0.0, RenderEffect::wet));
                }
            }
            strip.settings = settings;
        }
        for (index, instrument) in self.instruments.iter_mut().enumerate() {
            let channel = channels.get(index);
            let Some(slot) = channel.and_then(|channel| channel.instrument) else {
                *instrument = None;
                continue;
            };
            let track = channel.map_or(MASTER_TRACK, |channel| usize::from(channel.mixer_track));
            let track = if track < self.count {
                track
            } else {
                MASTER_TRACK
            };
            let delay = instrument.map(|old| old.delay).unwrap_or_default();
            *instrument = Some(Instrument { slot, track, delay });
        }
        self.route();
        self.compensated = None;
        self.snap_delays |= snap;
        self.update_targets(snap);
    }

    pub(crate) fn settings(&self, track: usize) -> Option<&RenderMixerTrack> {
        self.strips.get(track).map(|strip| &strip.settings)
    }

    /// Applies a live change.
    pub(crate) fn edit(&mut self, track: usize, change: impl FnOnce(&mut RenderMixerTrack)) {
        if track < self.count {
            let soloing = self.soloing();
            change(&mut self.strips[track].settings);
            // Without solo every strip is audible, so the others keep their
            // targets. Automation edits a strip every few dozen frames.
            if soloing || self.soloing() {
                self.update_targets(false);
            } else {
                retarget(&mut self.strips[track], true, self.ramp, false);
            }
        }
    }

    /// Applies a live change to the effect at `index` of `track`. Delays are
    /// worked out again when the change adds or removes latency or a dry path.
    pub(crate) fn edit_effect(
        &mut self,
        track: usize,
        index: usize,
        change: impl FnOnce(&mut RenderEffect),
    ) {
        if track >= self.count {
            return;
        }
        let Some(Some(effect)) = self.strips[track].settings.effects.get_mut(index) else {
            return;
        };
        let paths = |effect: &RenderEffect| {
            let wet = effect.wet();
            (wet > 0.0, wet < 1.0)
        };
        let before = paths(effect);
        change(effect);
        if paths(effect) != before {
            self.compensated = None;
        }
        self.update_targets(false);
    }

    /// The bus a source routed to `track` writes into. Unknown tracks use master.
    pub(crate) fn bus_index(&self, track: u16) -> usize {
        let index = usize::from(track);
        if index < self.count {
            index
        } else {
            MASTER_TRACK
        }
    }

    /// `frames` of a track's bus, starting at `offset`.
    pub(crate) fn bus(&mut self, track: usize, offset: usize, frames: usize) -> &mut [f32] {
        let start = track * self.bus_len + offset * OUTPUT_CHANNELS;
        &mut self.buses[start..start + frames * OUTPUT_CHANNELS]
    }

    pub(crate) fn clear(&mut self, frames: usize) {
        for track in 0..self.count {
            self.bus(track, 0, frames).fill(0.0);
            if self.keyed & 1 << track != 0 {
                let start = track * self.bus_len;
                self.sidechains[start..start + frames * OUTPUT_CHANNELS].fill(0.0);
            }
        }
        if self.print_track.is_some() {
            self.print[..frames * OUTPUT_CHANNELS].fill(0.0);
        }
    }

    /// Loudest sample of a track in the last processed stretch, after its
    /// effects and before its fader. 0.0 for unknown tracks.
    pub(crate) fn level(&self, track: usize) -> f32 {
        self.strips
            .get(track)
            .filter(|_| track < self.count)
            .map_or(0.0, |strip| strip.level)
    }

    /// Frames the master output trails the song after delay compensation.
    pub(crate) fn latency(&self) -> usize {
        self.latency
    }

    /// Works out the delays again if the routing or a latency changed, or
    /// new delay memory arrived.
    pub(crate) fn refresh(&mut self, processors: &ProcessorRack) {
        if self.delays.adopt() {
            self.compensated = None;
        }
        if self.compensated != Some(processors.revision) {
            self.compensate(processors);
            self.compensated = Some(processors.revision);
        }
    }

    /// Works out the delays and allocates the memory they need right away.
    /// For offline rendering, where allocating is allowed.
    pub(crate) fn fit_delays(&mut self, processors: &ProcessorRack) {
        self.refresh(processors);
        if self.delays.fit_now() {
            self.compensated = None;
            self.refresh(processors);
        }
    }

    /// Starts a stretch of `frames` at `offset`: brings the delays up to
    /// date and holds back what voices wrote into each bus. Instruments are
    /// added after this, through `add_instrument`.
    pub(crate) fn prepare(&mut self, offset: usize, frames: usize, processors: &ProcessorRack) {
        self.refresh(processors);
        self.delay_inputs(offset, frames);
    }

    /// The instrument slot of a channel.
    pub(crate) fn instrument(&self, channel: usize) -> Option<u32> {
        self.instruments
            .get(channel)?
            .map(|instrument| instrument.slot)
    }

    /// A cleared buffer of `frames` for an instrument to write into before
    /// `add_instrument`.
    pub(crate) fn instrument_out(&mut self, frames: usize) -> &mut [f32] {
        let out = &mut self.instrument_out[..frames * OUTPUT_CHANNELS];
        out.fill(0.0);
        out
    }

    /// Adds what a channel's instrument wrote into `instrument_out` to its
    /// bus, held back by the channel's delay.
    pub(crate) fn add_instrument(&mut self, channel: usize, offset: usize, frames: usize) {
        let Some(Some(instrument)) = self.instruments.get_mut(channel) else {
            return;
        };
        let len = frames * OUTPUT_CHANNELS;
        let start = instrument.track * self.bus_len + offset * OUTPUT_CHANNELS;
        let bus = self.buses[start..start + len]
            .as_chunks_mut::<OUTPUT_CHANNELS>()
            .0;
        let user = channel_line(channel);
        if !self.delays.has_line(user) {
            for (frame, added) in bus
                .iter_mut()
                .zip(self.instrument_out[..len].as_chunks::<OUTPUT_CHANNELS>().0)
            {
                frame[0] += added[0];
                frame[1] += added[1];
            }
            return;
        }
        self.delays.write(user, &self.instrument_out[..len]);
        let delayed = self
            .delays
            .read_tap(user, &mut instrument.delay, frames, self.fade);
        for (frame, added) in bus.iter_mut().zip(delayed) {
            frame[0] += added[0];
            frame[1] += added[1];
        }
    }

    /// Captures `track` after its effects from the next `process` on.
    pub(crate) fn set_print_track(&mut self, track: Option<usize>) {
        self.print_track = track.filter(|track| *track < MAX_MIXER_TRACKS);
    }

    /// The printed track's `frames` from `offset`, as written by the last
    /// `process`: interleaved stereo after the effects, before the fader.
    pub(crate) fn printed(&self, offset: usize, frames: usize) -> &[f32] {
        let start = offset * OUTPUT_CHANNELS;
        &self.print[start..start + frames * OUTPUT_CHANNELS]
    }

    /// Frames the effects of `track` delay its input, as the delay
    /// compensation counts them.
    pub(crate) fn effect_latency(&self, track: usize, processors: &ProcessorRack) -> usize {
        self.strips.get(track).map_or(0, |strip| {
            strip
                .settings
                .effects
                .iter()
                .flatten()
                .filter(|effect| effect.wet() > 0.0)
                .map(|effect| processors.latency(effect.slot) as usize)
                .sum()
        })
    }

    /// Runs every strip, effects first, and writes the master into `out`.
    /// `clicks` is the mono metronome for the same frames. It is added after
    /// the master strip, held back by the master's latency so it stays on
    /// the beat. Call `prepare` first.
    pub(crate) fn process(
        &mut self,
        out: &mut [f32],
        clicks: &[f32],
        offset: usize,
        processors: &mut ProcessorRack,
    ) {
        let frames = out.len() / OUTPUT_CHANNELS;
        let decay = decay_over(frames, self.sample_rate);
        let smoothing = mean_square_coefficient(frames, self.sample_rate);
        let len = frames * OUTPUT_CHANNELS;
        for position in 0..self.count {
            let track = self.order[position];
            let target = usize::from(self.strips[track].settings.route_to);
            let effects = self.strips[track].settings.effects;
            let strip = &mut self.strips[track];
            let mut peak = StereoPeak::default();
            let mut energy = StereoPeak::default();
            let start = track * self.bus_len + offset * OUTPUT_CHANNELS;
            let bus = &mut self.buses[start..start + len];
            let key = (self.keyed & 1 << track != 0).then(|| &self.sidechains[start..start + len]);
            let mut late = strip.arrival;
            for (index, effect) in effects.iter().enumerate() {
                let Some(effect) = effect else {
                    continue;
                };
                processors.input_late = late;
                if effect.wet() > 0.0 {
                    late += processors.latency(effect.slot) as usize;
                }
                let wet = &mut strip.wet[index];
                // A disabled effect that has faded out does not run.
                if !effect.enabled && wet.is_silent() {
                    continue;
                }
                let user = dry_line(track, index);
                if !self.delays.has_line(user) {
                    processors.run_effect(effect.slot, track, wet, bus, None, key);
                    continue;
                }
                self.delays.write(user, bus);
                let tap = &mut strip.dry_delays[index];
                let delayed = self.delays.read_tap(user, tap, frames, self.fade);
                let dry = &mut self.dry[..len];
                for (frame, delayed) in dry
                    .as_chunks_mut::<OUTPUT_CHANNELS>()
                    .0
                    .iter_mut()
                    .zip(delayed)
                {
                    *frame = delayed;
                }
                processors.run_effect(effect.slot, track, wet, bus, Some(dry), key);
            }
            let tools = strip.settings.stereo;
            let neutral = stereo::is_neutral(tools);
            let mut level = 0.0_f32;
            let print_start = offset * OUTPUT_CHANNELS;
            let mut print = (self.print_track == Some(track)).then(|| {
                self.print[print_start..print_start + len]
                    .as_chunks_mut::<OUTPUT_CHANNELS>()
                    .0
                    .iter_mut()
            });
            for frame in bus.as_chunks_mut::<OUTPUT_CHANNELS>().0 {
                if !neutral {
                    stereo::apply(frame, tools);
                }
                if let Some(printed) = print.as_mut().and_then(Iterator::next) {
                    *printed = *frame;
                }
                level = level.max(frame[0].abs()).max(frame[1].abs());
                frame[0] *= strip.left.tick();
                frame[1] *= strip.right.tick();
                peak.left = peak.left.max(frame[0].abs());
                peak.right = peak.right.max(frame[1].abs());
                energy.left += frame[0] * frame[0];
                energy.right += frame[1] * frame[1];
            }
            strip.meter = fall_stereo(strip.meter, peak, decay);
            strip.power = smooth_power(strip.power, energy, frames, smoothing);
            strip.level = level;
            self.delays
                .write(output_line(track), &self.buses[start..start + len]);
            if track == MASTER_TRACK {
                out.copy_from_slice(&self.buses[start..start + len]);
                self.loudness.feed(out.as_chunks::<OUTPUT_CHANNELS>().0);
                self.add_clicks(out, clicks);
                continue;
            }
            let destination = target * self.bus_len + offset * OUTPUT_CHANNELS;
            let bus = self.buses[destination..destination + len]
                .as_chunks_mut::<OUTPUT_CHANNELS>()
                .0;
            let strip = &mut self.strips[track];
            if let Some(written) =
                self.delays
                    .written(output_line(track), &strip.route_delay, frames)
            {
                for (frame, written) in bus.iter_mut().zip(written) {
                    frame[0] += written[0];
                    frame[1] += written[1];
                }
            } else {
                let routed = self.delays.read_tap(
                    output_line(track),
                    &mut strip.route_delay,
                    frames,
                    self.fade,
                );
                for (frame, delayed) in bus.iter_mut().zip(routed) {
                    for (sample, delayed) in frame.iter_mut().zip(delayed) {
                        *sample += delayed;
                    }
                }
            }
            self.add_sends(track, offset, frames);
        }
        self.delays.advance(frames);
        for strip in &mut self.strips[self.count..] {
            strip.meter = fall_stereo(strip.meter, StereoPeak::default(), decay);
            strip.power = smooth_power(strip.power, StereoPeak::default(), frames, smoothing);
        }
    }

    /// Holds back what voices wrote into each bus by the track's input delay.
    fn delay_inputs(&mut self, offset: usize, frames: usize) {
        let len = frames * OUTPUT_CHANNELS;
        for track in 0..self.count {
            let start = track * self.bus_len + offset * OUTPUT_CHANNELS;
            let bus = &mut self.buses[start..start + len];
            if self.delays.has_line(track) {
                self.delays.write(track, bus);
                let tap = &mut self.strips[track].input_delay;
                let delayed = self.delays.read_tap(track, tap, frames, self.fade);
                for (frame, delayed) in bus
                    .as_chunks_mut::<OUTPUT_CHANNELS>()
                    .0
                    .iter_mut()
                    .zip(delayed)
                {
                    *frame = delayed;
                }
            }
        }
    }

    /// Adds the metronome into the master output, `latency` frames late.
    fn add_clicks(&mut self, out: &mut [f32], clicks: &[f32]) {
        let frames = out.len() / OUTPUT_CHANNELS;
        self.delays.write_mono(CLICK_LINE, clicks);
        let delayed = self
            .delays
            .read_tap(CLICK_LINE, &mut self.click_delay, frames, self.fade);
        for (frame, click) in out
            .as_chunks_mut::<OUTPUT_CHANNELS>()
            .0
            .iter_mut()
            .zip(delayed)
        {
            for (sample, click) in frame.iter_mut().zip(click) {
                *sample += click;
            }
        }
    }

    /// Adds a track's post-fader output into each send destination: its bus,
    /// or its sidechain input for a sidechain send.
    fn add_sends(&mut self, track: usize, offset: usize, frames: usize) {
        let len = frames * OUTPUT_CHANNELS;
        let strip = &mut self.strips[track];
        for (index, send) in strip.settings.sends.iter().enumerate() {
            let Some(send) = send else {
                break;
            };
            let destination = usize::from(send.to) * self.bus_len + offset * OUTPUT_CHANNELS;
            let buses = if send.sidechain {
                &mut self.sidechains
            } else {
                &mut self.buses
            };
            let gain = &mut strip.sends[index];
            let bus = buses[destination..destination + len]
                .as_chunks_mut::<OUTPUT_CHANNELS>()
                .0;
            if let Some(written) =
                self.delays
                    .written(output_line(track), &strip.send_delays[index], frames)
            {
                for (frame, written) in bus.iter_mut().zip(written) {
                    let level = gain.tick();
                    frame[0] += written[0] * level;
                    frame[1] += written[1] * level;
                }
                continue;
            }
            let sent = self.delays.read_tap(
                output_line(track),
                &mut strip.send_delays[index],
                frames,
                self.fade,
            );
            for (frame, delayed) in bus.iter_mut().zip(sent) {
                let level = gain.tick();
                for (sample, delayed) in frame.iter_mut().zip(delayed) {
                    *sample += delayed * level;
                }
            }
        }
    }

    /// Works out the delays that line every path up at master. A track's
    /// output is late by the latency of its effects on top of its input; each
    /// bus waits for its latest input, instruments included, and every earlier
    /// input is held back by the difference. Delays are capped at `MAX_DELAY_COMPENSATION_FRAMES`.
    /// Lines go to the users with a delay.
    fn compensate(&mut self, processors: &ProcessorRack) {
        let mut arrival = [0_usize; MAX_MIXER_TRACKS];
        let mut output = [0_usize; MAX_MIXER_TRACKS];
        let instrument_latency = |instrument: &Instrument| {
            (processors.latency(instrument.slot) as usize).min(MAX_DELAY_COMPENSATION_FRAMES)
        };
        for instrument in self.instruments.iter().flatten() {
            arrival[instrument.track] =
                arrival[instrument.track].max(instrument_latency(instrument));
        }
        for position in 0..self.count {
            let track = self.order[position];
            let latency: usize = self.strips[track]
                .settings
                .effects
                .iter()
                .flatten()
                .filter(|effect| effect.wet() > 0.0)
                .map(|effect| processors.latency(effect.slot) as usize)
                .sum();
            if track == MASTER_TRACK {
                self.latency = arrival[track] + latency;
            }
            output[track] = (arrival[track] + latency).min(MAX_DELAY_COMPENSATION_FRAMES);
            for destination in self.destinations(track) {
                arrival[destination] = arrival[destination].max(output[track]);
            }
        }
        let wait = |track: usize, to: usize| {
            arrival
                .get(to)
                .map_or(0, |arrival| arrival.saturating_sub(output[track]))
        };
        let (fade, snap) = (self.fade, std::mem::take(&mut self.snap_delays));
        // A path without a line played undelayed, so it fades from there.
        for (track, strip) in self.strips.iter_mut().enumerate() {
            if !self.delays.has_line(track) {
                strip.input_delay.clear();
            }
            if !self.delays.has_line(output_line(track)) {
                strip.route_delay.clear();
                strip.send_delays.iter_mut().for_each(Tap::clear);
            }
            for (index, tap) in strip.dry_delays.iter_mut().enumerate() {
                if !self.delays.has_line(dry_line(track, index)) {
                    tap.clear();
                }
            }
        }
        if !self.delays.has_line(CLICK_LINE) {
            self.click_delay.clear();
        }
        for (channel, instrument) in self.instruments.iter_mut().enumerate() {
            let Some(instrument) = instrument else {
                continue;
            };
            if !self.delays.has_line(channel_line(channel)) {
                instrument.delay.clear();
            }
            let wait = arrival[instrument.track] - instrument_latency(instrument);
            instrument.delay.set(wait, fade, snap);
        }
        for (track, strip) in self.strips.iter_mut().enumerate() {
            strip.arrival = arrival[track];
            strip.input_delay.set(arrival[track], fade, snap);
            let route = if track == MASTER_TRACK {
                0
            } else {
                wait(track, usize::from(strip.settings.route_to))
            };
            strip.route_delay.set(route, fade, snap);
            for (tap, effect) in strip.dry_delays.iter_mut().zip(strip.settings.effects) {
                let dry = effect.filter(|effect| effect.wet() > 0.0 && effect.wet() < 1.0);
                let latency = dry.map_or(0, |effect| processors.latency(effect.slot) as usize);
                tap.set(latency.min(MAX_DELAY_COMPENSATION_FRAMES), fade, snap);
            }
            for (delay, send) in strip.send_delays.iter_mut().zip(strip.settings.sends) {
                delay.set(
                    send.map_or(0, |send| wait(track, usize::from(send.to))),
                    fade,
                    snap,
                );
            }
        }
        self.click_delay.set(self.latency, fade, snap);
        let mut needs = [0_usize; DELAY_USERS];
        for (track, strip) in self.strips.iter().enumerate().take(self.count) {
            for (index, tap) in strip.dry_delays.iter().enumerate() {
                needs[dry_line(track, index)] = tap.reach();
            }
            needs[track] = strip.input_delay.reach();
            needs[output_line(track)] = strip
                .send_delays
                .iter()
                .fold(strip.route_delay.reach(), |longest, tap| {
                    longest.max(tap.reach())
                });
        }
        needs[CLICK_LINE] = self.click_delay.reach();
        for (channel, instrument) in self.instruments.iter().enumerate() {
            needs[channel_line(channel)] =
                instrument.map_or(0, |instrument| instrument.delay.reach());
        }
        self.delays.assign(&needs);
    }

    pub(crate) fn meters(&self, meters: &mut [StereoPeak; MAX_MIXER_TRACKS]) {
        for (meter, strip) in meters.iter_mut().zip(&self.strips) {
            *meter = strip.meter;
        }
    }

    /// RMS per track, linear.
    pub(crate) fn rms(&self, rms: &mut [StereoPeak; MAX_MIXER_TRACKS]) {
        for (rms, strip) in rms.iter_mut().zip(&self.strips) {
            *rms = StereoPeak {
                left: strip.power.left.sqrt(),
                right: strip.power.right.sqrt(),
            };
        }
    }

    /// Momentary loudness of the master output, in LUFS.
    pub(crate) fn loudness(&self) -> Option<f32> {
        self.loudness.momentary()
    }

    /// Tracks whose audio a strip feeds: its route, then its audio sends.
    /// Sidechain sends only key effects, so solo does not follow them.
    fn audio_destinations(&self, track: usize) -> impl Iterator<Item = usize> + '_ {
        let settings = &self.strips[track].settings;
        let feeds = track != MASTER_TRACK;
        std::iter::once(usize::from(settings.route_to))
            .chain(
                settings
                    .sends
                    .iter()
                    .map_while(|send| *send)
                    .filter(|send| !send.sidechain)
                    .map(|send| usize::from(send.to)),
            )
            .filter(move |_| feeds)
    }

    /// Tracks a strip feeds: its route, then its sends, sidechain sends
    /// included, so a key is ready before the track it keys. Master feeds
    /// nothing.
    fn destinations(&self, track: usize) -> impl Iterator<Item = usize> + '_ {
        let settings = &self.strips[track].settings;
        let feeds = track != MASTER_TRACK;
        std::iter::once(usize::from(settings.route_to))
            .chain(
                settings
                    .sends
                    .iter()
                    .map_while(|send| Some(usize::from((*send)?.to))),
            )
            .filter(move |_| feeds)
    }

    /// Orders tracks so each one runs before every destination, master last.
    /// A route that is missing or part of a loop is replaced by master, and
    /// sends that point nowhere valid or close a loop are dropped.
    fn route(&mut self) {
        for track in 1..self.count {
            let direct = usize::from(self.strips[track].settings.route_to);
            let mut at = track;
            for _ in 0..self.count {
                if at == MASTER_TRACK {
                    break;
                }
                let next = usize::from(self.strips[at].settings.route_to);
                at = if next < self.count {
                    next
                } else {
                    MASTER_TRACK
                };
            }
            if at != MASTER_TRACK || direct >= self.count {
                self.strips[track].settings.route_to = MASTER_TRACK as u16;
            }
        }
        // Every route now ends at master.
        let count = self.count;
        for (track, strip) in self.strips.iter_mut().enumerate() {
            let sends = &mut strip.settings.sends;
            let mut kept = 0;
            for index in 0..sends.len() {
                if let Some(send) = sends[index]
                    && track != MASTER_TRACK
                    && track < count
                    && usize::from(send.to) != track
                    && usize::from(send.to) < count
                {
                    sends[kept] = Some(send);
                    kept += 1;
                }
            }
            sends[kept..].fill(None);
        }
        let placed = self.sort_tracks();
        if placed < self.count {
            // A send closes a loop. Routes alone cannot, so drop the sends of
            // the tracks that could not be placed and sort again.
            let placed = self.order[..placed]
                .iter()
                .fold(0, |set: TrackSet, &track| set | 1 << track);
            for track in 0..self.count {
                if placed & 1 << track == 0 {
                    self.strips[track].settings.sends = [None; MAX_MIXER_SENDS];
                }
            }
            self.sort_tracks();
        }
        self.keyed = self.strips[..self.count]
            .iter()
            .flat_map(|strip| strip.settings.sends.iter().map_while(|send| *send))
            .filter(|send| send.sidechain)
            .fold(0, |set, send| set | 1 << send.to);
    }

    /// Kahn's sort into `order`. Returns how many tracks were placed, fewer
    /// than all when the graph has a loop.
    fn sort_tracks(&mut self) -> usize {
        let mut incoming = [0_usize; MAX_MIXER_TRACKS];
        for track in 0..self.count {
            for destination in self.destinations(track) {
                incoming[destination] += 1;
            }
        }
        let mut ready = [0_usize; MAX_MIXER_TRACKS];
        let mut ready_len = 0;
        for track in (0..self.count).rev() {
            if incoming[track] == 0 {
                ready[ready_len] = track;
                ready_len += 1;
            }
        }
        let mut placed = 0;
        self.order = [usize::MAX; MAX_MIXER_TRACKS];
        while ready_len > 0 {
            ready_len -= 1;
            let track = ready[ready_len];
            self.order[placed] = track;
            placed += 1;
            for destination in self.destinations(track) {
                incoming[destination] -= 1;
                if incoming[destination] == 0 {
                    ready[ready_len] = destination;
                    ready_len += 1;
                }
            }
        }
        placed
    }

    /// For each track, the set of tracks its output reaches, itself
    /// included: through every edge, or only through audio when `audio`.
    fn reach(&self, audio: bool) -> [TrackSet; MAX_MIXER_TRACKS] {
        let mut reach = [0; MAX_MIXER_TRACKS];
        // Destinations come later in `order`, so walk it backwards.
        for &track in self.order[..self.count].iter().rev() {
            let mut set = 1 << track;
            if audio {
                for destination in self.audio_destinations(track) {
                    set |= reach[destination];
                }
            } else {
                for destination in self.destinations(track) {
                    set |= reach[destination];
                }
            }
            reach[track] = set;
        }
        reach
    }

    /// FL solo: soloed inserts stay audible, along with everything that feeds
    /// them and everything they feed, through routes and sends. A track that
    /// keys a soloed one through a sidechain send stays live so the key
    /// survives, but a soloed track does not wake the tracks it keys.
    fn audible(&self) -> [bool; MAX_MIXER_TRACKS] {
        let soloed = |track: usize| track != MASTER_TRACK && self.strips[track].settings.solo;
        if !self.soloing() {
            return [true; MAX_MIXER_TRACKS];
        }
        let (feeds, reach) = (self.reach(false), self.reach(true));
        let soloed_set = (1..self.count)
            .filter(|&track| soloed(track))
            .fold(0, |set: TrackSet, track| set | 1 << track);
        let downstream = (0..self.count)
            .filter(|&track| soloed_set & 1 << track != 0)
            .fold(0, |set, track| set | reach[track]);
        let mut audible = [false; MAX_MIXER_TRACKS];
        audible[MASTER_TRACK] = true;
        for (track, audible) in audible.iter_mut().enumerate().take(self.count) {
            if feeds[track] & soloed_set != 0 || downstream & 1 << track != 0 {
                *audible = true;
            }
        }
        audible
    }

    /// Whether any insert is soloed.
    fn soloing(&self) -> bool {
        (1..self.count).any(|track| self.strips[track].settings.solo)
    }

    fn update_targets(&mut self, snap: bool) {
        let audible = self.audible();
        let ramp = self.ramp;
        for (strip, audible) in self.strips.iter_mut().zip(audible) {
            retarget(strip, audible, ramp, snap);
        }
    }
}

/// Moves a strip's fader, pan and send gains towards its settings.
fn retarget(strip: &mut Strip, audible: bool, ramp: u32, snap: bool) {
    let settings = &strip.settings;
    let gain = if settings.muted || !audible {
        0.0
    } else {
        settings.volume.max(0.0)
    };
    // Constant power, scaled so a centered strip passes audio unchanged.
    // The -3 dB of a centered pan is applied once, at the sampler voice.
    let (left, right) = pan_law(settings.pan);
    let (left, right) = (
        gain * left * std::f32::consts::SQRT_2,
        gain * right * std::f32::consts::SQRT_2,
    );
    let levels = settings
        .sends
        .map(|send| send.map_or(0.0, |send| send.level.max(0.0)));
    let wets = settings
        .effects
        .map(|effect| effect.map_or(0.0, RenderEffect::wet));
    if snap {
        strip.left.snap(left);
        strip.right.snap(right);
        for (gain, level) in strip.sends.iter_mut().zip(levels) {
            gain.snap(level);
        }
        for (wet, target) in strip.wet.iter_mut().zip(wets) {
            wet.snap(target);
        }
    } else {
        strip.left.set_target(left, ramp);
        strip.right.set_target(right, ramp);
        for (gain, level) in strip.sends.iter_mut().zip(levels) {
            gain.set_target(level, ramp);
        }
        for (wet, target) in strip.wet.iter_mut().zip(wets) {
            wet.set_target(target, ramp);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn track(route_to: u16, solo: bool) -> RenderMixerTrack {
        RenderMixerTrack {
            route_to,
            effects: Default::default(),
            sends: [None; studio_core::MAX_MIXER_SENDS],
            stereo: studio_core::RenderStereo::NEUTRAL,
            solo,
            ..UNITY
        }
    }

    #[test]
    fn delay_memory_starts_small() {
        let mixer = Mixer::new(48_000, crate::config::MAX_BLOCK_FRAMES).0;
        assert!(
            mixer.delays.bytes() < 512 * 1024,
            "{}",
            mixer.delays.bytes()
        );
    }

    #[test]
    fn sources_run_before_destinations() {
        let mut mixer = Mixer::new(48_000, 8).0;
        // 3 feeds 2, 2 feeds 1, 1 feeds master.
        mixer.load(
            &[
                track(0, false),
                track(0, false),
                track(1, false),
                track(2, false),
            ],
            &[],
            true,
        );
        assert_eq!(mixer.order[..4], [3, 2, 1, 0]);
    }

    #[test]
    fn loops_and_missing_destinations_go_to_master() {
        let mut mixer = Mixer::new(48_000, 8).0;
        mixer.load(
            &[
                track(0, false),
                track(2, false),
                track(1, false),
                track(9, false),
            ],
            &[],
            true,
        );
        assert_eq!(mixer.order[3], MASTER_TRACK);
        assert_eq!(mixer.strips[3].settings.route_to, 0);
        assert!(mixer.strips[1].settings.route_to == 0 || mixer.strips[2].settings.route_to == 0);
    }

    fn send(to: u16) -> Option<studio_core::RenderSend> {
        Some(studio_core::RenderSend {
            to,
            level: 1.0,
            sidechain: false,
        })
    }

    #[test]
    fn send_sources_run_before_their_destinations() {
        let mut mixer = Mixer::new(48_000, 8).0;
        // 1 sends to 3 and 3 sends to 2; every route is master.
        let mut tracks = [track(0, false); 4];
        tracks[1].sends[0] = send(3);
        tracks[3].sends[0] = send(2);
        mixer.load(&tracks, &[], true);
        let position = |track| mixer.order.iter().position(|&at| at == track).unwrap();
        assert!(position(1) < position(3));
        assert!(position(3) < position(2));
        assert_eq!(mixer.order[3], MASTER_TRACK);
    }

    #[test]
    fn sends_that_loop_or_point_nowhere_are_dropped() {
        let mut mixer = Mixer::new(48_000, 8).0;
        // 1 routes to 2 and 2 sends back to 1; 3 sends to itself and to 9.
        let mut tracks = [
            track(0, false),
            track(2, false),
            track(0, false),
            track(0, false),
        ];
        tracks[2].sends[0] = send(1);
        tracks[3].sends[0] = send(3);
        tracks[3].sends[1] = send(9);
        mixer.load(&tracks, &[], true);
        assert_eq!(mixer.order[3], MASTER_TRACK);
        assert_eq!(mixer.strips[3].settings.sends[0], None);
        assert_eq!(mixer.strips[2].settings.sends[0], None);
        assert_eq!(mixer.strips[1].settings.route_to, 2);
    }

    #[test]
    fn sidechain_sends_order_and_key_their_target_but_solo_ignores_them() {
        let mut mixer = Mixer::new(48_000, 8).0;
        // 3 keys 1; 2 is soloed and feeds master.
        let mut tracks = [track(0, false); 4];
        tracks[2].solo = true;
        tracks[3].sends[0] = Some(studio_core::RenderSend {
            to: 1,
            level: 1.0,
            sidechain: true,
        });
        mixer.load(&tracks, &[], true);
        let position = |track| mixer.order.iter().position(|&at| at == track).unwrap();
        assert!(position(3) < position(1));
        assert_eq!(mixer.keyed, 1 << 1);
        // Soloing 1 keeps its key source live; soloing 3 leaves 1 silent.
        tracks[2].solo = false;
        tracks[1].solo = true;
        mixer.load(&tracks, &[], true);
        assert_eq!(mixer.audible()[..4], [true, true, false, true]);
        tracks[1].solo = false;
        tracks[3].solo = true;
        mixer.load(&tracks, &[], true);
        assert_eq!(mixer.audible()[..4], [true, false, false, true]);
    }

    #[test]
    fn solo_keeps_the_routing_chain() {
        let mut mixer = Mixer::new(48_000, 8).0;
        // 1 -> 2 (soloed) -> 3 -> master, 4 -> master.
        mixer.load(
            &[
                track(0, false),
                track(2, false),
                track(3, true),
                track(0, false),
                track(0, false),
            ],
            &[],
            true,
        );
        assert_eq!(mixer.audible()[..5], [true, true, true, true, false]);
    }
}
