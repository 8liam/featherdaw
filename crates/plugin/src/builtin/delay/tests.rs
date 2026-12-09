use super::config::*;
use super::delay::Delay;
use crate::param::ParamId;
use crate::processor::{Event, EventKind, ProcessBlock, ProcessSetup, Processor};

const RATE: u32 = 1_000;
const FRAMES: usize = 64;

fn delay() -> Delay {
    let mut delay = Delay::new();
    delay.set_param(ParamId(TIME), 10.0);
    delay.set_param(ParamId(FEEDBACK), 0.5);
    delay.set_param(ParamId(MIX), 0.5);
    delay.prepare(&ProcessSetup {
        sample_rate: RATE,
        max_block_frames: FRAMES,
    });
    delay
}

fn process(delay: &mut Delay, input: &[f32], events: &[Event]) -> Vec<f32> {
    let mut left = vec![0.0; input.len()];
    let mut right = vec![0.0; input.len()];
    let mut block = ProcessBlock {
        frames: input.len(),
        inputs: [input, input],
        outputs: [&mut left, &mut right],
        events,
        transport: Default::default(),
    };
    delay.process(&mut block);
    assert_eq!(left, right);
    left
}

#[test]
fn an_impulse_repeats_at_the_delay_time_with_feedback() {
    let mut delay = delay();
    let mut impulse = vec![0.0; FRAMES];
    impulse[0] = 1.0;
    let out = process(&mut delay, &impulse, &[]);
    // 10 ms at 1 kHz is 10 frames.
    assert_eq!(out[0], 0.5);
    assert_eq!(out[10], 0.5);
    assert_eq!(out[20], 0.25);
    assert!(out[1..10].iter().all(|sample| *sample == 0.0));
}

#[test]
fn zero_mix_passes_the_input() {
    let mut delay = delay();
    let input: Vec<f32> = (0..FRAMES).map(|frame| frame as f32).collect();
    let mix = Event {
        offset: 0,
        kind: EventKind::Param {
            id: ParamId(MIX),
            value: 0.0,
        },
    };
    assert_eq!(process(&mut delay, &input, &[mix]), input);
}

#[test]
fn an_unprepared_delay_passes_the_input() {
    let mut delay = Delay::new();
    let input = vec![0.25; FRAMES];
    assert_eq!(process(&mut delay, &input, &[]), input);
}
