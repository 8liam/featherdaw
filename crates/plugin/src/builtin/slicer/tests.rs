use std::path::Path;
use std::time::Instant;

use super::super::instrument_tests::render;
use super::super::test_support::{peak_frequency, rms, tone_power};
use super::*;
use crate::{Event, ProcessorConfig, Registry, StateBlob};

const RATE: u32 = 48_000;
const SLICE: usize = 4_800;
const SETUP: ProcessSetup = ProcessSetup {
    sample_rate: RATE,
    max_block_frames: 256,
};

/// Four slices of constant level 0.1, 0.2, 0.3 and 0.4.
fn steps() -> (Sample, SlicerLoop) {
    let frames = (0..4 * SLICE)
        .map(|frame| {
            let level = 0.1 * (frame / SLICE + 1) as f32;
            [level, level]
        })
        .collect();
    let starts: Vec<u64> = (0..4).map(|slice| (slice * SLICE) as u64).collect();
    let layout = SlicerLoop::new(
        Path::new("/loops/steps.wav"),
        RATE,
        (4 * SLICE) as u64,
        &starts,
    );
    (
        Sample {
            rate: f64::from(RATE),
            frames,
        },
        layout,
    )
}

fn slicer() -> Slicer {
    let (sample, layout) = steps();
    let mut slicer = Slicer::new(Some(sample), Some(&layout), descriptors());
    slicer.prepare(&SETUP);
    slicer.set_param(ParamId(ATTACK as u32), 0.5);
    slicer
}

fn note(key: u8) -> NoteEvent {
    NoteEvent {
        key,
        velocity: 1.0,
        channel: 0,
        note_id: None,
        glide: Default::default(),
        fine_pitch: 0.0,
    }
}

fn on(offset: u32, key: u8) -> Event {
    Event {
        offset,
        kind: EventKind::NoteOn(note(key)),
    }
}

/// The level before the output soft clip.
fn level(sample: f32) -> f64 {
    let sample = f64::from(sample);
    sample / (1.0 - sample.abs())
}

#[test]
fn each_key_plays_its_own_slice() {
    for slice in 0..4_u8 {
        let mut slicer = slicer();
        let [left, right] = render(&mut slicer, SLICE / 2, &[on(0, 60 + slice)]);
        let expected = 0.1 * f64::from(slice + 1) * 0.85;
        assert!(
            (level(left[1_000]) - expected).abs() < 1e-3,
            "slice {slice}: {}",
            level(left[1_000])
        );
        assert_eq!(left[1_000], right[1_000]);
    }
    for key in [59, 64] {
        let mut slicer = slicer();
        let [left, _] = render(&mut slicer, 1_000, &[on(0, key)]);
        assert!(left.iter().all(|sample| *sample == 0.0), "key {key} plays");
    }
}

#[test]
fn a_slice_stops_where_the_next_starts() {
    let mut slicer = slicer();
    let [left, _] = render(&mut slicer, 2 * SLICE, &[on(0, 60)]);
    assert!(left[SLICE - 10] > 0.0);
    assert!(left[SLICE + 10..].iter().all(|sample| *sample == 0.0));
}

#[test]
fn pitch_reverse_gain_and_pan_apply_per_slice() {
    let mut slicer = slicer();
    slicer.set_param(ParamId(BANK.id(0, PITCH) as u32), 12.0);
    let [left, _] = render(&mut slicer, SLICE, &[on(0, 60)]);
    assert!(left[SLICE / 2 - 10] > 0.0);
    assert!(left[SLICE / 2 + 10..].iter().all(|sample| *sample == 0.0));

    // A reversed ramp plays from its end.
    let frames = (0..SLICE)
        .map(|frame| [frame as f32 / SLICE as f32; 2])
        .collect();
    let layout = SlicerLoop::new(Path::new("/ramp.wav"), RATE, SLICE as u64, &[0]);
    let sample = Sample {
        rate: f64::from(RATE),
        frames,
    };
    let mut slicer = Slicer::new(Some(sample), Some(&layout), descriptors());
    slicer.prepare(&SETUP);
    slicer.set_param(ParamId(BANK.id(0, REVERSE) as u32), 1.0);
    let [left, _] = render(&mut slicer, SLICE, &[on(0, 60)]);
    assert!(left[100] > left[2_000] && left[2_000] > left[4_000]);

    let mut slicer = self::slicer();
    slicer.set_param(ParamId(BANK.id(1, GAIN) as u32), 0.5);
    slicer.set_param(ParamId(BANK.id(1, PAN) as u32), -1.0);
    let [left, right] = render(&mut slicer, SLICE / 2, &[on(0, 61)]);
    assert!((level(left[1_000]) - 0.2 * 0.5 * 0.85).abs() < 1e-3);
    assert_eq!(right[1_000], 0.0);
}

#[test]
fn cut_itself_fades_the_last_slice_out() {
    let mut slicer = slicer();
    assert_no_alloc::assert_no_alloc(|| {
        slicer.set_param(ParamId(CUT as u32), 1.0);
        slicer.reset();
    });
    let [left, _] = render(&mut slicer, SLICE, &[on(0, 63), on(1_000, 60)]);
    assert!((level(left[2_000]) - 0.1 * 0.85).abs() < 1e-3);

    let mut slicer = self::slicer();
    slicer.set_param(ParamId(CUT as u32), 0.0);
    let [left, _] = render(&mut slicer, SLICE, &[on(0, 63), on(1_000, 60)]);
    assert!((level(left[2_000]) - 0.5 * 0.85).abs() < 1e-3);
}

#[test]
fn stays_finite_with_every_voice() {
    let mut slicer = slicer();
    slicer.set_param(ParamId(CUT as u32), 0.0);
    for slice in 0..4 {
        slicer.set_param(ParamId(BANK.id(slice, PITCH) as u32), -24.0);
    }
    let events: Vec<Event> = (0..16)
        .map(|index| on(index * 64, 60 + (index % 4) as u8))
        .collect();
    let seconds = 2;
    let [left, right] = render(&mut slicer, RATE as usize * seconds, &events);
    assert!(left.iter().chain(&right).all(|sample| sample.is_finite()));
    assert!(left.iter().any(|sample| *sample != 0.0));
}

#[test]
#[ignore = "wall-clock CPU budget, unreliable on a loaded machine: run with `cargo test -p studio-plugin --release -- --ignored`"]
fn renders_every_voice_within_budget() {
    let mut slicer = slicer();
    for slice in 0..4 {
        set(&mut slicer, shape_id(slice, STRETCH), 4.0);
    }
    slicer.set_param(ParamId(CUT as u32), 0.0);
    for slice in 0..4 {
        slicer.set_param(ParamId(BANK.id(slice, PITCH) as u32), -24.0);
    }
    let events: Vec<Event> = (0..16)
        .map(|index| on(index * 64, 60 + (index % 4) as u8))
        .collect();
    let seconds = 2;
    let started = Instant::now();
    let [left, right] = render(&mut slicer, RATE as usize * seconds, &events);
    let elapsed = started.elapsed().as_secs_f64();
    assert!(left.iter().chain(&right).all(|sample| sample.is_finite()));
    assert!(left.iter().any(|sample| *sample != 0.0));
    assert!(
        elapsed < seconds as f64,
        "rendered {seconds} s in {elapsed:.2} s"
    );
}

#[test]
fn an_empty_slicer_is_silent_and_a_loop_blob_plays() {
    let registry = Registry::with_builtins();
    let mut empty = registry
        .instantiate(&ProcessorConfig::new(ProcessorId::new(SLICER_ID)), &SETUP)
        .expect("empty slicer");
    let [left, _] = render(empty.processor.as_mut(), 1_000, &[on(0, 60)]);
    assert!(left.iter().all(|sample| *sample == 0.0));

    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/packs/Loops/Break - 140 BPM.wav");
    let path = std::path::absolute(path).unwrap();
    let decoded = Sample::load(&StateBlob(path.to_string_lossy().as_bytes().to_vec())).unwrap();
    let frames = decoded.frames.len() as u64;
    let layout = SlicerLoop::new(&path, decoded.rate as u32, frames, &[0, frames / 2]);
    let mut config = ProcessorConfig::new(ProcessorId::new(SLICER_ID));
    config.state.blob = layout.blob();
    let mut instance = registry.instantiate(&config, &SETUP).expect("loop slicer");
    assert_eq!(
        SlicerLoop::from_blob(&instance.controller.save_blob().unwrap()),
        Some(layout)
    );
    let [left, _] = render(instance.processor.as_mut(), RATE as usize / 4, &[on(0, 61)]);
    assert!(left.iter().any(|sample| sample.abs() > 0.01));

    config.state.blob = StateBlob(b"not json".to_vec());
    assert!(registry.instantiate(&config, &SETUP).is_err());
}

#[test]
fn base_key_reads_from_saved_params() {
    let mut state = ProcessorState::default();
    assert_eq!(slicer_base_key(&state), 60);
    state.set_param(SLICER_BASE_KEY, Some(48.0));
    assert_eq!(slicer_base_key(&state), 48);
}

/// FNV-1a over the bits of both channels.
fn hash(output: &[Vec<f32>; 2]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for sample in output.iter().flatten() {
        for byte in sample.to_bits().to_le_bytes() {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(0x0100_0000_01b3);
        }
    }
    hash
}

#[test]
#[cfg_attr(
    not(all(target_os = "macos", target_arch = "aarch64")),
    ignore = "hash was recorded on macOS arm64; libm rounds exp2 differently elsewhere"
)]
fn old_projects_render_as_before() {
    let (sample, layout) = steps();
    let mut slicer = Slicer::new(Some(sample), Some(&layout), descriptors());
    slicer.prepare(&SETUP);
    // Ids saved before chop mode existed: pitch, reverse, gain and pan of
    // slices 1 to 3, attack and level.
    for (id, value) in [
        (1, 2.0),
        (4, 0.7),
        (5, -5.0),
        (8 + 3, 1.0),
        (9, 7.0),
        (10, 0.5),
        (11, -0.5),
    ] {
        slicer.set_param(ParamId(id), value);
    }
    let output = render(
        &mut slicer,
        SLICE * 3,
        &[on(0, 60), on(3_000, 61), on(7_000, 62)],
    );
    // Recorded with the 1.5 ms fade into each slice's end. Without that fade
    // the output still hashes to 0x826b_62e5_b2fc_8ad1, as before chop mode.
    assert_eq!(hash(&output), 0xaa072a3cc8241931);
}

/// A slicer playing one slice of `frames` from `wave`, attack at its least.
fn one_slice(frames: usize, wave: impl Fn(usize) -> f32) -> Slicer {
    let layout = SlicerLoop::new(Path::new("/one.wav"), RATE, frames as u64, &[0]);
    let sample = Sample {
        rate: f64::from(RATE),
        frames: (0..frames).map(|frame| [wave(frame); 2]).collect(),
    };
    let mut slicer = Slicer::new(Some(sample), Some(&layout), descriptors());
    slicer.prepare(&SETUP);
    slicer.set_param(ParamId(ATTACK as u32), 0.5);
    slicer
}

fn tone(freq: f64, amp: f64) -> impl Fn(usize) -> f32 {
    move |frame| {
        (amp * (std::f64::consts::TAU * freq * frame as f64 / f64::from(RATE)).sin()) as f32
    }
}

/// A buzzy tone: the first eight harmonics of `freq`, falling off.
fn buzz(freq: f64) -> impl Fn(usize) -> f32 {
    move |frame| {
        (1..=8)
            .map(|harmonic| {
                let phase = std::f64::consts::TAU * freq * f64::from(harmonic) * frame as f64;
                (0.1 / f64::from(harmonic) * (phase / f64::from(RATE)).sin()) as f32
            })
            .sum()
    }
}

fn set(slicer: &mut Slicer, id: usize, value: f64) {
    slicer.set_param(ParamId(id as u32), value);
}

#[test]
fn chop_pitch_down_an_octave_halves_the_dominant_frequency() {
    for chop in [0.0, 1.0] {
        let mut slicer = one_slice(RATE as usize / 2, tone(880.0, 0.3));
        set(&mut slicer, CHOP, chop);
        set(&mut slicer, BANK.id(0, PITCH), -12.0);
        let [left, _] = render(&mut slicer, RATE as usize, &[on(0, 60)]);
        let body = &left[4_096..40_000];
        let low = tone_power(body, 440.0);
        assert!(low > 100.0 * tone_power(body, 880.0), "chop {chop}");
        let peak = peak_frequency(body, 440.0, 100);
        assert!((peak / 440.0 - 1.0).abs() < 0.002, "chop {chop}: {peak}");
    }
}

#[test]
fn reverse_plays_the_slice_backwards() {
    let frames = SLICE;
    let mut slicer = one_slice(frames, |frame| frame as f32 / frames as f32 * 0.5);
    set(&mut slicer, BANK.id(0, REVERSE), 1.0);
    let [left, _] = render(&mut slicer, frames, &[on(0, 60)]);
    for at in [500, 1_000, 2_400, 4_000] {
        let expected = (frames - 1 - at) as f64 / frames as f64 * 0.5 * 0.85;
        assert!(
            (level(left[at]) - expected).abs() < 1e-4,
            "frame {at}: {} vs {expected}",
            level(left[at])
        );
    }
}

#[test]
fn fine_tune_adds_cents_to_the_pitch() {
    let render_with = |id: usize, value: f64| {
        let mut slicer = one_slice(SLICE, tone(300.0, 0.3));
        set(&mut slicer, id, value);
        render(&mut slicer, SLICE, &[on(0, 60)])
    };
    assert_eq!(
        render_with(chop_id(0, FINE), 100.0),
        render_with(BANK.id(0, PITCH), 1.0)
    );
}

#[test]
fn formant_shift_keeps_pitch_and_timing_but_moves_the_spectrum() {
    let frames = RATE as usize / 2;
    let plain = {
        let mut slicer = one_slice(frames, buzz(220.0));
        render(&mut slicer, frames + 4_000, &[on(0, 60)])
    };
    for chop in [0.0, 1.0] {
        let mut slicer = one_slice(frames, buzz(220.0));
        set(&mut slicer, CHOP, chop);
        set(&mut slicer, chop_id(0, FORMANT), 7.0);
        let [left, _] = render(&mut slicer, frames + 4_000, &[on(0, 60)]);
        assert!(left.iter().all(|sample| sample.is_finite()));
        let body = &left[4_096..20_000];
        let peak = peak_frequency(body, 220.0, 100);
        assert!((peak / 220.0 - 1.0).abs() < 0.002, "chop {chop}: {peak}");
        // The upper harmonics gain against the fundamental.
        let tilt = |samples: &[f32]| tone_power(samples, 1_320.0) / tone_power(samples, 220.0);
        assert!(
            tilt(body) > 1.5 * tilt(&plain[0][4_096..20_000]),
            "chop {chop}"
        );
        // Pre-rolled: sound from the first frames, none after the slice.
        let onset = &left[200..1_200];
        let reference = &plain[0][200..1_200];
        assert!(rms(onset) > 0.5 * rms(reference), "chop {chop}: late onset");
        assert!(rms(&left[frames + 2_000..]) < 1e-3, "chop {chop}: tail");
    }
}

#[test]
fn chop_voices_stay_finite_and_ids_keep_their_names() {
    let mut slicer = slicer();
    set(&mut slicer, CUT, 0.0);
    set(&mut slicer, CHOP, 1.0);
    for slice in 0..4 {
        set(&mut slicer, BANK.id(slice, PITCH), -7.0);
        set(&mut slicer, chop_id(slice, FORMANT), -3.0);
    }
    let events: Vec<Event> = (0..16)
        .map(|index| on(index * 64, 60 + (index % 4) as u8))
        .collect();
    let [left, right] = render(&mut slicer, RATE as usize / 2, &events);
    assert!(left.iter().chain(&right).all(|sample| sample.is_finite()));
    assert!(left.iter().any(|sample| *sample != 0.0));

    let all = descriptors();
    let name = |id: usize| all[id].name.to_string();
    assert!(
        all.iter()
            .enumerate()
            .all(|(id, param)| param.id.0 as usize == id)
    );
    assert_eq!(name(BANK.id(MAX_SLICES - 1, REVERSE)), "Slice 64 Reverse");
    assert_eq!(name(CHOP), "Chop Mode");
    assert_eq!(name(chop_id(0, FINE)), "Slice 1 Fine");
    assert_eq!(name(chop_id(MAX_SLICES - 1, FORMANT)), "Slice 64 Formant");
}

#[test]
fn fine_pitch_plays_a_slice_half_a_semitone_up() {
    use crate::builtin::probe::{assert_half_semitone_up, detuned};
    let length = RATE as usize;
    let sample = || Sample {
        rate: f64::from(RATE),
        frames: (0..length)
            .map(|frame| {
                let value = (std::f64::consts::TAU * 440.0 * frame as f64 / f64::from(RATE)).sin();
                [value as f32 * 0.5; 2]
            })
            .collect(),
    };
    let layout = SlicerLoop::new(Path::new("/loops/sine.wav"), RATE, length as u64, &[0]);
    let play = |cents: f32| {
        let mut slicer = Slicer::new(Some(sample()), Some(&layout), descriptors());
        slicer.prepare(&SETUP);
        let event = Event {
            offset: 0,
            kind: EventKind::NoteOn(detuned(60, cents)),
        };
        let [left, _] = render(&mut slicer, length / 2, &[event]);
        left[length / 8..].to_vec()
    };
    assert_half_semitone_up(&play(0.0), &play(50.0), 440.0);
}

/// Largest step between neighbouring samples of `output`.
fn largest_step(output: &[f32]) -> f32 {
    output
        .windows(2)
        .map(|pair| (pair[1] - pair[0]).abs())
        .fold(0.0, f32::max)
}

#[test]
fn slices_start_on_the_notes_own_frame() {
    // A slowly rising source, so any shift of a frame shows.
    let frames = 4 * SLICE;
    let wave = |frame: usize| 0.1 + 0.4 * frame as f32 / frames as f32;
    for (slice, offset) in [(0_usize, 0_u32), (1, 1), (2, 255), (3, 1_777)] {
        for stretch in [1.0, 2.0] {
            let mut slicer = one_slice(frames, wave);
            slicer.regions = (0..4)
                .map(|index| (index * SLICE, (index + 1) * SLICE))
                .collect();
            slicer.keys = key_table(None, 4);
            set(&mut slicer, shape_id(slice, STRETCH), stretch);
            let [left, _] = render(&mut slicer, SLICE, &[on(offset, 60 + slice as u8)]);
            let offset = offset as usize;
            assert!(left[..offset].iter().all(|sample| *sample == 0.0));
            assert!(left[offset] > 0.0, "slice {slice} is late");
            // Past the attack the output is the source, frame for frame.
            for at in [100, 500, 900] {
                let expected = f64::from(wave(slice * SLICE + at)) * 0.85;
                let got = level(left[offset + at]);
                assert!(
                    (got - expected).abs() < 1e-6,
                    "slice {slice}, frame {at}: {got} vs {expected}"
                );
            }
        }
    }
}

#[test]
fn slice_ends_and_cuts_do_not_click() {
    // Constant levels: the slice edges are the only steps there are, and the
    // shortest fade, 1 ms, moves by at most 1/48 of the level a frame.
    let limit = 0.45 / 48.0;
    for (reverse, stretch, pitch) in [
        (0.0, 1.0, 0.0),
        (1.0, 1.0, 0.0),
        (0.0, 1.7, 0.0),
        (1.0, 0.6, 5.0),
        (0.0, 1.0, -7.0),
    ] {
        let mut slicer = slicer();
        for slice in 0..4 {
            set(&mut slicer, BANK.id(slice, REVERSE), reverse);
            set(&mut slicer, BANK.id(slice, PITCH), pitch);
            set(&mut slicer, shape_id(slice, STRETCH), stretch);
        }
        let whole = render(&mut slicer, 3 * SLICE, &[on(10, 63)]);
        let cut = render(&mut slicer, 3 * SLICE, &[on(10, 63), on(2_000, 62)]);
        for output in [&whole[0], &cut[0]] {
            let step = largest_step(output);
            assert!(
                step < limit,
                "reverse {reverse}, stretch {stretch}, pitch {pitch}: step {step}"
            );
            assert_eq!(output[3 * SLICE - 1], 0.0);
        }
    }
}

#[test]
fn a_slices_own_attack_and_release_replace_the_loops() {
    let mut slicer = slicer();
    set(&mut slicer, shape_id(0, SLICE_ATTACK), 50.0);
    let [left, _] = render(&mut slicer, SLICE, &[on(0, 60)]);
    // Halfway through a 50 ms attack.
    assert!((level(left[1_200]) - 0.05 * 0.85).abs() < 1e-3);
    let [left, _] = render(&mut slicer, SLICE, &[on(0, 61)]);
    assert!((level(left[1_200]) - 0.2 * 0.85).abs() < 1e-3);

    set(&mut slicer, shape_id(1, SLICE_RELEASE), 5.0);
    let off = Event {
        offset: 1_000,
        kind: EventKind::NoteOff(note(61)),
    };
    let [left, _] = render(&mut slicer, SLICE, &[on(0, 61), off]);
    assert!(left[1_100] > 0.0);
    assert!(left[1_250..].iter().all(|sample| *sample == 0.0));
}

#[test]
fn cut_groups_choke_their_own_slices_only() {
    let play = |groups: [f64; 2], cut_itself: f64| {
        let mut slicer = slicer();
        set(&mut slicer, CUT, cut_itself);
        set(&mut slicer, shape_id(3, CUT_GROUP), groups[0]);
        set(&mut slicer, shape_id(0, CUT_GROUP), groups[1]);
        let [left, _] = render(&mut slicer, SLICE, &[on(0, 63), on(1_000, 60)]);
        level(left[2_000]) / 0.85
    };
    // Slice 4 is at 0.4 and slice 1 at 0.1: 0.1 when choked, 0.5 when not.
    for (groups, cut_itself, expected) in [
        ([2.0, 2.0], 0.0, 0.1),
        ([2.0, 2.0], 1.0, 0.1),
        ([2.0, 3.0], 1.0, 0.5),
        ([2.0, 0.0], 1.0, 0.5),
        ([0.0, 2.0], 1.0, 0.5),
        ([0.0, 0.0], 0.0, 0.5),
        ([0.0, 0.0], 1.0, 0.1),
    ] {
        let got = play(groups, cut_itself);
        assert!(
            (got - expected).abs() < 1e-3,
            "groups {groups:?}, cut itself {cut_itself}: {got}"
        );
    }
}

#[test]
fn stretch_changes_the_length_and_keeps_the_pitch() {
    let frames = RATE as usize / 2;
    for (stretch, reverse) in [(0.5, 0.0), (1.5, 0.0), (2.0, 1.0)] {
        let mut slicer = one_slice(frames, tone(440.0, 0.3));
        set(&mut slicer, shape_id(0, STRETCH), stretch);
        set(&mut slicer, BANK.id(0, REVERSE), reverse);
        let length = (frames as f64 * stretch) as usize;
        let [left, _] = render(&mut slicer, length + 1_000, &[on(0, 60)]);
        assert!(rms(&left[length - 500..length - 100]) > 0.1);
        assert!(left[length + 1..].iter().all(|sample| *sample == 0.0));
        let body = &left[2_000..length - 2_000];
        let peak = peak_frequency(body, 440.0, 100);
        assert!((peak / 440.0 - 1.0).abs() < 0.005, "x{stretch}: {peak} Hz");
        // The grains join in phase: the level holds across every hop.
        let level = rms(body);
        for window in body.as_chunks::<480>().0 {
            let ratio = rms(window) / level;
            assert!((0.9..1.1).contains(&ratio), "x{stretch}: {ratio}");
        }
    }
}

#[test]
fn settings_stay_with_their_audio_when_markers_change() {
    // Moving one marker, splitting slice 2, removing slice 2, recutting.
    assert_eq!(slice_sources(&[0, 10, 20], &[0, 12, 20]), [0, 1, 2]);
    assert_eq!(slice_sources(&[0, 10, 20], &[0, 10, 15, 20]), [0, 1, 1, 2]);
    assert_eq!(slice_sources(&[0, 10, 20], &[0, 20]), [0, 2]);
    assert_eq!(slice_sources(&[5, 10], &[0, 7, 30]), [0, 0, 1]);

    let mut state = ProcessorState::default();
    let id = |id: usize| ParamId(id as u32);
    state.set_param(id(LEVEL), Some(0.5));
    state.set_param(id(BANK.id(1, PITCH)), Some(3.0));
    state.set_param(id(chop_id(2, FINE)), Some(20.0));
    state.set_param(id(shape_id(2, STRETCH)), Some(2.0));
    move_slice_params(&mut state, &[0, 2]);
    assert_eq!(state.param(id(LEVEL)), Some(0.5));
    assert_eq!(state.param(id(BANK.id(1, PITCH))), None);
    assert_eq!(state.param(id(chop_id(1, FINE))), Some(20.0));
    assert_eq!(state.param(id(shape_id(1, STRETCH))), Some(2.0));
    assert_eq!(state.param(id(shape_id(2, STRETCH))), None);
}

#[test]
fn newer_banks_come_after_every_older_id() {
    let all = descriptors();
    assert_eq!(all.len(), FADE_BASE + MAX_SLICES);
    assert_eq!(FADE_BASE, 646);
    assert_eq!(all[fade_id(0, FADE_OUT)].name, "Slice 1 Fade Out");
    assert_eq!(all[390].name, "Slice 1 Attack");
    assert_eq!(all[shape_id(63, STRETCH)].name, "Slice 64 Stretch");
}

#[test]
fn a_slice_can_end_early_and_fade_out() {
    let (sample, layout) = steps();
    let half = (SLICE / 2) as u64;
    let layout = layout.with_spans(&[(0, half), (SLICE as u64, 2 * SLICE as u64)]);
    let mut slicer = Slicer::new(Some(sample), Some(&layout), descriptors());
    slicer.prepare(&SETUP);
    let [left, _] = render(&mut slicer, SLICE, &[on(0, 60)]);
    assert!(left[SLICE / 2 - 200] > 0.0);
    assert!(left[SLICE / 2 + 10..].iter().all(|sample| *sample == 0.0));

    // 25 ms is a quarter of the second slice.
    set(&mut slicer, fade_id(1, FADE_OUT), 25.0);
    let [left, _] = render(&mut slicer, SLICE, &[on(0, 61)]);
    let full = level(left[SLICE / 2]);
    let faded = level(left[SLICE - SLICE / 8]);
    assert!((faded / full - 0.5).abs() < 0.01, "{faded} of {full}");
}

#[test]
fn a_key_map_repitches_and_moves_with_the_base_key() {
    let mut slicer = one_slice(RATE as usize, tone(440.0, 0.5));
    let mut layout = SlicerLoop::new(Path::new("/tone.wav"), RATE, u64::from(RATE), &[0]);
    let up = layout.map_key(60, 0, 700).unwrap();
    assert_eq!(up, 61);
    assert_eq!(layout.map_key(60, 0, 700), Some(up), "mapped once");
    slicer.keys = key_table(Some(&layout), 1);
    let [left, _] = render(&mut slicer, 24_000, &[on(0, up)]);
    let found = peak_frequency(&left[4_000..20_000], 659.3, 300);
    assert!((found - 659.3).abs() < 3.0, "{found}");
    set(&mut slicer, SLICER_BASE_KEY.0 as usize, 48.0);
    slicer.reset();
    let [left, _] = render(&mut slicer, 4_000, &[on(0, 49)]);
    assert!(rms(&left[1_000..]) > 0.01);
}

#[test]
fn ends_and_keys_survive_a_moved_marker() {
    let whole = SlicerLoop::new(Path::new("/voice.wav"), RATE, 1_000, &[0]);
    let mut cut = whole.with_spans(&[(100, 180), (200, 300), (400, 500)]);
    cut.map_key(60, 1, 100);
    let moved = cut.with_starts(&[100, 220, 400]);
    assert_eq!(moved.ends, [180, 300, 500]);
    assert_eq!(moved.keys, cut.keys);
    let split = cut.with_starts(&[100, 150, 200, 400]);
    assert_eq!(split.ends, [150, 200, 300, 500]);
    assert!(split.keys.is_empty());
    // Old blobs have neither field and read as before.
    let old = SlicerLoop::from_blob(&StateBlob(
        br#"{"path":"/a.wav","sample_rate":48000,"frames":10,"starts":[0,5]}"#.to_vec(),
    ))
    .unwrap();
    assert_eq!((old.slice_end(0), old.slice_end(1)), (5, 10));
    assert_eq!(old.key_of(60, 1, 0), Some(61));
    assert_eq!(old.key_of(60, 2, 0), None);
}
