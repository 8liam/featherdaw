//! The delay's editor: the echo pattern (left channel up from the floor,
//! right channel down from the top) and the feedback tone, then the
//! controls in groups.

use super::config::{
    FEEDBACK, FEEDBACK_HIGH_PASS, FEEDBACK_LOW_PASS, FEEDBACK_RESONANCE, MIX, PICTURE_BEAT_MS,
    PICTURE_ECHOES, PING_PONG, RESONANCE_Q_MAX, RESONANCE_Q_MIN, SPREAD, SYNC, SYNC_BEATS, TIME,
};
use crate::builtin::display::{SvfKind, read, response, svf_db};
use crate::layout::{
    CurvePoints, LayoutSpec, LayoutWidth, MeterSet, SectionSpec, ValueOf, meters,
    response as response_graph, taps,
};

/// Delay time in milliseconds; synced times assume 120 BPM.
fn time_ms(value: ValueOf<'_>) -> f64 {
    let last = (SYNC_BEATS.len() - 1) as f64;
    let beats = SYNC_BEATS[read(value, SYNC).round().clamp(0.0, last) as usize];
    if beats > 0.0 {
        beats * PICTURE_BEAT_MS
    } else {
        read(value, TIME)
    }
}

/// Each echo as a stem: left from the floor, right hanging from the top,
/// heights the echo level after the mix.
fn taps_picture(value: ValueOf<'_>) -> CurvePoints {
    let time = time_ms(value);
    let (feedback, mix) = (read(value, FEEDBACK), read(value, MIX));
    let spread = read(value, SPREAD);
    let ping_pong = read(value, PING_PONG) >= 0.5;
    let span = time * (PICTURE_ECHOES as f64 + spread).max(1.0);
    let mut points = Vec::new();
    for echo in 0..PICTURE_ECHOES {
        let level = mix * feedback.powi(echo as i32);
        let at = (echo + 1) as f64 * time;
        let (left, right) = if ping_pong {
            (echo % 2 == 0, echo % 2 == 1)
        } else {
            (true, true)
        };
        if left {
            points.extend([
                [(at / span) as f32, 0.0],
                [(at / span) as f32, level as f32],
            ]);
        }
        if right {
            let x = (at * (1.0 + spread) / span).min(1.0) as f32;
            points.extend([[x, 1.0], [x, (1.0 - level) as f32]]);
        }
    }
    points
}

/// The band the feedback filters leave each repeat.
fn tone_picture(value: ValueOf<'_>) -> CurvePoints {
    let resonance = read(value, FEEDBACK_RESONANCE);
    let q = RESONANCE_Q_MIN + (RESONANCE_Q_MAX - RESONANCE_Q_MIN) * resonance;
    let (low_pass, high_pass) = (
        read(value, FEEDBACK_LOW_PASS),
        read(value, FEEDBACK_HIGH_PASS),
    );
    response(|hz| {
        svf_db(SvfKind::LowPass, low_pass, 1.0 / q, hz)
            + svf_db(SvfKind::HighPass, high_pass, 1.0 / q, hz)
    })
}

pub(in crate::builtin) fn layout() -> LayoutSpec {
    LayoutSpec::new(LayoutWidth::Medium).tab(
        "Main",
        vec![
            SectionSpec::new("Echoes")
                .row([taps(taps_picture), meters(MeterSet::LEVELS)])
                .params(["Time", "Sync", "Ping-pong", "Stereo offset"]),
            SectionSpec::new("Feedback")
                .prefix("Feedback ")
                .row([response_graph(tone_picture)])
                .params([
                    "Feedback",
                    "Feedback low-pass",
                    "Feedback high-pass",
                    "Feedback resonance",
                ]),
            SectionSpec::new("Character").params(["Diffusion", "Smear", "Drive"]),
            SectionSpec::new("Modulation")
                .prefix("Mod ")
                .params(["Mod rate", "Mod depth"]),
            SectionSpec::new("Output").params(["Ducking", "Mix"]),
        ],
    )
}
