//! Offline helpers for the instrument tests: render with a moving transport,
//! measure pitch and check that output stays finite and never denormal.

use assert_no_alloc::assert_no_alloc;

use crate::{
    Event, EventKind, NoteEvent, ParamId, ProcessBlock, ProcessSetup, Processor, ProcessorConfig,
    ProcessorId, ProcessorInstance, Registry, TransportInfo,
};

pub(super) const RATE: u32 = 48_000;
pub(super) const BLOCK: usize = 256;
const SETUP: ProcessSetup = ProcessSetup {
    sample_rate: RATE,
    max_block_frames: BLOCK,
};

pub(super) fn instance(id: &str) -> ProcessorInstance {
    Registry::with_builtins()
        .instantiate(&ProcessorConfig::new(ProcessorId::new(id)), &SETUP)
        .expect(id)
}

pub(super) fn param(instance: &ProcessorInstance, name: &str) -> ParamId {
    instance
        .controller
        .params()
        .iter()
        .find(|param| param.name == name)
        .expect(name)
        .id
}

/// Sets a parameter by name, without allocating.
pub(super) fn set(instance: &mut ProcessorInstance, name: &str, value: f64) {
    let id = param(instance, name);
    let processor = &mut instance.processor;
    assert_no_alloc(|| processor.set_param(id, value));
}

/// Sets every parameter to its minimum or maximum.
pub(super) fn set_all(instance: &mut ProcessorInstance, high: bool) {
    let params = instance.controller.params().to_vec();
    for param in params {
        let value = if high { param.max } else { param.min };
        instance.processor.set_param(param.id, value);
    }
}

pub(super) fn note(key: u8) -> NoteEvent {
    NoteEvent {
        key,
        velocity: 1.0,
        channel: 0,
        note_id: None,
        glide: Default::default(),
        fine_pitch: 0.0,
    }
}

pub(super) fn on(key: u8, frame: usize) -> Event {
    Event {
        offset: frame as u32,
        kind: EventKind::NoteOn(note(key)),
    }
}

pub(super) fn off(key: u8, frame: usize) -> Event {
    Event {
        offset: frame as u32,
        kind: EventKind::NoteOff(note(key)),
    }
}

pub(super) fn frames(seconds: f64) -> usize {
    (seconds * f64::from(RATE)) as usize
}

/// Renders `frames` with events at absolute frames. A playing transport
/// advances by each block's length.
pub(super) fn render(
    instance: &mut ProcessorInstance,
    frames: usize,
    events: &[Event],
    transport: TransportInfo,
) -> [Vec<f32>; 2] {
    render_processor(instance.processor.as_mut(), frames, events, transport)
}

/// `render` for a bare processor.
pub(super) fn render_processor(
    processor: &mut dyn Processor,
    frames: usize,
    events: &[Event],
    mut transport: TransportInfo,
) -> [Vec<f32>; 2] {
    assert!(processor.realtime_safe());
    let mut result = [vec![f32::NAN; frames], vec![f32::NAN; frames]];
    let [left, right] = &mut result;
    let silence = [0.0; BLOCK];
    let mut local = Vec::with_capacity(events.len());
    for start in (0..frames).step_by(BLOCK) {
        let end = (start + BLOCK).min(frames);
        local.clear();
        local.extend(events.iter().filter_map(|event| {
            let offset = event.offset as usize;
            (start..end).contains(&offset).then(|| Event {
                offset: (offset - start) as u32,
                kind: event.kind,
            })
        }));
        let mut block = ProcessBlock {
            frames: end - start,
            inputs: [&silence[..end - start]; 2],
            outputs: [&mut left[start..end], &mut right[start..end]],
            sidechain: None,
            events: &local,
            transport,
        };
        assert_no_alloc(|| processor.process(&mut block));
        if transport.playing {
            transport.position_beats +=
                (end - start) as f64 * transport.tempo / 60.0 / f64::from(RATE);
        }
    }
    result
}

/// Asserts every sample is finite, in range and either zero or normal.
pub(super) fn assert_clean(audio: &[Vec<f32>; 2]) {
    for &sample in audio.iter().flatten() {
        assert!(sample.is_finite(), "non-finite sample");
        assert!(sample.abs() <= 1.0, "sample out of range: {sample}");
        assert!(
            sample == 0.0 || sample.abs() >= f32::MIN_POSITIVE,
            "denormal sample {sample:e}"
        );
    }
}

pub(super) fn peak(samples: &[f32]) -> f32 {
    samples
        .iter()
        .fold(0.0, |peak, sample| peak.max(sample.abs()))
}

/// The fundamental by normalized autocorrelation, searched within a fifth of
/// `expected` and refined by parabolic interpolation.
pub(super) fn pitch(samples: &[f32], expected: f64) -> f64 {
    let rate = f64::from(RATE);
    let lag_of = |hz: f64| rate / hz;
    let low = lag_of(expected * 1.5).floor() as usize;
    let high = lag_of(expected / 1.5).ceil() as usize;
    let window = samples.len() - high - 1;
    let score = |lag: usize| {
        let (mut cross, mut a, mut b) = (0.0, 0.0, 0.0);
        for index in 0..window {
            let x = f64::from(samples[index]);
            let y = f64::from(samples[index + lag]);
            cross += x * y;
            a += x * x;
            b += y * y;
        }
        cross / (a * b).sqrt().max(1e-12)
    };
    let scores: Vec<f64> = (low..=high + 1).map(score).collect();
    let best = (1..scores.len() - 1)
        .max_by(|&x, &y| scores[x].total_cmp(&scores[y]))
        .expect("lags");
    let (left, middle, right) = (scores[best - 1], scores[best], scores[best + 1]);
    let shift = 0.5 * (left - right) / (left - 2.0 * middle + right);
    rate / ((low + best) as f64 + shift)
}

/// `note(key)` detuned by `cents` of fine pitch.
pub(super) fn detuned(key: u8, cents: f32) -> NoteEvent {
    NoteEvent {
        fine_pitch: cents,
        ..note(key)
    }
}

/// Cents from the pitch of `plain` to the pitch of `up`, both found near
/// `expected` hertz.
pub(super) fn cents_between(plain: &[f32], up: &[f32], expected: f64) -> f64 {
    let low = pitch(plain, expected);
    let high = pitch(up, low * 2.0_f64.powf(1.0 / 24.0));
    1200.0 * (high / low).log2()
}

/// Asserts `up` sounds half a semitone (50 cents) above `plain`, to within
/// two cents.
pub(super) fn assert_half_semitone_up(plain: &[f32], up: &[f32], expected: f64) {
    let cents = cents_between(plain, up, expected);
    assert!(
        (cents - 50.0).abs() < 2.0,
        "{cents:.2} cents up, expected 50"
    );
}

/// Asserts `observed` is within `cents` of `expected`.
pub(super) fn assert_pitch(observed: f64, expected: f64, cents: f64) {
    let off = 1200.0 * (observed / expected).log2();
    assert!(
        off.abs() < cents,
        "expected {expected:.2} Hz, got {observed:.2} Hz ({off:.1} cents)"
    );
}

/// The most a faster code path may move the output: the RMS of its
/// difference from the old path, in dB against full scale.
pub(super) const MAX_DIFFERENCE_DB: f64 = -100.0;

/// The RMS of `new - old` over both channels, in dB against full scale.
/// Identical renders give negative infinity.
pub(super) fn difference_db(old: &[Vec<f32>; 2], new: &[Vec<f32>; 2]) -> f64 {
    let (sum, count) = old
        .iter()
        .flatten()
        .zip(new.iter().flatten())
        .fold((0.0, 0usize), |(sum, count), (&old, &new)| {
            (sum + (f64::from(new) - f64::from(old)).powi(2), count + 1)
        });
    10.0 * (sum / count.max(1) as f64).log10()
}

/// Renders `prepared` twice with the same events, as the old path and the
/// new one, and asserts the new output stays within [`MAX_DIFFERENCE_DB`]
/// of the old while still making sound.
pub(super) fn assert_matches_old(
    old: &mut dyn Processor,
    new: &mut dyn Processor,
    frames: usize,
    events: &[Event],
) {
    old.prepare(&SETUP);
    new.prepare(&SETUP);
    let old = render_processor(old, frames, events, TransportInfo::default());
    let new = render_processor(new, frames, events, TransportInfo::default());
    assert!(peak(&old[0]) > 0.01, "the old path is silent");
    let difference = difference_db(&old, &new);
    println!("difference from the old path: {difference:.1} dBFS RMS");
    assert!(
        difference < MAX_DIFFERENCE_DB,
        "the new path moves the output by {difference:.1} dBFS RMS"
    );
}

/// The fastest of `runs` renders of `frames`, in nanoseconds per frame.
/// Each run starts from a reset.
pub(super) fn render_ns_per_frame(
    processor: &mut dyn Processor,
    frames: usize,
    events: &[Event],
    runs: usize,
) -> f64 {
    processor.prepare(&SETUP);
    (0..runs)
        .map(|_| {
            processor.reset();
            let start = std::time::Instant::now();
            std::hint::black_box(render_processor(
                processor,
                frames,
                events,
                TransportInfo::default(),
            ));
            start.elapsed().as_nanos() as f64 / frames as f64
        })
        .fold(f64::MAX, f64::min)
}
