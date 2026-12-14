//! Upgraded effects still sound the same on projects saved before the
//! upgrade. Each case renders a fixed stereo signal through an effect restored
//! from old parameter values only, and compares a hash of the output bits with
//! the one the effect produced before its new parameters existed. The hashes
//! are bit-exact, so they hold only on the platform that recorded them.

use super::dynamics_kit::test_signals::hits;
use super::test_support::*;
use crate::processor::TransportInfo;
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

const CASES: &[Case] = &[
    Case {
        name: "delay default",
        factory: || Box::new(super::delay::factory()),
        params: &[],
        expected: 0x7ff8_4d84_6851_175b,
    },
    Case {
        name: "delay old project",
        factory: || Box::new(super::delay::factory()),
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
        if got != case.expected {
            failures.push(format!("{}: {got:#018x}", case.name));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
