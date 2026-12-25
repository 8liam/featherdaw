use std::io::{Cursor, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::time::Instant;

use assert_no_alloc::assert_no_alloc;

use super::config::*;
use super::patch::LoopMode;
use super::sfz::{parse, parse_key};
use super::{AtlasPatch, AtlasState, check_atlas_patch, load, sf2, sf2_presets};
use crate::builtin::sampler::decode_file;
use crate::{
    Event, EventKind, ExpressionKind, NoteEvent, NoteExpressionEvent, ParamId, ProcessBlock,
    ProcessSetup, Processor, ProcessorConfig, ProcessorId, ProcessorInstance, Registry,
};

const RATE: u32 = 48_000;
const BLOCK: usize = 256;
const SETUP: ProcessSetup = ProcessSetup {
    sample_rate: RATE,
    max_block_frames: BLOCK,
};

// ---------------------------------------------------------------- fixtures

/// A scratch folder unique to one test.
fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("atlas-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir");
    dir
}

/// Writes a 16-bit mono WAV of `frames` at `RATE`.
fn wav(path: &Path, frames: &[f32]) {
    let data_len = (frames.len() * 2) as u32;
    let mut bytes = Vec::new();
    bytes.extend_from_slice(b"RIFF");
    bytes.extend_from_slice(&(36 + data_len).to_le_bytes());
    bytes.extend_from_slice(b"WAVEfmt ");
    bytes.extend_from_slice(&16u32.to_le_bytes());
    bytes.extend_from_slice(&1u16.to_le_bytes());
    bytes.extend_from_slice(&1u16.to_le_bytes());
    bytes.extend_from_slice(&RATE.to_le_bytes());
    bytes.extend_from_slice(&(RATE * 2).to_le_bytes());
    bytes.extend_from_slice(&2u16.to_le_bytes());
    bytes.extend_from_slice(&16u16.to_le_bytes());
    bytes.extend_from_slice(b"data");
    bytes.extend_from_slice(&data_len.to_le_bytes());
    for sample in frames {
        bytes.extend_from_slice(&((sample * 32_000.0) as i16).to_le_bytes());
    }
    std::fs::write(path, bytes).expect("write wav");
}

/// One second of a constant level, so the output sign shows which sample plays.
fn dc(path: &Path, level: f32) {
    wav(path, &vec![level; RATE as usize]);
}

fn atlas(patch: AtlasPatch) -> ProcessorInstance {
    let mut state = AtlasState::default();
    state.layers[0] = Some(patch);
    let mut config = ProcessorConfig::new(ProcessorId::new(ATLAS_ID));
    config.state.blob = state.to_blob();
    let mut instance = Registry::with_builtins()
        .instantiate(&config, &SETUP)
        .expect("atlas creates");
    // Dry output, so a sample's level and sign come straight through.
    set(&mut instance, REVERB_MIX, 0.0);
    instance
}

fn file(path: &Path) -> AtlasPatch {
    AtlasPatch::File {
        path: path.to_path_buf(),
        preset: 0,
    }
}

fn set(instance: &mut ProcessorInstance, id: usize, value: f64) {
    let processor = &mut instance.processor;
    assert_no_alloc(|| processor.set_param(ParamId(id as u32), value));
}

fn layer_param(layer: usize, offset: usize) -> usize {
    LAYER_BASE + layer * LAYER_STRIDE + offset
}

fn note(key: u8, velocity: f32) -> NoteEvent {
    NoteEvent {
        key,
        velocity,
        channel: 0,
        note_id: None,
        glide: Default::default(),
        fine_pitch: 0.0,
    }
}

fn on(offset: usize, key: u8, velocity: f32) -> Event {
    Event {
        offset: offset as u32,
        kind: EventKind::NoteOn(note(key, velocity)),
    }
}

fn off(offset: usize, key: u8) -> Event {
    Event {
        offset: offset as u32,
        kind: EventKind::NoteOff(note(key, 1.0)),
    }
}

/// Renders `frames` in blocks without allocating; returns the left channel.
fn render(instance: &mut ProcessorInstance, frames: usize, events: &[Event]) -> Vec<f32> {
    let mut left = vec![f32::NAN; frames];
    let mut right = vec![f32::NAN; frames];
    let silence = [0.0; BLOCK];
    let mut local = Vec::with_capacity(events.len());
    for start in (0..frames).step_by(BLOCK) {
        let end = (start + BLOCK).min(frames);
        local.clear();
        local.extend(events.iter().filter_map(|event| {
            let at = event.offset as usize;
            (start..end).contains(&at).then(|| Event {
                offset: (at - start) as u32,
                kind: event.kind,
            })
        }));
        let processor = &mut instance.processor;
        let mut block = ProcessBlock {
            frames: end - start,
            inputs: [&silence[..end - start]; 2],
            outputs: [&mut left[start..end], &mut right[start..end]],
            events: &local,
            transport: Default::default(),
            sidechain: None,
        };
        assert_no_alloc(|| processor.process(&mut block));
    }
    assert!(
        left.iter().chain(&right).all(|s| s.is_finite()),
        "NaN or inf"
    );
    left
}

fn mean(samples: &[f32]) -> f32 {
    samples.iter().sum::<f32>() / samples.len().max(1) as f32
}

fn peak(samples: &[f32]) -> f32 {
    samples.iter().fold(0.0, |peak, s| peak.max(s.abs()))
}

/// Plays `key` at `velocity` and returns the mean level once the attack is over.
fn level_of(instance: &mut ProcessorInstance, key: u8, velocity: f32) -> f32 {
    instance.processor.reset();
    let out = render(instance, 4_096, &[on(0, key, velocity)]);
    mean(&out[2_048..])
}

// ---------------------------------------------------------------- SFZ parser

#[test]
fn note_names_map_to_midi_keys() {
    assert_eq!(parse_key("c4"), Some(60));
    assert_eq!(parse_key("C#4"), Some(61));
    assert_eq!(parse_key("db4"), Some(61));
    assert_eq!(parse_key("a4"), Some(69));
    assert_eq!(parse_key("c-1"), Some(0));
    assert_eq!(parse_key("b"), None);
    assert_eq!(parse_key("72"), Some(72));
    assert_eq!(parse_key("200"), Some(127));
}

#[test]
fn sfz_regions_read_key_and_velocity_ranges() {
    let text = "
        // two zones
        <region> sample=low.wav lokey=c2 hikey=b3 pitch_keycenter=48 hivel=63
        <region> sample=high.wav key=72 lovel=64 tune=-12 transpose=1 volume=-6 pan=50
    ";
    let regions = parse(text, Path::new("/lib")).expect("parses");
    assert_eq!(regions.len(), 2);
    let low = &regions[0];
    assert_eq!(low.path, Path::new("/lib/low.wav"));
    assert_eq!((low.region.lokey, low.region.hikey), (36, 59));
    assert_eq!(low.region.keycenter, 48);
    assert_eq!((low.region.lovel, low.region.hivel), (1, 63));
    let high = &regions[1].region;
    assert_eq!((high.lokey, high.hikey, high.keycenter), (72, 72, 72));
    assert_eq!((high.lovel, high.hivel), (64, 127));
    assert!((high.tune - 88.0).abs() < 1e-9);
    assert!((high.gain - 10f64.powf(-6.0 / 20.0)).abs() < 1e-9);
    assert!((high.pan - 0.5).abs() < 1e-9);
}

#[test]
fn sfz_loops_are_inclusive_and_imply_continuous() {
    let text = "
        <region> sample=a.wav loop_start=100 loop_end=199
        <region> sample=b.wav loop_mode=loop_sustain
        <region> sample=c.wav loop_mode=one_shot ampeg_attack=0.5 ampeg_sustain=50 ampeg_release=2
        <region> sample=d.wav
    ";
    let regions = parse(text, Path::new("/")).expect("parses");
    let a = &regions[0].region;
    assert_eq!(a.loop_mode, LoopMode::Continuous);
    assert_eq!((a.loop_start, a.loop_end), (100, 200));
    let b = &regions[1].region;
    assert_eq!(b.loop_mode, LoopMode::Sustain);
    assert_eq!(b.loop_end, usize::MAX, "loops the whole sample once fitted");
    let c = &regions[2].region;
    assert_eq!(c.loop_mode, LoopMode::OneShot);
    assert!((c.env.attack - 0.5).abs() < 1e-9);
    assert!((c.env.sustain - 0.5).abs() < 1e-9);
    assert!((c.env.release - 2.0).abs() < 1e-9);
    assert_eq!(regions[3].region.loop_mode, LoopMode::NoLoop);
}

#[test]
fn sfz_regions_inherit_global_master_and_group() {
    let text = "
        <control> default_path=samples\\piano\\
        <global> volume=-3 ampeg_release=1
        <master> pan=-100
        <group> lovel=1 hivel=80 seq_length=2
        <region> sample=one shot.wav seq_position=1 key=60
        <region> sample=two.wav seq_position=2 key=60 pan=0
        <group> lovel=81
        <region> sample=sub\\three.wav key=61
        <master>
        <region> sample=four.wav
    ";
    let regions = parse(text, Path::new("/kit")).expect("parses");
    assert_eq!(regions.len(), 4);
    let first = &regions[0];
    assert_eq!(first.path, Path::new("/kit/samples/piano/one shot.wav"));
    assert_eq!(first.region.hivel, 80);
    assert_eq!((first.region.seq_length, first.region.seq_position), (2, 1));
    assert!((first.region.pan + 1.0).abs() < 1e-9, "from <master>");
    assert!(
        (first.region.env.release - 1.0).abs() < 1e-9,
        "from <global>"
    );
    assert!(
        (regions[1].region.pan).abs() < 1e-9,
        "region overrides master"
    );
    let third = &regions[2];
    assert_eq!(third.path, Path::new("/kit/samples/piano/sub/three.wav"));
    assert_eq!(
        (third.region.lovel, third.region.hivel),
        (81, 127),
        "new group resets"
    );
    assert_eq!(third.region.seq_length, 1);
    let fourth = &regions[3].region;
    assert!(fourth.pan.abs() < 1e-9, "a new <master> clears the old one");
    assert!(
        (fourth.gain - 10f64.powf(-3.0 / 20.0)).abs() < 1e-9,
        "global stays"
    );
}

#[test]
fn sfz_defines_comments_and_release_triggers() {
    let text = "
        #define $ROOT 64
        /* block
           comment */
        <region> sample=a.wav pitch_keycenter=$ROOT // trailing
        <region> sample=b.wav trigger=release
        <region> lokey=1
    ";
    let regions = parse(text, Path::new("/")).expect("parses");
    assert_eq!(
        regions.len(),
        1,
        "release triggers and sampleless regions skip"
    );
    assert_eq!(regions[0].region.keycenter, 64);
    assert!(parse("<region> lokey=1", Path::new("/")).is_err());
}

/// An SFZ file with a sample per key from 0 to 119, `frames` and the key long.
/// Every second key also plays its neighbour's sample.
fn sampled_piano(name: &str, frames: usize) -> PathBuf {
    let dir = folder(name);
    let mut text = String::new();
    for key in 0..120usize {
        let tone: Vec<f32> = (0..frames + key)
            .map(|frame| (frame as f32 * (key + 1) as f32 * 1e-3).sin() * 0.5)
            .collect();
        wav(&dir.join(format!("{key}.wav")), &tone);
        text += &format!("<region> sample={key}.wav key={key}\n");
        if key % 2 == 1 {
            text += &format!("<region> sample={}.wav key={key}\n", key - 1);
        }
    }
    let sfz = dir.join("piano.sfz");
    std::fs::write(&sfz, text).expect("write sfz");
    sfz
}

#[test]
fn sfz_regions_keep_their_own_samples_in_a_large_patch() {
    let sfz = sampled_piano("piano", 50);
    let patch = load::load(&file(&sfz)).expect("loads");
    assert_eq!(patch.samples.len(), 120);
    assert_eq!(patch.regions.len(), 180);
    for region in &patch.regions {
        let first = usize::from(region.lokey) == region.sample;
        assert!(first || usize::from(region.lokey) == region.sample + 1);
        let (_, frames) =
            decode_file(&sfz.with_file_name(format!("{}.wav", region.sample))).expect("decodes");
        let sample = &patch.samples[region.sample];
        assert_eq!(sample.len(), 50 + region.sample);
        assert_eq!(region.end, sample.len());
        assert!((0..sample.len()).all(|frame| sample.frame(frame) == frames[frame].map(f64::from)));
    }
}

/// Prints how long a sampled piano takes to load, against one file after
/// another.
#[test]
#[ignore = "prints timings"]
fn sfz_timing() {
    let sfz = sampled_piano("sfz-timing", RATE as usize * 6);
    for _ in 0..4 {
        let started = Instant::now();
        for key in 0..120 {
            decode_file(&sfz.with_file_name(format!("{key}.wav"))).expect("decodes");
        }
        let alone = started.elapsed().as_secs_f64() * 1e3;
        let started = Instant::now();
        load::load(&file(&sfz)).expect("loads");
        let together = started.elapsed().as_secs_f64() * 1e3;
        println!("120 samples: one by one {alone:.1} ms, loaded {together:.1} ms");
    }
    std::fs::remove_dir_all(sfz.parent().expect("a folder")).expect("removes");
}

// ---------------------------------------------------------------- SF2

/// A minimal SoundFont: one preset, one instrument, two zones on two samples.
fn tiny_sf2() -> Vec<u8> {
    sf2_with(1_000, 0)
}

/// `tiny_sf2` with samples of `frames`, and `unused` bytes of audio that no
/// preset plays.
fn sf2_with(frames: u32, unused: usize) -> Vec<u8> {
    fn chunk(id: &[u8], body: &[u8]) -> Vec<u8> {
        let mut out = id.to_vec();
        out.extend_from_slice(&(body.len() as u32).to_le_bytes());
        out.extend_from_slice(body);
        if body.len() % 2 == 1 {
            out.push(0);
        }
        out
    }
    fn list(kind: &[u8], parts: &[Vec<u8>]) -> Vec<u8> {
        let mut body = kind.to_vec();
        for part in parts {
            body.extend_from_slice(part);
        }
        chunk(b"LIST", &body)
    }
    fn name(text: &str) -> [u8; 20] {
        let mut out = [0; 20];
        out[..text.len()].copy_from_slice(text.as_bytes());
        out
    }
    fn generator(id: u16, value: [u8; 2]) -> Vec<u8> {
        let mut out = id.to_le_bytes().to_vec();
        out.extend_from_slice(&value);
        out
    }
    // Sample A: 1000 frames at +0.5, sample B: 1000 frames at -0.5, each
    // followed by 46 zero frames as the format asks.
    let mut smpl = Vec::new();
    for level in [16_384i16, -16_384] {
        for _ in 0..frames {
            smpl.extend_from_slice(&level.to_le_bytes());
        }
        smpl.extend_from_slice(&[0; 92]);
    }
    smpl.resize(smpl.len() + unused, 1);
    let mut phdr = Vec::new();
    for (preset_name, bag) in [("Test Keys", 0u16), ("EOP", 1)] {
        phdr.extend_from_slice(&name(preset_name));
        phdr.extend_from_slice(&[0; 4]); // preset, bank
        phdr.extend_from_slice(&bag.to_le_bytes());
        phdr.extend_from_slice(&[0; 12]);
    }
    let pbag = [0u16, 0, 1, 0]
        .iter()
        .flat_map(|v| v.to_le_bytes())
        .collect::<Vec<_>>();
    let mut pgen = generator(41, 0u16.to_le_bytes());
    pgen.extend(generator(0, [0, 0]));
    let mut inst = Vec::new();
    for (inst_name, bag) in [("Keys", 0u16), ("EOI", 2)] {
        inst.extend_from_slice(&name(inst_name));
        inst.extend_from_slice(&bag.to_le_bytes());
    }
    let ibag = [0u16, 0, 3, 0, 7, 0]
        .iter()
        .flat_map(|v| v.to_le_bytes())
        .collect::<Vec<_>>();
    let mut igen = Vec::new();
    igen.extend(generator(43, [0, 59]));
    igen.extend(generator(58, 48u16.to_le_bytes()));
    igen.extend(generator(53, 0u16.to_le_bytes()));
    igen.extend(generator(43, [60, 127]));
    igen.extend(generator(54, 1u16.to_le_bytes()));
    igen.extend(generator(51, 2i16.to_le_bytes()));
    igen.extend(generator(53, 1u16.to_le_bytes()));
    igen.extend(generator(0, [0, 0]));
    let mut shdr = Vec::new();
    for (sample_name, start, rate, pitch) in [
        ("A", 0u32, RATE, 60u8),
        ("B", frames + 46, RATE, 72),
        ("EOS", 0, 0, 0),
    ] {
        shdr.extend_from_slice(&name(sample_name));
        let end = if rate == 0 { 0 } else { start + frames };
        for value in [start, end, start + 100, start + 900, rate] {
            shdr.extend_from_slice(&value.to_le_bytes());
        }
        shdr.extend_from_slice(&[pitch, 0, 0, 0, 1, 0]);
    }
    let body = [
        b"sfbk".to_vec(),
        list(b"INFO", &[chunk(b"ifil", &[2, 0, 1, 0])]),
        list(b"sdta", &[chunk(b"smpl", &smpl)]),
        list(
            b"pdta",
            &[
                chunk(b"phdr", &phdr),
                chunk(b"pbag", &pbag),
                chunk(b"pmod", &[0; 10]),
                chunk(b"pgen", &pgen),
                chunk(b"inst", &inst),
                chunk(b"ibag", &ibag),
                chunk(b"imod", &[0; 10]),
                chunk(b"igen", &igen),
                chunk(b"shdr", &shdr),
            ],
        ),
    ]
    .concat();
    chunk(b"RIFF", &body)
}

#[test]
fn sf2_preset_becomes_regions() {
    let mut font = Cursor::new(tiny_sf2());
    assert_eq!(sf2::preset_names(&mut font).expect("names"), ["Test Keys"]);
    let patch = sf2::load(&mut font, 0).expect("loads");
    assert_eq!(patch.samples.len(), 2);
    assert_eq!(patch.regions.len(), 2);
    let low = &patch.regions[0];
    assert_eq!((low.lokey, low.hikey, low.keycenter), (0, 59, 48));
    assert_eq!(low.loop_mode, LoopMode::NoLoop);
    let high = &patch.regions[1];
    assert_eq!((high.lokey, high.hikey, high.keycenter), (60, 127, 72));
    assert_eq!(high.loop_mode, LoopMode::Continuous);
    assert_eq!((high.loop_start, high.loop_end), (100, 900));
    assert!((high.tune - 200.0).abs() < 1e-9);
    assert_eq!(patch.samples[1].len(), 1_000);
    assert!(sf2::load(&mut font, 1).is_err());
    for broken in [&b""[..], b"RIFF", b"RIFF\0\0\0\0WAVE", b"RIFF\0\0\0\0sfbk"] {
        assert!(sf2::load(&mut Cursor::new(broken), 0).is_err());
    }
}

/// Counts the bytes read from a file in memory.
struct Counted {
    file: Cursor<Vec<u8>>,
    read: usize,
}

impl Read for Counted {
    fn read(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
        let count = self.file.read(buffer)?;
        self.read += count;
        Ok(count)
    }
}

impl Seek for Counted {
    fn seek(&mut self, to: SeekFrom) -> std::io::Result<u64> {
        self.file.seek(to)
    }
}

#[test]
fn sf2_audio_the_preset_does_not_play_is_not_read() {
    let small = sf2::load(&mut Cursor::new(tiny_sf2()), 0).expect("loads");
    let mut font = Counted {
        file: Cursor::new(sf2_with(1_000, 4 << 20)),
        read: 0,
    };
    assert_eq!(sf2::preset_names(&mut font).expect("names"), ["Test Keys"]);
    let large = sf2::load(&mut font, 0).expect("loads");
    assert!(font.read < 8_192, "read {} bytes", font.read);
    assert_eq!(large.regions.len(), small.regions.len());
    assert_eq!(large.samples.len(), small.samples.len());
    for (large, small) in large.samples.iter().zip(&small.samples) {
        assert_eq!(large.len(), small.len());
        assert!((0..small.len()).all(|frame| large.frame(frame) == small.frame(frame)));
    }
}

/// Prints how long picking a preset of a 140 MB SoundFont takes: the check,
/// then the load. The preset holds 1.6 MB, about twice the average of a
/// General MIDI bank of that size.
#[test]
#[ignore = "prints timings"]
fn sf2_timing() {
    let path = folder("sf2-timing").join("large.sf2");
    std::fs::write(&path, sf2_with(400_000, 140 << 20)).expect("write sf2");
    let ms = |started: Instant| started.elapsed().as_secs_f64() * 1e3;
    for _ in 0..5 {
        let started = Instant::now();
        // What it was: the whole file in memory, twice.
        let mut whole = Cursor::new(std::fs::read(&path).expect("reads"));
        sf2::preset_names(&mut whole).expect("names");
        let mut whole = Cursor::new(std::fs::read(&path).expect("reads"));
        sf2::load(&mut whole, 0).expect("loads");
        let before = ms(started);
        drop(whole);
        let started = Instant::now();
        check_atlas_patch(&file(&path)).expect("a preset");
        load::load(&file(&path)).expect("loads");
        println!(
            "whole file {before:.2} ms, headers and samples {:.3} ms",
            ms(started)
        );
    }
    std::fs::remove_file(&path).expect("removes");
}

#[test]
fn sf2_file_plays_the_right_sample_per_key() {
    let dir = folder("sf2");
    let path = dir.join("tiny.sf2");
    std::fs::write(&path, tiny_sf2()).expect("write sf2");
    assert_eq!(sf2_presets(&path).expect("presets"), ["Test Keys"]);
    let mut instance = atlas(file(&path));
    let low = {
        instance.processor.reset();
        let out = render(&mut instance, 512, &[on(0, 48, 1.0)]);
        mean(&out[256..512])
    };
    assert!(low > 0.1, "low key plays sample A: {low}");
    let high = level_of(&mut instance, 72, 1.0);
    assert!(high < -0.1, "high key plays looped sample B: {high}");
}

// ---------------------------------------------------------------- playback

fn split_kit(name: &str) -> PathBuf {
    let dir = folder(name);
    dc(&dir.join("up.wav"), 0.5);
    dc(&dir.join("down.wav"), -0.5);
    let sfz = dir.join("kit.sfz");
    std::fs::write(
        &sfz,
        "<group> loop_mode=loop_continuous
         <region> sample=up.wav lokey=0 hikey=59 pitch_keycenter=48
         <region> sample=down.wav lokey=60 hikey=127 hivel=63 pitch_keycenter=72
         <region> sample=up.wav lokey=60 hikey=127 lovel=64 pitch_keycenter=72",
    )
    .expect("write sfz");
    sfz
}

#[test]
fn plays_the_region_for_each_key_and_velocity() {
    let mut instance = atlas(file(&split_kit("split")));
    assert!(level_of(&mut instance, 48, 1.0) > 0.1);
    assert!(level_of(&mut instance, 72, 0.3) < -0.1, "soft high note");
    assert!(level_of(&mut instance, 72, 0.9) > 0.1, "loud high note");
}

#[test]
fn round_robin_alternates_regions() {
    let dir = folder("rr");
    dc(&dir.join("up.wav"), 0.5);
    dc(&dir.join("down.wav"), -0.5);
    let sfz = dir.join("rr.sfz");
    std::fs::write(
        &sfz,
        "<group> seq_length=2 loop_mode=loop_continuous
         <region> sample=up.wav seq_position=1
         <region> sample=down.wav seq_position=2",
    )
    .expect("write sfz");
    let mut instance = atlas(file(&sfz));
    let events = [on(0, 60, 1.0), off(2_000, 60), on(24_000, 60, 1.0)];
    set(
        &mut instance,
        layer_param(0, L_ENVELOPE),
        ENVELOPE_LAYER as f64,
    );
    set(&mut instance, layer_param(0, L_RELEASE), 5.0);
    let out = render(&mut instance, 26_000, &events);
    assert!(mean(&out[1_000..2_000]) > 0.1, "first note: position 1");
    assert!(mean(&out[25_000..26_000]) < -0.1, "second note: position 2");
}

#[test]
fn layer_key_range_volume_and_transpose_apply() {
    let sfz = split_kit("layers");
    let mut instance = atlas(file(&sfz));
    set(&mut instance, layer_param(0, L_KEY_HIGH), 59.0);
    assert!(
        peak(&render(&mut instance, 2_048, &[on(0, 72, 1.0)])) < 1e-6,
        "above range"
    );
    set(&mut instance, layer_param(0, L_KEY_HIGH), 127.0);
    set(&mut instance, layer_param(0, L_TRANSPOSE), 24.0);
    assert!(
        level_of(&mut instance, 48, 0.3) < -0.1,
        "48 + 24 maps onto the high zone"
    );
    set(&mut instance, layer_param(0, L_VOLUME), 0.0);
    assert!(
        peak(&render(&mut instance, 2_048, &[on(0, 48, 1.0)])) < 1e-6,
        "muted layer"
    );
}

#[test]
fn four_layers_stack_and_layer_filter_runs() {
    let sfz = split_kit("stack");
    let mut state = AtlasState::default();
    for (index, slot) in state.layers.iter_mut().enumerate() {
        *slot = Some(if index == 0 {
            file(&sfz)
        } else {
            AtlasPatch::Builtin {
                name: ATLAS_BUILTIN_PATCHES[index].to_owned(),
            }
        });
    }
    let mut config = ProcessorConfig::new(ProcessorId::new(ATLAS_ID));
    config.state.blob = state.to_blob();
    let mut instance = Registry::with_builtins()
        .instantiate(&config, &SETUP)
        .expect("creates");
    for layer in 0..ATLAS_LAYERS {
        set(&mut instance, layer_param(layer, L_FILTER), 1.0);
        set(&mut instance, layer_param(layer, L_CUTOFF), 400.0);
    }
    set(&mut instance, CHORUS_MIX, 0.5);
    set(&mut instance, DELAY_MIX, 0.3);
    let out = render(&mut instance, 9_600, &[on(0, 60, 0.8), on(0, 64, 0.8)]);
    assert!(peak(&out) > 0.05);
}

#[test]
fn every_builtin_patch_sounds_without_a_library() {
    for name in ATLAS_BUILTIN_PATCHES {
        let mut instance = atlas(AtlasPatch::Builtin {
            name: name.to_owned(),
        });
        for key in [24, 60, 100] {
            instance.processor.reset();
            let out = render(&mut instance, 4_800, &[on(0, key, 0.9)]);
            assert!(peak(&out) > 0.05, "{name} key {key} is silent");
        }
    }
    let default = Registry::with_builtins()
        .instantiate(&ProcessorConfig::new(ProcessorId::new(ATLAS_ID)), &SETUP)
        .expect("empty blob creates");
    let mut default = default;
    assert!(peak(&render(&mut default, 4_800, &[on(0, 60, 0.9)])) > 0.05);
}

#[test]
fn builtin_pitch_follows_the_key() {
    // A4 on the looped organ: count zero crossings over one second.
    let mut instance = atlas(AtlasPatch::Builtin {
        name: "Round Bass".to_owned(),
    });
    let out = render(&mut instance, RATE as usize, &[on(0, 57, 1.0)]);
    let rising = out
        .windows(2)
        .skip(RATE as usize / 4)
        .filter(|pair| pair[0] <= 0.0 && pair[1] > 0.0)
        .count();
    let expected = 220.0 * 0.75;
    assert!(
        (rising as f64 - expected).abs() < expected * 0.03,
        "{rising} rising crossings, expected about {expected}"
    );
}

#[test]
fn a_note_bend_moves_the_pitch() {
    let mut instance = atlas(AtlasPatch::Builtin {
        name: "Round Bass".to_owned(),
    });
    let bend = Event {
        offset: 1,
        kind: EventKind::NoteExpression(NoteExpressionEvent {
            key: 57,
            channel: 0,
            note_id: None,
            kind: ExpressionKind::Bend,
            value: 12.0,
        }),
    };
    let mut rising = |events: &[Event]| {
        instance.processor.reset();
        render(&mut instance, RATE as usize, events)
            .windows(2)
            .skip(RATE as usize / 4)
            .filter(|pair| pair[0] <= 0.0 && pair[1] > 0.0)
            .count() as f64
    };
    let plain = rising(&[on(0, 57, 1.0)]);
    let bent = rising(&[on(0, 57, 1.0), bend]);
    assert!((bent / plain - 2.0).abs() < 0.06, "{plain} {bent}");
}

#[test]
fn legato_glides_without_retriggering() {
    let patch = super::builtin_patches::builtin("Drawbar Organ").expect("built-in");
    let mut patches: [Option<std::sync::Arc<super::patch::Patch>>; ATLAS_LAYERS] =
        Default::default();
    patches[0] = Some(patch);
    let mut synth = super::atlas::Atlas::new(patches, super::fx::Fx::new().expect("fx"));
    synth.prepare(&SETUP);
    synth.set_param(ParamId(VOICE_MODE as u32), MODE_LEGATO as f64);
    synth.set_param(ParamId(GLIDE as u32), 100.0);
    let run = |synth: &mut super::atlas::Atlas, events: &[Event]| {
        let mut left = [0.0; BLOCK];
        let mut right = [0.0; BLOCK];
        let silence = [0.0; BLOCK];
        let mut block = ProcessBlock {
            frames: BLOCK,
            inputs: [&silence; 2],
            outputs: [&mut left, &mut right],
            events,
            transport: Default::default(),
            sidechain: None,
        };
        assert_no_alloc(|| synth.process(&mut block));
    };
    run(&mut synth, &[on(0, 48, 1.0)]);
    for _ in 0..8 {
        run(&mut synth, &[]);
    }
    run(&mut synth, &[on(0, 60, 1.0)]);
    let pitches = synth.voice_pitches();
    assert_eq!(pitches.len(), 1, "legato keeps one voice");
    assert!(
        pitches[0] > 48.0 && pitches[0] < 60.0,
        "gliding: {}",
        pitches[0]
    );
    for _ in 0..100 {
        run(&mut synth, &[]);
    }
    assert!(
        (synth.voice_pitches()[0] - 60.0).abs() < 0.01,
        "glide arrives"
    );
    // Mono: a second key replaces the first; releasing it returns to the first.
    let mut mono = atlas_mono();
    let out = render(
        &mut mono,
        19_200,
        &[on(0, 48, 1.0), on(4_800, 60, 1.0), off(9_600, 60)],
    );
    assert!(peak(&out[14_400..]) > 0.05, "falls back to the held key");
}

fn atlas_mono() -> ProcessorInstance {
    let mut instance = atlas(AtlasPatch::Builtin {
        name: "Drawbar Organ".to_owned(),
    });
    set(&mut instance, VOICE_MODE, MODE_MONO as f64);
    instance
}

#[test]
fn one_shot_ignores_note_off() {
    let dir = folder("oneshot");
    dc(&dir.join("hit.wav"), 0.5);
    let sfz = dir.join("hit.sfz");
    std::fs::write(&sfz, "<region> sample=hit.wav loop_mode=one_shot").expect("write");
    let mut instance = atlas(file(&sfz));
    let out = render(&mut instance, 9_600, &[on(0, 60, 1.0), off(100, 60)]);
    assert!(
        mean(&out[4_800..9_600]) > 0.1,
        "still playing after note-off"
    );
}

#[test]
#[ignore = "wall-clock CPU budget, unreliable on a loaded machine: run with `cargo test -p studio-plugin --release -- --ignored`"]
fn stays_within_cpu_budget() {
    let mut state = AtlasState::default();
    for (slot, name) in state.layers.iter_mut().zip(ATLAS_BUILTIN_PATCHES) {
        *slot = Some(AtlasPatch::Builtin {
            name: name.to_owned(),
        });
    }
    let mut config = ProcessorConfig::new(ProcessorId::new(ATLAS_ID));
    config.state.blob = state.to_blob();
    let mut instance = Registry::with_builtins()
        .instantiate(&config, &SETUP)
        .expect("creates");
    set(&mut instance, CHORUS_MIX, 0.4);
    set(&mut instance, DELAY_MIX, 0.3);
    set(&mut instance, REVERB_MIX, 0.3);
    for layer in 0..ATLAS_LAYERS {
        set(&mut instance, layer_param(layer, L_FILTER), 1.0);
    }
    // Eight keys on four layers: 32 voices, all effects on, one second.
    let events: Vec<Event> = (0..8).map(|i| on(0, 48 + i * 3, 0.8)).collect();
    let started = Instant::now();
    render(&mut instance, RATE as usize, &events);
    let elapsed = started.elapsed().as_secs_f64();
    // Unoptimized test builds run several times slower than release; one
    // second of audio must still render faster than real time.
    assert!(elapsed < 1.0, "one second of audio took {elapsed:.3} s");
}

#[test]
fn state_round_trips_and_bad_patches_fail_with_a_reason() {
    let mut state = AtlasState::default();
    state.layers[2] = Some(AtlasPatch::File {
        path: PathBuf::from("/lib/strings.sf2"),
        preset: 3,
    });
    let back = AtlasState::from_blob(&state.to_blob()).expect("reads");
    assert_eq!(back, state);
    assert_eq!(
        back.layers[2].as_ref().map(AtlasPatch::label).as_deref(),
        Some("strings.sf2 #3")
    );
    assert!(AtlasState::from_blob(&crate::StateBlob(b"{".to_vec())).is_err());
    let missing = check_atlas_patch(&AtlasPatch::Builtin {
        name: "Nope".to_owned(),
    });
    assert!(
        missing
            .expect_err("unknown")
            .to_string()
            .contains("Glass Keys")
    );
    let dir = folder("bad");
    let sfz = dir.join("broken.sfz");
    std::fs::write(&sfz, "<region> sample=gone.wav").expect("write");
    let error = check_atlas_patch(&file(&sfz)).expect_err("missing sample");
    assert!(error.to_string().contains("gone.wav"), "{error}");
}

#[test]
fn fine_pitch_plays_a_builtin_patch_half_a_semitone_up() {
    use crate::builtin::probe::{assert_half_semitone_up, detuned};
    let play = |cents: f32| {
        let mut instance = atlas(AtlasPatch::Builtin {
            name: "Round Bass".to_owned(),
        });
        let event = Event {
            offset: 0,
            kind: EventKind::NoteOn(detuned(57, cents)),
        };
        let out = render(&mut instance, RATE as usize / 2, &[event]);
        out[RATE as usize / 8..].to_vec()
    };
    assert_half_semitone_up(&play(0.0), &play(50.0), 165.0);
}
