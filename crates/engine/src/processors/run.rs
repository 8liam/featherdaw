//! Running instruments and effects for one block.

use std::sync::atomic::Ordering;

use studio_core::{RenderChannel, StereoPeak};
use studio_plugin::config::CHANNELS;
use studio_plugin::{EventKind, ProcessBlock};

use super::rack::{Installed, ProcessorRack, forward};
use crate::config::OUTPUT_CHANNELS;
use crate::mixer::smoothing::Smoothed;
use crate::voice::sampler::voice_gains;

/// Calls into a processor. One that is not realtime safe runs inside an
/// allocation permit, so the `alloc-check` build does not abort on it.
pub(super) fn guarded<T>(realtime_safe: bool, call: impl FnOnce() -> T) -> T {
    #[cfg(feature = "alloc-check")]
    if !realtime_safe {
        return assert_no_alloc::permit_alloc(call);
    }
    #[cfg(not(feature = "alloc-check"))]
    let _ = realtime_safe;
    call()
}

/// What a slot plays in this block.
#[derive(Debug, Clone, Copy)]
enum Role {
    /// An instrument, with the mixer track its notes are forwarded to.
    Instrument { forward: Option<usize> },
    /// An effect on mixer `track`; `keyed` says the sidechain buffer holds
    /// a key for this block.
    Effect { track: usize, keyed: bool },
}

/// Whether an event is a note event an effect can follow.
fn is_note(kind: &EventKind) -> bool {
    matches!(
        kind,
        EventKind::NoteOn(_)
            | EventKind::NoteOff(_)
            | EventKind::AllNotesOff
            | EventKind::PitchBend { .. }
            | EventKind::NoteExpression(_)
    )
}

/// Reads a processor's latency again after a parameter change, such as a
/// lookahead, or when it says it changed. Returns whether it changed.
fn refresh_latency(installed: &mut Installed) -> bool {
    let processor = &installed.processor.0;
    let latency = guarded(installed.realtime_safe, || processor.latency());
    let changed = latency != installed.latency;
    installed.latency = latency;
    changed
}

impl ProcessorRack {
    /// Follows the volume, pan and mute of an instrument channel.
    pub(crate) fn set_gains(&mut self, slot: u32, channel: &RenderChannel, snap: bool) {
        let ramp = self.ramp;
        let Some(gains) = self.gains.get_mut(slot as usize) else {
            return;
        };
        let volume = if channel.muted {
            0.0
        } else {
            channel.volume.max(0.0)
        };
        let (left, right) = voice_gains(volume, channel.pan);
        for (gain, target) in gains.iter_mut().zip([left, right]) {
            if snap {
                gain.snap(target);
            } else {
                gain.set_target(target, ramp);
            }
        }
    }

    /// Processes one slot from `inputs` into `outputs` with its queued events.
    /// An instrument's note events, or the ones it sends out itself, are also
    /// forwarded to its channel's note target; an effect that accepts notes gets those forwarded to its
    /// track, on their frames. A key reaches an effect only if it has a
    /// sidechain input. Returns false when the slot is empty.
    fn run(&mut self, slot: u32, frames: usize, role: Role) -> bool {
        if let Role::Instrument { forward } = role {
            self.retarget_notes(slot, forward);
        }
        let Some(installed) = self.slots.get_mut(slot as usize).and_then(Option::as_mut) else {
            return false;
        };
        self.events.clear();
        for (target, event) in &self.pending {
            if *target == slot {
                self.events.push(*event);
            }
        }
        self.pending.retain(|(target, _)| *target != slot);
        self.slot_events[slot as usize].queued = 0;
        if let Role::Effect { track, .. } = role
            && installed.accepts_notes
        {
            for (to, event) in &self.forwarded {
                if *to == track && !self.events.push(*event) {
                    self.dropped = self.dropped.saturating_add(1);
                }
            }
        }
        let (effect, keyed) = match role {
            Role::Instrument { .. } => (false, false),
            Role::Effect { keyed, .. } => (true, keyed),
        };
        // An effect follows the song position of the audio it is given.
        let transport = if effect {
            self.transport.behind(self.input_late, self.sample_rate)
        } else {
            self.transport
        };
        let [in_left, in_right] = &self.inputs;
        let inputs = if effect {
            [&in_left[..frames], &in_right[..frames]]
        } else {
            [&self.silence[..frames]; CHANNELS]
        };
        let [key_left, key_right] = &self.sidechain;
        let sidechain = (effect && keyed && installed.sidechain_input)
            .then(|| [&key_left[..frames], &key_right[..frames]]);
        let [out_left, out_right] = &mut self.outputs;
        let mut block = ProcessBlock {
            frames,
            inputs,
            outputs: [&mut out_left[..frames], &mut out_right[..frames]],
            sidechain,
            events: self.events.as_slice(),
            transport,
        };
        let processor = &mut installed.processor.0;
        if let Some(deadline) = self.deadline {
            processor.set_deadline(deadline);
        }
        guarded(installed.realtime_safe, || processor.process(&mut block));
        self.missed_deadline |= processor.missed_deadline();
        if let Role::Instrument {
            forward: Some(track),
        } = role
        {
            let notes = processor.note_output();
            for event in notes.unwrap_or(self.events.as_slice()) {
                if is_note(&event.kind) {
                    forward(&mut self.forwarded, &mut self.dropped, track, *event);
                }
            }
        }
        let changed = processor.take_latency_change()
            || self
                .events
                .as_slice()
                .iter()
                .any(|event| matches!(event.kind, EventKind::Param { .. }));
        if changed && refresh_latency(installed) {
            self.revision = self.revision.wrapping_add(1);
        }
        let mut invalid = false;
        for output in block.outputs {
            for sample in output {
                if !sample.is_finite() {
                    *sample = 0.0;
                    invalid = true;
                }
            }
        }
        if invalid {
            self.non_finite_output.store(true, Ordering::Relaxed);
        }
        true
    }

    /// Runs an instrument and adds its output, after channel gains, into an
    /// interleaved bus. Its note events are also forwarded to mixer track
    /// `forward`, when the channel has a note target. Returns the loudest
    /// values added.
    pub(crate) fn run_instrument(
        &mut self,
        slot: u32,
        forward: Option<usize>,
        bus: &mut [f32],
    ) -> StereoPeak {
        let frames = bus.len() / OUTPUT_CHANNELS;
        let mut peak = StereoPeak::default();
        if !self.run(slot, frames, Role::Instrument { forward }) {
            return peak;
        }
        let Some([left_gain, right_gain]) = self.gains.get_mut(slot as usize) else {
            return peak;
        };
        let [left, right] = &self.outputs;
        let frames_out = bus.as_chunks_mut::<OUTPUT_CHANNELS>().0;
        for ((frame, left), right) in frames_out.iter_mut().zip(left).zip(right) {
            let (left, right) = (left * left_gain.tick(), right * right_gain.tick());
            frame[0] += left;
            frame[1] += right;
            peak.left = peak.left.max(left.abs());
            peak.right = peak.right.max(right.abs());
        }
        peak
    }

    /// Runs an effect in place on an interleaved bus, blending `wet` of the
    /// result with the dry signal, frame by frame: `dry` when given, which
    /// lines the dry signal up with a latent effect, or else the bus as it
    /// came in. `key` is the track's interleaved sidechain input, if it
    /// receives any. `track` is the mixer track the effect sits on, whose
    /// forwarded notes it gets if it accepts notes. An empty slot passes
    /// audio unchanged.
    pub(crate) fn run_effect(
        &mut self,
        slot: u32,
        track: usize,
        wet: &mut Smoothed,
        bus: &mut [f32],
        dry: Option<&[f32]>,
        key: Option<&[f32]>,
    ) {
        let frames = bus.len() / OUTPUT_CHANNELS;
        deinterleave(bus, &mut self.inputs);
        if let Some(key) = key {
            deinterleave(key, &mut self.sidechain);
        }
        let role = Role::Effect {
            track,
            keyed: key.is_some(),
        };
        if !self.run(slot, frames, role) || wet.is_silent() {
            return;
        }
        if let Some(dry) = dry {
            bus.copy_from_slice(dry);
        }
        let [left, right] = &self.outputs;
        let frames_out = bus.as_chunks_mut::<OUTPUT_CHANNELS>().0;
        for ((frame, left), right) in frames_out.iter_mut().zip(left).zip(right) {
            let mix = wet.tick();
            let dry = 1.0 - mix;
            frame[0] = frame[0] * dry + left * mix;
            frame[1] = frame[1] * dry + right * mix;
        }
    }

    /// Ends a block: parameter changes for processors that did not run are
    /// applied directly, and every other leftover event is dropped.
    pub(crate) fn finish_block(&mut self) {
        for (slot, event) in &self.pending {
            self.slot_events[*slot as usize].queued = 0;
            let EventKind::Param { id, value } = event.kind else {
                continue;
            };
            if let Some(installed) = self.slots.get_mut(*slot as usize).and_then(Option::as_mut) {
                let processor = &mut installed.processor.0;
                guarded(installed.realtime_safe, || processor.set_param(id, value));
                if refresh_latency(installed) {
                    self.revision = self.revision.wrapping_add(1);
                }
            }
        }
        self.pending.clear();
        self.forwarded.clear();
    }
}

/// Copies interleaved stereo into the front of two planar buffers.
fn deinterleave(interleaved: &[f32], [left, right]: &mut [Vec<f32>; CHANNELS]) {
    let frames = interleaved.as_chunks::<OUTPUT_CHANNELS>().0;
    for ((frame, left), right) in frames.iter().zip(left.iter_mut()).zip(right.iter_mut()) {
        *left = frame[0];
        *right = frame[1];
    }
}
