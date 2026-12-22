//! The road not taken: a bank of recursive sine oscillators, kept to check
//! the inverse FFT against and to measure it by. Eight partials run side by
//! side, each a rotating phasor with a ramped level.

use crate::config::CHANNELS;

use super::maths::{cosine, sine};
use super::spectrum::Partials;

/// Partials computed together.
pub(super) const LANES: usize = 8;

fn lanes(values: &[f32]) -> [f32; LANES] {
    std::array::from_fn(|lane| values.get(lane).copied().unwrap_or(0.0))
}

/// Adds one hop of `partials`, ramping from the levels `from` to their own.
/// Phases are those at the start of the hop. `lanes` holds a row of running
/// sums per frame, added up once every partial is in.
pub(super) fn add(
    partials: &Partials<'_>,
    from: &[f32],
    gains: [f32; CHANNELS],
    sums: &mut [[f32; LANES]],
    [left, right]: [&mut [f32]; CHANNELS],
) {
    sums.fill([0.0; LANES]);
    let frames = left.len() as f32;
    for start in (0..partials.step.len()).step_by(LANES) {
        let step = lanes(&partials.step[start..]);
        let phase = lanes(&partials.phase[start..]);
        let to = lanes(&partials.amp[start..]);
        let mut amp = lanes(&from[start..]);
        let (cos, sin) = (step.map(cosine), step.map(sine));
        let (mut re, mut im) = (phase.map(cosine), phase.map(sine));
        let ramp: [f32; LANES] = std::array::from_fn(|lane| (to[lane] - amp[lane]) / frames);
        for row in sums.iter_mut() {
            for lane in 0..LANES {
                row[lane] += re[lane] * amp[lane];
                amp[lane] += ramp[lane];
                let next = re[lane] * cos[lane] - im[lane] * sin[lane];
                im[lane] = re[lane] * sin[lane] + im[lane] * cos[lane];
                re[lane] = next;
            }
        }
    }
    for ((row, left), right) in sums.iter().zip(left).zip(right) {
        let sum: f32 = row.iter().sum();
        *left += sum * gains[0];
        *right += sum * gains[1];
    }
}
