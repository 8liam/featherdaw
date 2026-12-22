//! Upgraded effects still sound the same on projects saved before the
//! upgrade. Each case renders a fixed stereo signal through an effect restored
//! from old parameter values only, and compares a hash of the output bits with
//! the one the effect produced before its new parameters existed. The hashes
//! are bit-exact, so they hold only on the platform that recorded them.
//!
//! Optimised builds also fuse a sine and a cosine of one angle into a single
//! `__sincosf_stret` call, which rounds differently from separate `sinf` and
//! `cosf` calls. Cases whose effect runs an LFO record that hash as well.

use super::dynamics_kit::test_signals::hits;
use super::test_support::*;
use crate::processor::{Event, EventKind, NoteEvent, ProcessBlock, TransportInfo};
use crate::registry::ProcessorFactory;

const FRAMES: usize = 24_000;
const TEMPO: f64 = 120.0;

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

fn render(factory: &dyn ProcessorFactory, params: &[(u32, f64)]) -> u64 {
    let mut rig = Rig::with_state(factory, params);
    rig.transport = TransportInfo {
        tempo: TEMPO,
        ..TransportInfo::default()
    };
    let left: Vec<f32> = hits(0.4, FRAMES)
        .iter()
        .zip(noise(0.1, FRAMES, 7))
        .map(|(hit, noise)| hit + noise)
        .collect();
    let right: Vec<f32> = sweep(40.0, 12_000.0, 0.3, FRAMES)
        .iter()
        .zip(noise(0.05, FRAMES, 11))
        .map(|(tone, noise)| tone + noise)
        .collect();
    let output = rig.run(&left, &right);
    output.iter().for_each(|channel| assert_finite(channel));
    hash(&output)
}

struct Case {
    name: &'static str,
    factory: fn() -> Box<dyn ProcessorFactory>,
    params: &'static [(u32, f64)],
    expected: u64,
}

/// Hashes of optimised builds, where they differ from [`Case::expected`].
const OPTIMISED: &[(&str, u64)] = &[("reverb every param", 0xcf0e_3878_c602_4551)];

/// The hash `case` should render in this build.
fn expected(case: &Case) -> u64 {
    if cfg!(debug_assertions) {
        return case.expected;
    }
    OPTIMISED
        .iter()
        .find(|(name, _)| *name == case.name)
        .map_or(case.expected, |(_, hash)| *hash)
}

const CASES: &[Case] = &[
    Case {
        name: "delay default",
        factory: || Box::new(super::delay::factory()),
        params: &[],
        expected: 0x7ff8_4d84_6851_175b,
    },
    Case {
        name: "delay old project",
        factory: || Box::new(super::delay::metered_factory()),
        params: &[
            (0, 250.0),
            (1, 0.6),
            (2, 0.4),
            (3, 3.0),
            (4, 1.0),
            (5, 4_000.0),
            (6, 150.0),
        ],
        expected: 0xaf88_6016_6e02_3b6b,
    },
    Case {
        name: "eq default",
        factory: || Box::new(super::eq::factory()),
        params: &[],
        expected: 0x108a_07df_5171_626c,
    },
    Case {
        name: "eq old project",
        factory: || Box::new(super::eq::factory()),
        params: &[
            (0, 80.0),
            (3, 1.0),
            (20, 500.0),
            (21, 6.0),
            (22, 2.0),
            (51, -4.0),
            (60, 12_000.0),
            (63, 1.0),
            (100, -1.5),
        ],
        expected: 0x6e39_21d5_fd41_11ab,
    },
    Case {
        name: "filter default",
        factory: || Box::new(super::filter::factory()),
        params: &[],
        expected: 0x160b_14dd_b443_89f2,
    },
    Case {
        name: "filter old project",
        factory: || Box::new(super::filter::factory()),
        params: &[(0, 2.0), (1, 800.0), (2, 0.7), (3, 6.0)],
        expected: 0x5b46_4de9_7e6b_0ac4,
    },
    Case {
        name: "stereo default",
        factory: || Box::new(super::stereo::factory()),
        params: &[],
        expected: 0x108a_07df_5171_626c,
    },
    Case {
        name: "stereo old project",
        factory: || Box::new(super::stereo::factory()),
        params: &[(0, 1.6), (1, 0.3), (3, 1.0), (4, 120.0), (5, -3.0)],
        expected: 0x0e3c_e0ff_91b3_2d34,
    },
    Case {
        name: "reverb default",
        factory: || Box::new(super::reverb::factory()),
        params: &[],
        expected: 0xe427_c1d6_b8c4_14b6,
    },
    Case {
        name: "reverb old project",
        factory: || Box::new(super::reverb::factory()),
        params: &[
            (0, 0.8),
            (1, 4_000.0),
            (2, 0.3),
            (3, 40.0),
            (4, 0.7),
            (5, 0.5),
        ],
        expected: 0xd854_31ef_4305_30a5,
    },
    Case {
        name: "reverb every param",
        factory: || Box::new(super::reverb::factory()),
        params: &[
            (0, 0.9),
            (1, 15_000.0),
            (2, 0.2),
            (3, 25.0),
            (4, 0.8),
            (5, 0.6),
            (7, 0.7),
            (8, 0.6),
            (9, 2.0),
            (10, 0.5),
            (11, 0.7),
            (12, 0.8),
        ],
        expected: 0x69bd_9e35_3612_ee5d,
    },
    Case {
        name: "reverb frozen",
        factory: || Box::new(super::reverb::factory()),
        params: &[(1, 3_000.0), (5, 0.5), (13, 1.0)],
        expected: 0x5b15_bd24_4436_d8e6,
    },
    Case {
        name: "delay every param",
        factory: || Box::new(super::delay::factory()),
        params: &[
            (0, 180.0),
            (1, 0.7),
            (2, 0.5),
            (4, 1.0),
            (5, 6_000.0),
            (6, 200.0),
            (7, 0.2),
            (8, 0.5),
            (9, 1.5),
            (10, 4.0),
            (11, 0.8),
            (12, 9.0),
            (13, 0.5),
        ],
        expected: 0xb8ef_7dd4_aae9_8775,
    },
    Case {
        name: "transient default",
        factory: || Box::new(super::transient::factory()),
        params: &[],
        expected: 0x108a_07df_5171_626c,
    },
    Case {
        name: "transient old project",
        factory: || Box::new(super::transient::factory()),
        params: &[(0, 9.0), (1, -6.0), (2, 0.7), (3, -2.0)],
        expected: 0xf92a_b873_b21d_f971,
    },
    Case {
        name: "multiband default",
        factory: || Box::new(super::multiband::factory()),
        params: &[],
        expected: 0xb553_5222_be0d_738c,
    },
    Case {
        name: "multiband old project",
        factory: || Box::new(super::multiband::factory()),
        params: &[
            (0, 6.0),
            (1, 4.0),
            (2, 120.0),
            (3, 1_000.0),
            (4, 6_000.0),
            (6, 3.0),
            (7, -0.5),
            (100, -20.0),
            (101, 4.0),
            (105, 1.0),
            (110, -18.0),
            (124, 2.0),
            (130, -30.0),
            (132, 1.0),
        ],
        expected: 0x7d7f_4ab7_c3ad_72e8,
    },
    Case {
        name: "maximizer old project",
        factory: || Box::new(super::maximizer::factory()),
        params: &[(0, 0.7), (1, 1.0), (2, -0.5)],
        expected: 0xe838_eb8e_a6a7_ba50,
    },
    Case {
        name: "shift default",
        factory: || Box::new(super::shift::factory()),
        params: &[],
        expected: 0x108a_07df_5171_626c,
    },
    Case {
        name: "shift old project",
        factory: || Box::new(super::shift::factory()),
        params: &[(0, 0.8), (2, 3.0), (5, 2.0), (6, 8.0), (1, 5.0)],
        expected: 0xe0b9_96d8_02a2_3a4b,
    },
    Case {
        name: "rotary before its meters",
        factory: || Box::new(super::rotary::factory()),
        params: &[(0, 1.0), (13, 6.0), (14, 0.9)],
        expected: 0xe757_0884_8526_dcb1,
    },
    Case {
        name: "tremolo before its meters",
        factory: || Box::new(super::tremolo::factory()),
        params: &[(0, 1.0), (1, 0.0), (2, 7.0), (5, 0.8), (6, 0.25)],
        expected: 0x8515_2785_1641_a0d0,
    },
    Case {
        name: "tape before its meters",
        factory: || Box::new(super::tape::factory()),
        params: &[(0, 9.0), (2, 0.4), (3, 0.3), (4, 0.2), (8, 0.8)],
        expected: 0xacca_403c_a2ec_8ddd,
    },
    Case {
        name: "stutter before its meters",
        factory: || Box::new(super::stutter::factory()),
        params: &[(1, 1.0), (2, 0.0), (4, 2.0)],
        expected: 0x50a7_2e83_d92e_7811,
    },
];

#[test]
#[cfg_attr(
    not(all(target_os = "macos", target_arch = "aarch64")),
    ignore = "hashes were recorded on macOS arm64; libm rounds sin and exp differently elsewhere"
)]
fn old_projects_render_as_before() {
    let mut failures = Vec::new();
    for case in CASES {
        let got = render((case.factory)().as_ref(), case.params);
        if got != expected(case) {
            failures.push(format!("{}: {got:#018x}", case.name));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// Notes of the instrument cases: a rising triad that overlaps, so mono modes
/// glide and poly modes stack, then every key lifts.
const NOTES: [(u8, usize, usize); 3] = [(48, 0, 14_000), (55, 3_000, 15_000), (64, 6_000, 16_000)];

fn note(key: u8) -> NoteEvent {
    NoteEvent {
        key,
        velocity: 0.8,
        channel: 0,
        note_id: None,
        glide: Default::default(),
        fine_pitch: 0.0,
    }
}

/// Renders the triad through an instrument restored from `params` and
/// hashes the output.
fn play(factory: &dyn ProcessorFactory, params: &[(u32, f64)]) -> u64 {
    let mut rig = Rig::with_state(factory, params);
    let mut events: Vec<Event> = NOTES
        .iter()
        .flat_map(|&(key, on, off)| {
            [
                (on, EventKind::NoteOn(note(key))),
                (off, EventKind::NoteOff(note(key))),
            ]
        })
        .map(|(offset, kind)| Event {
            offset: offset as u32,
            kind,
        })
        .collect();
    events.sort_by_key(|event| event.offset);
    let silence = [0.0; BLOCK];
    let mut output = [vec![0.0; FRAMES], vec![0.0; FRAMES]];
    let [left, right] = &mut output;
    let mut local = Vec::with_capacity(events.len());
    for start in (0..FRAMES).step_by(BLOCK) {
        let end = (start + BLOCK).min(FRAMES);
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
            transport: TransportInfo::default(),
        };
        rig.processor.process(&mut block);
    }
    output.iter().for_each(|channel| assert_finite(channel));
    assert!(peak(&output[0]) > 0.0, "the instrument is silent");
    hash(&output)
}

const INSTRUMENTS: &[Case] = &[
    Case {
        name: "stack default",
        factory: || Box::new(super::stack::factory()),
        params: &[],
        expected: 0xb085_9068_29a6_a90e,
    },
    Case {
        name: "stack old project",
        factory: || Box::new(super::stack::factory()),
        params: &[
            (7, 9.0),
            (8, 0.8),
            (12, 3.0),
            (121, 4.0),
            (122, 25.0),
            (123, 0.9),
        ],
        expected: 0x0465_c8f1_e9f7_bdfc,
    },
    Case {
        name: "stack old mono project",
        factory: || Box::new(super::stack::factory()),
        params: &[(119, 2.0), (120, 90.0), (121, 3.0)],
        expected: 0x6248_b7f1_d3e7_0348,
    },
    Case {
        name: "prism default",
        factory: || Box::new(super::prism::factory()),
        params: &[],
        expected: 0x2741_b64a_b47b_8cd9,
    },
    Case {
        name: "prism old project",
        factory: || Box::new(super::prism::factory()),
        params: &[
            (10, 7.0),
            (11, 0.5),
            (12, 0.3),
            (16, 1.0),
            (26, 3.0),
            (113, 60.0),
        ],
        expected: 0xb0da_9eb7_9010_0eaf,
    },
    Case {
        name: "triosc default",
        factory: || Box::new(super::triosc::factory()),
        params: &[],
        expected: 0x5220_6eb5_c6cb_7ee2,
    },
    Case {
        name: "triosc old project",
        factory: || Box::new(super::triosc::factory()),
        params: &[(0, 3.0), (31, 5.0), (32, 40.0), (34, 80.0), (35, 1.0)],
        expected: 0xdb53_c6f6_a188_ebf0,
    },
    Case {
        name: "wavetable default",
        factory: || Box::new(super::wavetable::factory()),
        params: &[],
        expected: 0x4794_da2f_30a1_2c7d,
    },
    Case {
        name: "wavetable old project",
        factory: || Box::new(super::wavetable::factory()),
        params: &[
            (1, 3.0),
            (2, 0.3),
            (6, 5.0),
            (12, 1.0),
            (13, 9.0),
            (14, 0.6),
            (18, 3.0),
            (24, 0.4),
            (27, 0.2),
            (30, 1.0),
            (31, 1_500.0),
            (32, 0.6),
            (33, 0.4),
            (35, 24.0),
            (52, 3.0),
            (53, 1.0),
            (54, 0.4),
            (55, 2.0),
            (56, 12.0),
            (57, 0.3),
        ],
        expected: 0x8e99_0557_96af_bb78,
    },
    Case {
        name: "wavetable old mono project",
        factory: || Box::new(super::wavetable::factory()),
        params: &[(1, 6.0), (2, 0.5), (76, 2.0), (77, 80.0)],
        expected: 0xe9ab_9d77_da03_a6e1,
    },
    Case {
        name: "wavetable bend and mirror",
        factory: || Box::new(super::wavetable::factory()),
        params: &[
            (1, 1.0),
            (12, 1.0),
            (82, 1.0),
            (83, 0.7),
            (86, 4.0),
            (87, 0.6),
        ],
        expected: 0x7154_e7e3_38f4_6f29,
    },
    Case {
        name: "wavetable one-way fm",
        factory: || Box::new(super::wavetable::factory()),
        params: &[
            (1, 1.0),
            (12, 1.0),
            (13, 6.0),
            (14, 0.5),
            (82, 5.0),
            (83, 0.6),
        ],
        expected: 0x23e4_dd0f_48a6_17b5,
    },
    Case {
        name: "wavetable fm from a bend",
        factory: || Box::new(super::wavetable::factory()),
        params: &[
            (1, 1.0),
            (12, 1.0),
            (82, 5.0),
            (83, 0.4),
            (86, 2.0),
            (87, 0.5),
        ],
        expected: 0x131d_4765_0541_1ff9,
    },
];

#[test]
#[cfg_attr(
    not(all(target_os = "macos", target_arch = "aarch64")),
    ignore = "hashes were recorded on macOS arm64; libm rounds sin and exp differently elsewhere"
)]
fn old_instrument_projects_render_as_before() {
    let mut failures = Vec::new();
    for case in INSTRUMENTS {
        let got = play((case.factory)().as_ref(), case.params);
        if got != case.expected {
            failures.push(format!("{}: {got:#018x}", case.name));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
