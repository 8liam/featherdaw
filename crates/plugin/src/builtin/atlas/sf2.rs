//! SoundFont 2 reader: one preset becomes a patch. Instrument zones give the
//! sample, key and velocity ranges, root key, tuning, loop, pan, attenuation
//! and volume envelope. Preset zones narrow the ranges and add tuning and
//! attenuation. Modulators are ignored. Only the headers and the samples the
//! preset uses are read: a SoundFont can hold gigabytes of audio.

use std::io::{Read, Seek, SeekFrom};
use std::sync::Arc;

use super::config::{CENTS, MAX_KEY};
use super::patch::{EnvSpec, LoopMode, Patch, Region, SampleData};

/// Bytes of a chunk's id and size.
const CHUNK_HEADER: u64 = 8;
/// Bytes before the first chunk: the RIFF id, size and form type.
const RIFF_HEADER: u64 = 12;
/// Bytes of the type at the start of a list.
const LIST_TYPE: u64 = 4;
const PHDR_SIZE: usize = 38;
const BAG_SIZE: usize = 4;
const GEN_SIZE: usize = 4;
const INST_SIZE: usize = 22;
const SHDR_SIZE: usize = 46;
const NAME_SIZE: usize = 20;
/// Bytes of one 16-bit frame.
const SAMPLE_BYTES: u64 = 2;
const ROM_SAMPLE: u16 = 0x8000;
const I16_SCALE: f32 = 1.0 / 32_768.0;
const COARSE_FRAMES: i64 = 32_768;
/// Timecents of the default envelope stages (about one millisecond).
const DEFAULT_TIMECENTS: i16 = -12_000;
const TIMECENTS_PER_OCTAVE: f64 = 1_200.0;
/// Centibels per decibel.
const CENTIBELS: f64 = 10.0;
/// Pan unit: 0.1 percent, so 500 is hard right.
const PAN_RANGE: f64 = 500.0;

mod generator {
    pub const START_OFFSET: u16 = 0;
    pub const END_OFFSET: u16 = 1;
    pub const LOOP_START_OFFSET: u16 = 2;
    pub const LOOP_END_OFFSET: u16 = 3;
    pub const START_COARSE: u16 = 4;
    pub const END_COARSE: u16 = 12;
    pub const PAN: u16 = 17;
    pub const DELAY_VOL_ENV: u16 = 33;
    pub const ATTACK_VOL_ENV: u16 = 34;
    pub const HOLD_VOL_ENV: u16 = 35;
    pub const DECAY_VOL_ENV: u16 = 36;
    pub const SUSTAIN_VOL_ENV: u16 = 37;
    pub const RELEASE_VOL_ENV: u16 = 38;
    pub const INSTRUMENT: u16 = 41;
    pub const KEY_RANGE: u16 = 43;
    pub const VEL_RANGE: u16 = 44;
    pub const LOOP_START_COARSE: u16 = 45;
    pub const ATTENUATION: u16 = 48;
    pub const LOOP_END_COARSE: u16 = 50;
    pub const COARSE_TUNE: u16 = 51;
    pub const FINE_TUNE: u16 = 52;
    pub const SAMPLE_ID: u16 = 53;
    pub const SAMPLE_MODES: u16 = 54;
    pub const SCALE_TUNING: u16 = 56;
    pub const EXCLUSIVE_CLASS: u16 = 57;
    pub const ROOT_KEY: u16 = 58;
    pub const COUNT: usize = 61;
}

/// A stretch of the file, in bytes.
#[derive(Clone, Copy, Default)]
struct Span {
    start: u64,
    end: u64,
}

impl Span {
    fn len(self) -> u64 {
        self.end.saturating_sub(self.start)
    }
}

/// The preset headers, and where the audio is.
#[derive(Default)]
struct Chunks {
    smpl: Span,
    phdr: Vec<u8>,
    pbag: Vec<u8>,
    pgen: Vec<u8>,
    inst: Vec<u8>,
    ibag: Vec<u8>,
    igen: Vec<u8>,
    shdr: Vec<u8>,
}

fn u16_at(data: &[u8], at: usize) -> u16 {
    data.get(at..at + 2)
        .map_or(0, |b| u16::from_le_bytes([b[0], b[1]]))
}

fn u32_at(data: &[u8], at: usize) -> u32 {
    data.get(at..at + 4)
        .map_or(0, |b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

fn name_at(data: &[u8], at: usize) -> String {
    let bytes = data.get(at..at + NAME_SIZE).unwrap_or_default();
    let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
    String::from_utf8_lossy(&bytes[..end]).trim().to_owned()
}

fn read_at(file: &mut (impl Read + Seek), span: Span) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::new();
    file.seek(SeekFrom::Start(span.start))
        .and_then(|_| file.take(span.len()).read_to_end(&mut bytes))
        .map_err(|error| error.to_string())?;
    Ok(bytes)
}

/// The `(id, body)` sub-chunks of a RIFF list body. A body that runs past
/// the list is cut there.
fn chunks(file: &mut (impl Read + Seek), list: Span) -> Result<Vec<([u8; 4], Span)>, String> {
    let mut found = Vec::new();
    let mut at = list.start;
    while at + CHUNK_HEADER <= list.end {
        let start = at + CHUNK_HEADER;
        let header = read_at(
            file,
            Span {
                start: at,
                end: start,
            },
        )?;
        let id = header.first_chunk::<4>().copied().unwrap_or_default();
        let size = u64::from(u32_at(&header, 4));
        let end = (start + size).min(list.end);
        found.push((id, Span { start, end }));
        at = start + size + (size & 1);
    }
    Ok(found)
}

fn find_chunks(file: &mut (impl Read + Seek)) -> Result<Chunks, String> {
    let length = file
        .seek(SeekFrom::End(0))
        .map_err(|error| error.to_string())?;
    let riff = read_at(
        file,
        Span {
            start: 0,
            end: RIFF_HEADER,
        },
    )?;
    if riff.get(..4) != Some(b"RIFF") || riff.get(8..12) != Some(b"sfbk") {
        return Err("not a SoundFont 2 file".to_owned());
    }
    let mut found = Chunks::default();
    let body = Span {
        start: RIFF_HEADER,
        end: (u64::from(u32_at(&riff, 4)) + CHUNK_HEADER).min(length),
    };
    for (id, list) in chunks(file, body)? {
        if &id != b"LIST" || list.len() < LIST_TYPE {
            continue;
        }
        let list = Span {
            start: list.start + LIST_TYPE,
            ..list
        };
        for (sub, span) in chunks(file, list)? {
            let headers = match &sub {
                b"smpl" => {
                    found.smpl = span;
                    continue;
                }
                b"phdr" => &mut found.phdr,
                b"pbag" => &mut found.pbag,
                b"pgen" => &mut found.pgen,
                b"inst" => &mut found.inst,
                b"ibag" => &mut found.ibag,
                b"igen" => &mut found.igen,
                b"shdr" => &mut found.shdr,
                _ => continue,
            };
            *headers = read_at(file, span)?;
        }
    }
    if found.phdr.len() < 2 * PHDR_SIZE || found.shdr.is_empty() {
        return Err("the SoundFont has no presets".to_owned());
    }
    Ok(found)
}

/// Preset names in file order.
pub(super) fn preset_names(file: &mut (impl Read + Seek)) -> Result<Vec<String>, String> {
    let chunks = find_chunks(file)?;
    let count = chunks.phdr.len() / PHDR_SIZE - 1;
    Ok((0..count)
        .map(|index| name_at(&chunks.phdr, index * PHDR_SIZE))
        .collect())
}

/// Generator values of one zone, `None` where unset.
#[derive(Clone)]
struct Zone([Option<i16>; generator::COUNT]);

impl Zone {
    fn empty() -> Self {
        Self([None; generator::COUNT])
    }

    fn get(&self, id: u16) -> Option<i16> {
        self.0.get(usize::from(id)).copied().flatten()
    }

    /// Low and high byte of a range generator.
    fn range(&self, id: u16) -> Option<(u8, u8)> {
        self.get(id).map(|value| {
            let [lo, hi] = value.to_le_bytes();
            (lo.min(MAX_KEY), hi.min(MAX_KEY))
        })
    }

    fn unsigned(&self, id: u16) -> Option<u16> {
        self.get(id)
            .map(|value| u16::from_le_bytes(value.to_le_bytes()))
    }

    fn over(&self, global: &Zone) -> Zone {
        let mut merged = global.clone();
        for (slot, value) in merged.0.iter_mut().zip(self.0) {
            if value.is_some() {
                *slot = value;
            }
        }
        merged
    }
}

/// Zones of preset or instrument `index`. A first zone without the
/// terminal generator is global and comes back separately.
fn zones(
    headers: &[u8],
    header_size: usize,
    bag_offset: usize,
    bags: &[u8],
    gens: &[u8],
    index: usize,
    terminal: u16,
) -> (Zone, Vec<Zone>) {
    let first_bag = usize::from(u16_at(headers, index * header_size + bag_offset));
    let last_bag = usize::from(u16_at(headers, (index + 1) * header_size + bag_offset));
    let mut global = Zone::empty();
    let mut list = Vec::new();
    for bag in first_bag..last_bag {
        let first_gen = usize::from(u16_at(bags, bag * BAG_SIZE));
        let last_gen = usize::from(u16_at(bags, (bag + 1) * BAG_SIZE));
        let mut zone = Zone::empty();
        for generator in first_gen..last_gen {
            let at = generator * GEN_SIZE;
            let id = usize::from(u16_at(gens, at));
            let value = i16::from_le_bytes(u16_at(gens, at + 2).to_le_bytes());
            if let Some(slot) = zone.0.get_mut(id) {
                *slot = Some(value);
            }
        }
        if zone.get(terminal).is_some() {
            list.push(zone);
        } else if bag == first_bag {
            global = zone;
        }
    }
    (global, list)
}

fn seconds(timecents: Option<i16>) -> f64 {
    let tc = f64::from(timecents.unwrap_or(DEFAULT_TIMECENTS));
    (tc / TIMECENTS_PER_OCTAVE).exp2()
}

fn intersect(a: (u8, u8), b: Option<(u8, u8)>) -> (u8, u8) {
    b.map_or(a, |b| (a.0.max(b.0), a.1.min(b.1)))
}

struct SampleHeader {
    start: usize,
    end: usize,
    loop_start: usize,
    loop_end: usize,
    rate: u32,
    pitch: u8,
    correction: i8,
}

fn sample_header(shdr: &[u8], index: usize) -> Option<SampleHeader> {
    let at = index * SHDR_SIZE;
    if at + SHDR_SIZE > shdr.len() || u16_at(shdr, at + 44) & ROM_SAMPLE != 0 {
        return None;
    }
    Some(SampleHeader {
        start: u32_at(shdr, at + 20) as usize,
        end: u32_at(shdr, at + 24) as usize,
        loop_start: u32_at(shdr, at + 28) as usize,
        loop_end: u32_at(shdr, at + 32) as usize,
        rate: u32_at(shdr, at + 36),
        pitch: shdr.get(at + 40).copied().unwrap_or(60),
        correction: i8::from_le_bytes([shdr.get(at + 41).copied().unwrap_or(0)]),
    })
}

fn offset(base: usize, fine: Option<i16>, coarse: Option<i16>) -> usize {
    let shift = i64::from(fine.unwrap_or(0)) + i64::from(coarse.unwrap_or(0)) * COARSE_FRAMES;
    (base as i64 + shift).max(0) as usize
}

/// Builds preset `preset` (file order, from 0) as a patch.
pub(super) fn load(file: &mut (impl Read + Seek), preset: usize) -> Result<Patch, String> {
    let chunks = find_chunks(file)?;
    let presets = chunks.phdr.len() / PHDR_SIZE - 1;
    if preset >= presets {
        return Err(format!(
            "preset {preset} does not exist; the SoundFont has {presets}"
        ));
    }
    let instruments = (chunks.inst.len() / INST_SIZE).saturating_sub(1);
    let name = name_at(&chunks.phdr, preset * PHDR_SIZE);
    let (preset_global, preset_zones) = zones(
        &chunks.phdr,
        PHDR_SIZE,
        24,
        &chunks.pbag,
        &chunks.pgen,
        preset,
        generator::INSTRUMENT,
    );
    let mut samples = Vec::new();
    let mut sample_ids: Vec<usize> = Vec::new();
    let mut regions = Vec::new();
    for preset_zone in preset_zones {
        let preset_zone = preset_zone.over(&preset_global);
        let Some(instrument) = preset_zone.unsigned(generator::INSTRUMENT).map(usize::from) else {
            continue;
        };
        if instrument >= instruments {
            continue;
        }
        let (inst_global, inst_zones) = zones(
            &chunks.inst,
            INST_SIZE,
            20,
            &chunks.ibag,
            &chunks.igen,
            instrument,
            generator::SAMPLE_ID,
        );
        for zone in inst_zones {
            let zone = zone.over(&inst_global);
            let Some(id) = zone.unsigned(generator::SAMPLE_ID).map(usize::from) else {
                continue;
            };
            let Some(header) = sample_header(&chunks.shdr, id) else {
                continue;
            };
            let index = match sample_ids.iter().position(|&known| known == id) {
                Some(index) => index,
                None => {
                    let Some(data) = decode(file, chunks.smpl, &header)? else {
                        continue;
                    };
                    sample_ids.push(id);
                    samples.push(Arc::new(data));
                    sample_ids.len() - 1
                }
            };
            regions.push(region(&zone, &preset_zone, &header, index));
        }
    }
    if regions.is_empty() {
        return Err(format!("preset \"{name}\" has no playable zones"));
    }
    Ok(Patch { samples, regions })
}

/// The frames from `header.start` to `header.end` as mono floats.
fn decode(
    file: &mut (impl Read + Seek),
    smpl: Span,
    header: &SampleHeader,
) -> Result<Option<SampleData>, String> {
    let start = header.start as u64 * SAMPLE_BYTES;
    let end = (header.end as u64 * SAMPLE_BYTES).min(smpl.len());
    if end <= start || header.rate == 0 {
        return Ok(None);
    }
    let bytes = read_at(
        file,
        Span {
            start: smpl.start + start,
            end: smpl.start + end,
        },
    )?;
    let frames = bytes
        .as_chunks::<2>()
        .0
        .iter()
        .map(|&b| f32::from(i16::from_le_bytes(b)) * I16_SCALE)
        .collect();
    Ok(Some(SampleData::Mono {
        rate: f64::from(header.rate),
        frames,
    }))
}

fn region(zone: &Zone, preset: &Zone, header: &SampleHeader, sample: usize) -> Region {
    use generator::*;
    let keys = intersect(
        zone.range(KEY_RANGE).unwrap_or((0, MAX_KEY)),
        preset.range(KEY_RANGE),
    );
    let vels = intersect(
        zone.range(VEL_RANGE).unwrap_or((0, MAX_KEY)),
        preset.range(VEL_RANGE),
    );
    let tune_semis = f64::from(zone.get(COARSE_TUNE).unwrap_or(0))
        + f64::from(preset.get(COARSE_TUNE).unwrap_or(0));
    let tune_cents = f64::from(zone.get(FINE_TUNE).unwrap_or(0))
        + f64::from(preset.get(FINE_TUNE).unwrap_or(0))
        + f64::from(header.correction);
    let attenuation = f64::from(zone.get(ATTENUATION).unwrap_or(0).max(0))
        + f64::from(preset.get(ATTENUATION).unwrap_or(0).max(0));
    let root = zone
        .get(ROOT_KEY)
        .filter(|key| (0..=i16::from(MAX_KEY)).contains(key))
        .map_or(header.pitch.min(MAX_KEY), |key| key as u8);
    let start = offset(0, zone.get(START_OFFSET), zone.get(START_COARSE));
    let length = header.end.saturating_sub(header.start);
    let end = offset(length, zone.get(END_OFFSET), zone.get(END_COARSE));
    let loop_start = offset(
        header.loop_start.saturating_sub(header.start),
        zone.get(LOOP_START_OFFSET),
        zone.get(LOOP_START_COARSE),
    );
    let loop_end = offset(
        header.loop_end.saturating_sub(header.start),
        zone.get(LOOP_END_OFFSET),
        zone.get(LOOP_END_COARSE),
    );
    let loop_mode = match zone.get(SAMPLE_MODES).unwrap_or(0) & 3 {
        1 => LoopMode::Continuous,
        3 => LoopMode::Sustain,
        _ => LoopMode::NoLoop,
    };
    let sustain_cb = f64::from(zone.get(SUSTAIN_VOL_ENV).unwrap_or(0).max(0));
    let pan = f64::from(zone.get(PAN).unwrap_or(0)) + f64::from(preset.get(PAN).unwrap_or(0));
    let exclusive = zone.unsigned(EXCLUSIVE_CLASS).map_or(0, u32::from);
    let mut region = Region {
        sample,
        lokey: keys.0,
        hikey: keys.1,
        lovel: vels.0.max(1),
        hivel: vels.1,
        keycenter: root,
        tune: tune_semis * CENTS + tune_cents,
        keytrack: f64::from(zone.get(SCALE_TUNING).unwrap_or(100)),
        gain: 10f64.powf(-attenuation / CENTIBELS / 20.0),
        pan: (pan / PAN_RANGE).clamp(-1.0, 1.0),
        loop_mode,
        loop_start,
        loop_end,
        offset: start,
        end,
        env: EnvSpec {
            delay: seconds(zone.get(DELAY_VOL_ENV)),
            attack: seconds(zone.get(ATTACK_VOL_ENV)),
            hold: seconds(zone.get(HOLD_VOL_ENV)),
            decay: seconds(zone.get(DECAY_VOL_ENV)),
            sustain: 10f64.powf(-sustain_cb / CENTIBELS / 20.0),
            release: seconds(zone.get(RELEASE_VOL_ENV)),
        },
        seq_length: 1,
        seq_position: 1,
        group: exclusive,
        off_by: exclusive,
    };
    region.fit(length);
    region
}
