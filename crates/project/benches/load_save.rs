//! Load and save benchmark on a large synthetic project.
//!
//! Run with `cargo bench -p studio-project --bench load_save`. Builds a
//! project with 64 sampler channels, 200 patterns, 2,000 playlist clips,
//! 40 mixer effects and about 100 MB of WAV samples, plus an FL Studio file
//! of the same shape, in a temporary folder. Prints, for each step, the
//! median wall time of several runs and the heap allocations of one run.
//! Checks that a saved project loads back equal and saves to the same bytes,
//! so a speed-up that changes the file shows up.

#![allow(clippy::expect_used, clippy::panic, reason = "bench")]
#![allow(unsafe_code, reason = "a counting global allocator needs it")]

use std::alloc::{GlobalAlloc, Layout, System};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use studio_core::{
    Channel, ChannelKind, Clip, ClipSource, EffectSlot, MixerTrackIndex, Note, Pattern,
    PatternLane, PlaylistTrack, Project, SamplePool, SampleRef, Tick,
};
use studio_media::{compute_peaks, decode_file, decode_files};
use studio_plugin::{ProcessSetup, ProcessorConfig, ProcessorId, Registry, builtin};
use studio_project::{compile_offline, import_flp, load_project, save_project};

/// Counts every allocation, so a step's allocation count can be read.
struct Counting;

static ALLOCATIONS: AtomicU64 = AtomicU64::new(0);
static ALLOCATED_BYTES: AtomicU64 = AtomicU64::new(0);

// SAFETY: forwards to the system allocator unchanged; only counts.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCATIONS.fetch_add(1, Ordering::Relaxed);
        ALLOCATED_BYTES.fetch_add(layout.size() as u64, Ordering::Relaxed);
        // SAFETY: same contract as the caller's.
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        // SAFETY: same contract as the caller's.
        unsafe { System.dealloc(ptr, layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        ALLOCATIONS.fetch_add(1, Ordering::Relaxed);
        ALLOCATED_BYTES.fetch_add(new_size as u64, Ordering::Relaxed);
        // SAFETY: same contract as the caller's.
        unsafe { System.realloc(ptr, layout, new_size) }
    }
}

#[global_allocator]
static GLOBAL: Counting = Counting;

const CHANNELS: usize = 64;
const PATTERNS: usize = 200;
const CLIPS: usize = 2_000;
const TRACKS: usize = 50;
const EFFECTS: usize = 40;
const EFFECTS_PER_INSERT: usize = 2;
const NOTES_PER_LANE: usize = 16;
const LANES_PER_PATTERN: usize = 8;
const STEP_TICKS: u64 = 24;
const CLIP_TICKS: u64 = 384;
/// About 100 MB in all: 64 stereo 16-bit files of 8.5 s at 48 kHz.
const SAMPLE_SECONDS: f64 = 8.5;
const RATE: u32 = 48_000;
const RUNS: usize = 7;
const MAX_BLOCK_FRAMES: usize = 1024;
const EFFECT_KINDS: [&str; 4] = [
    builtin::EQ_ID,
    builtin::COMPRESSOR_ID,
    builtin::PLATE_ID,
    builtin::LIMITER_ID,
];
const FL_EFFECTS: [&str; 4] = [
    "Fruity Parametric EQ 2",
    "Fruity Compressor",
    "Fruity Reeverb 2",
    "Fruity Limiter",
];

struct Step {
    name: &'static str,
    median: Duration,
    allocations: u64,
    bytes: u64,
}

fn measure<T>(name: &'static str, mut step: impl FnMut() -> T) -> Step {
    let before = (
        ALLOCATIONS.load(Ordering::Relaxed),
        ALLOCATED_BYTES.load(Ordering::Relaxed),
    );
    std::hint::black_box(step());
    let allocations = ALLOCATIONS.load(Ordering::Relaxed) - before.0;
    let bytes = ALLOCATED_BYTES.load(Ordering::Relaxed) - before.1;
    let mut times: Vec<Duration> = (0..RUNS)
        .map(|_| {
            let start = Instant::now();
            std::hint::black_box(step());
            start.elapsed()
        })
        .collect();
    times.sort_unstable();
    Step {
        name,
        median: times[times.len() / 2],
        allocations,
        bytes,
    }
}

fn write_wav(path: &Path, seed: usize) {
    let spec = hound::WavSpec {
        channels: 2,
        sample_rate: RATE,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut writer = hound::WavWriter::create(path, spec).expect("wav");
    let frames = (SAMPLE_SECONDS * f64::from(RATE)) as usize;
    let mut value = seed as u32 | 1;
    for _ in 0..frames * 2 {
        // xorshift noise: cheap, and no two files alike.
        value ^= value << 13;
        value ^= value >> 17;
        value ^= value << 5;
        writer.write_sample((value >> 16) as i16).expect("sample");
    }
    writer.finalize().expect("finalize");
}

fn sample_paths(folder: &Path) -> Vec<PathBuf> {
    let samples = folder.join("samples");
    std::fs::create_dir_all(&samples).expect("folder");
    (0..CHANNELS)
        .map(|index| {
            let path = samples.join(format!("sample-{index:02}.wav"));
            write_wav(&path, index + 1);
            path
        })
        .collect()
}

fn big_project(samples: &[PathBuf]) -> Project {
    let mut project = Project::new_default();
    project.channels.clear();
    project.patterns.clear();
    project.playlist.tracks.clear();
    for (index, path) in samples.iter().enumerate() {
        let sample = project.allocate_sample_id();
        project.samples.push(SampleRef {
            id: sample,
            path: path.clone(),
            relative_path: None,
        });
        let mut channel = Channel::sampler(project.allocate_channel_id(), format!("Ch {index}"));
        if let ChannelKind::Sampler { sample: slot, .. } = &mut channel.kind {
            *slot = Some(sample);
        }
        channel.mixer_track = MixerTrackIndex((index % (EFFECTS / EFFECTS_PER_INSERT) + 1) as u16);
        project.channels.push(channel);
    }
    for number in 0..PATTERNS {
        let mut pattern = Pattern::numbered(project.allocate_pattern_id(), number + 1);
        for lane in 0..LANES_PER_PATTERN {
            let channel = project.channels[(number + lane * 7) % CHANNELS].id;
            let notes = (0..NOTES_PER_LANE)
                .map(|step| Note {
                    id: project.allocate_note_id(),
                    start: Tick(step as u64 * STEP_TICKS),
                    length: Tick(STEP_TICKS),
                    key: 48 + (step % 24) as u8,
                    velocity: 0.8,
                    pan: 0.0,
                    muted: false,
                    expr: Default::default(),
                })
                .collect();
            pattern.lanes.push(PatternLane { channel, notes });
        }
        // Lanes are kept in channel order, as a load leaves them.
        pattern.lanes.sort_by_key(|lane| lane.channel);
        project.patterns.push(pattern);
    }
    for number in 1..=TRACKS {
        let id = project.allocate_playlist_track_id();
        project
            .playlist
            .tracks
            .push(PlaylistTrack::numbered(id, number));
    }
    let mut clips: Vec<Clip> = (0..CLIPS)
        .map(|index| Clip {
            id: project.allocate_clip_id(),
            track: project.playlist.tracks[index % TRACKS].id,
            start: Tick((index / TRACKS) as u64 * CLIP_TICKS),
            length: Tick(CLIP_TICKS),
            source: ClipSource::Pattern {
                pattern: project.patterns[index % PATTERNS].id,
                offset: Tick::ZERO,
            },
            muted: false,
        })
        .collect();
    clips.sort_by_key(|clip| (clip.start, clip.id));
    project.playlist.clips = clips;
    for index in 0..EFFECTS {
        let id = project.allocate_effect_slot_id();
        let processor = ProcessorConfig {
            processor: ProcessorId::new(EFFECT_KINDS[index % EFFECT_KINDS.len()]),
            state: Default::default(),
            sandbox: None,
        };
        project.mixer.tracks[index / EFFECTS_PER_INSERT + 1]
            .effects
            .push(EffectSlot::new(id, processor));
    }
    project
}

/// FL Studio 20 event writer, enough for channels, patterns, the playlist
/// and mixer effects. Event ids follow PyFLP, as the importer's do.
#[derive(Default)]
struct FlWriter {
    events: Vec<u8>,
}

const FL_WORD: u8 = 64;
const FL_DWORD: u8 = 128;
const FL_TEXT: u8 = 192;
const FL_CHANNEL_TYPE: u8 = 21;
const FL_CHANNEL_NEW: u8 = FL_WORD;
const FL_PATTERN_NEW: u8 = FL_WORD + 1;
const FL_INSERT_OUTPUT: u8 = FL_DWORD + 19;
const FL_TEMPO: u8 = FL_DWORD + 28;
const FL_PATTERN_NAME: u8 = FL_TEXT + 1;
const FL_SAMPLE_PATH: u8 = FL_TEXT + 4;
const FL_VERSION: u8 = FL_TEXT + 7;
const FL_PLUGIN_INTERNAL_NAME: u8 = FL_TEXT + 9;
const FL_PLUGIN_NAME: u8 = FL_TEXT + 11;
const FL_INSERT_NAME: u8 = FL_TEXT + 12;
const FL_PLUGIN_WRAPPER: u8 = FL_TEXT + 20;
const FL_PATTERN_NOTES: u8 = FL_TEXT + 32;
const FL_PLAYLIST_ITEMS: u8 = FL_TEXT + 41;
const FL_TYPE_SAMPLER: u8 = 0;
const FL_PPQ: u16 = 96;
const FL_ITEM_BASE: u16 = 20_480;
const FL_LAST_TRACK: u16 = 499;

impl FlWriter {
    fn byte(&mut self, id: u8, value: u8) -> &mut Self {
        self.events.extend([id, value]);
        self
    }

    fn word(&mut self, id: u8, value: u16) -> &mut Self {
        self.events.push(id);
        self.events.extend(value.to_le_bytes());
        self
    }

    fn dword(&mut self, id: u8, value: u32) -> &mut Self {
        self.events.push(id);
        self.events.extend(value.to_le_bytes());
        self
    }

    fn data(&mut self, id: u8, payload: &[u8]) -> &mut Self {
        self.events.push(id);
        let mut length = payload.len();
        loop {
            let low = (length & 0x7f) as u8;
            length >>= 7;
            if length == 0 {
                self.events.push(low);
                break;
            }
            self.events.push(low | 0x80);
        }
        self.events.extend(payload);
        self
    }

    fn ascii(&mut self, id: u8, text: &str) -> &mut Self {
        let mut bytes = text.as_bytes().to_vec();
        bytes.push(0);
        self.data(id, &bytes)
    }

    fn text(&mut self, id: u8, text: &str) -> &mut Self {
        let mut bytes: Vec<u8> = text.encode_utf16().flat_map(u16::to_le_bytes).collect();
        bytes.extend([0, 0]);
        self.data(id, &bytes)
    }

    fn finish(&self) -> Vec<u8> {
        let mut file = b"FLhd".to_vec();
        file.extend(6u32.to_le_bytes());
        file.extend(0i16.to_le_bytes());
        file.extend(0u16.to_le_bytes());
        file.extend(FL_PPQ.to_le_bytes());
        file.extend(b"FLdt");
        file.extend((self.events.len() as u32).to_le_bytes());
        file.extend(&self.events);
        file
    }
}

fn fl_note(position: u32, channel: u16, length: u32, key: u16) -> Vec<u8> {
    let mut bytes = Vec::new();
    bytes.extend(position.to_le_bytes());
    bytes.extend(0x4000u16.to_le_bytes());
    bytes.extend(channel.to_le_bytes());
    bytes.extend(length.to_le_bytes());
    bytes.extend(key.to_le_bytes());
    bytes.extend(0u16.to_le_bytes());
    bytes.extend([120, 0, 64, 0, 64, 100, 128, 128]);
    bytes
}

fn fl_item(position: u32, pattern: u16, length: u32, track: u16) -> Vec<u8> {
    let mut bytes = Vec::new();
    bytes.extend(position.to_le_bytes());
    bytes.extend(FL_ITEM_BASE.to_le_bytes());
    bytes.extend((FL_ITEM_BASE + pattern).to_le_bytes());
    bytes.extend(length.to_le_bytes());
    bytes.extend((FL_LAST_TRACK - track).to_le_bytes());
    bytes.extend(0u16.to_le_bytes());
    bytes.extend([120, 0]);
    bytes.extend(0u16.to_le_bytes());
    bytes.extend([64, 100, 128, 128]);
    bytes.extend((-1.0f32).to_le_bytes());
    bytes.extend((-1.0f32).to_le_bytes());
    bytes
}

fn big_flp(samples: &[PathBuf]) -> Vec<u8> {
    let mut w = FlWriter::default();
    w.ascii(FL_VERSION, "20.8.4.2576").dword(FL_TEMPO, 140_000);
    let ppq_step = u32::from(FL_PPQ) / 4;
    for number in 1..=PATTERNS as u16 {
        let notes: Vec<u8> = (0..LANES_PER_PATTERN)
            .flat_map(|lane| {
                let channel = (usize::from(number) + lane * 7) % CHANNELS;
                (0..NOTES_PER_LANE).flat_map(move |step| {
                    fl_note(
                        step as u32 * ppq_step,
                        channel as u16,
                        ppq_step,
                        48 + (step % 24) as u16,
                    )
                })
            })
            .collect();
        w.word(FL_PATTERN_NEW, number)
            .text(FL_PATTERN_NAME, &format!("Pattern {number}"))
            .data(FL_PATTERN_NOTES, &notes);
    }
    for (index, path) in samples.iter().enumerate() {
        w.word(FL_CHANNEL_NEW, index as u16)
            .byte(FL_CHANNEL_TYPE, FL_TYPE_SAMPLER)
            .text(FL_SAMPLE_PATH, &path.display().to_string())
            .text(FL_PLUGIN_NAME, &format!("Ch {index}"));
    }
    let items: Vec<u8> = (0..CLIPS)
        .flat_map(|index| {
            fl_item(
                (index / TRACKS) as u32 * u32::from(FL_PPQ) * 4,
                (index % PATTERNS) as u16 + 1,
                u32::from(FL_PPQ) * 4,
                (index % TRACKS) as u16,
            )
        })
        .collect();
    w.data(FL_PLAYLIST_ITEMS, &items);
    for insert in 0..=EFFECTS / EFFECTS_PER_INSERT {
        w.text(FL_INSERT_NAME, &format!("Insert {insert}"));
        if insert > 0 {
            for slot in 0..EFFECTS_PER_INSERT {
                let kind = FL_EFFECTS[(insert * EFFECTS_PER_INSERT + slot) % FL_EFFECTS.len()];
                let mut wrapper = vec![0u8; 8];
                wrapper[4] = slot as u8;
                w.text(FL_PLUGIN_INTERNAL_NAME, kind)
                    .data(FL_PLUGIN_WRAPPER, &wrapper);
            }
        }
        w.dword(FL_INSERT_OUTPUT, u32::MAX);
    }
    w.finish()
}

fn decode_all(project: &Project) -> SamplePool {
    let mut pool = SamplePool::new();
    for sample in &project.samples {
        let buffer = decode_file(&sample.path, RATE).expect("decode");
        std::hint::black_box(compute_peaks(&buffer));
        pool.insert(sample.id, Arc::new(buffer));
    }
    pool
}

fn main() {
    let dir = tempfile::tempdir().expect("temp");
    let samples = sample_paths(dir.path());
    let sample_bytes: u64 = samples
        .iter()
        .map(|path| std::fs::metadata(path).expect("metadata").len())
        .sum();
    let project = big_project(&samples);
    let osp = dir.path().join("big.osp");
    let flp = dir.path().join("big.flp");
    std::fs::write(&flp, big_flp(&samples)).expect("flp");

    let mut steps = vec![measure("save", || {
        save_project(&project, &osp).expect("save")
    })];
    steps.push(measure("load", || load_project(&osp).expect("load")));
    let loaded = load_project(&osp).expect("load").project;
    // A load fills in each sample's relative path; nothing else may change.
    let mut unrelated = loaded.clone();
    for sample in &mut unrelated.samples {
        sample.relative_path = None;
    }
    assert_eq!(
        unrelated, project,
        "a saved project must load back the same"
    );
    let saved = std::fs::read(&osp).expect("osp");
    let again = dir.path().join("again.osp");
    save_project(&loaded, &again).expect("save");
    assert_eq!(
        saved,
        std::fs::read(&again).expect("osp"),
        "saving a loaded project must write the same file"
    );
    steps.push(measure("decode samples + peaks", || decode_all(&loaded)));
    let paths: Vec<&Path> = loaded
        .samples
        .iter()
        .map(|sample| sample.path.as_path())
        .collect();
    steps.push(measure("decode samples, render", || {
        decode_files(&paths, RATE)
    }));
    let pool = decode_all(&loaded);
    let setup = ProcessSetup {
        sample_rate: RATE,
        max_block_frames: MAX_BLOCK_FRAMES,
    };
    let registry = Arc::new(Registry::with_builtins());
    steps.push(measure("instantiate + compile", || {
        compile_offline(&loaded, &pool, Arc::clone(&registry), setup)
    }));
    steps.push(measure("import flp", || import_flp(&flp).expect("flp")));
    let imported = import_flp(&flp).expect("flp").project;

    println!(
        "load_save: {} channels, {} patterns, {} clips, {} effects, {:.1} MB samples, osp {:.1} KB",
        loaded.channels.len(),
        loaded.patterns.len(),
        loaded.playlist.clips.len(),
        loaded
            .mixer
            .tracks
            .iter()
            .map(|track| track.effects.len())
            .sum::<usize>(),
        sample_bytes as f64 / 1e6,
        std::fs::metadata(&osp).expect("osp").len() as f64 / 1e3,
    );
    println!(
        "load_save: flp import has {} channels, {} patterns, {} clips",
        imported.channels.len(),
        imported.patterns.len(),
        imported.playlist.clips.len(),
    );
    for step in steps {
        println!(
            "load_save {:<24} median {:>10.2?}  allocs {:>9}  alloc MB {:>8.1}",
            step.name,
            step.median,
            step.allocations,
            step.bytes as f64 / 1e6,
        );
    }
}
