//! Printing a track after its effects while recording.

use studio_core::{
    EngineCommand, EngineControl as _, MAX_MONITOR_ROUTES, MonitorInput, MonitorRoute, PrintCapture,
};

use super::fixture::{RATE, Rig, song, track};
use super::latency::{Latent, effect};
use super::processors::install;
use crate::monitor::{PrintReader, monitor_ring, print_ring};

/// Frames per render call and per input push.
const BLOCK: usize = 256;
/// Latency of the effect on the printed insert.
const DELAY: usize = 100;
/// Input frame that carries the marker.
const MARK: usize = 1_000;
const QUIET: f32 = 0.1;

/// Insert 1 hears the input through a latent effect, at half volume.
fn rig() -> (Rig, crate::monitor::MonitorFeeder, PrintReader) {
    let mut vocal = song(Vec::new());
    vocal.mixer = vec![track(0), track(0)];
    vocal.mixer[1].effects[0] = effect(10);
    vocal.mixer[1].volume = 0.5;
    let mut rig = Rig::new(vocal);
    install(&mut rig, 10, Latent::boxed(DELAY));
    let (feeder, ring) = monitor_ring(2, BLOCK * 64);
    rig.send(EngineCommand::SetMonitorInput(Some(MonitorInput(
        Box::new(ring),
    ))));
    let mut routes = [None; MAX_MONITOR_ROUTES];
    routes[0] = Some(MonitorRoute { track: 1, pair: 0 });
    rig.send(EngineCommand::SetMonitorRoutes(routes));
    let (sink, reader) = print_ring(RATE as usize * 2);
    rig.send(EngineCommand::SetPrintCapture(Some(PrintCapture {
        track: 1,
        sink: Box::new(sink),
    })));
    (rig, feeder, reader)
}

/// The left channel of input frames `from..from + BLOCK`, quiet with one
/// marker.
fn input(from: usize) -> Vec<f32> {
    (from..from + BLOCK)
        .flat_map(|frame| {
            let value = if frame == MARK { 1.0 } else { QUIET };
            [value, value]
        })
        .collect()
}

fn render(rig: &mut Rig, feeder: &mut crate::monitor::MonitorFeeder, from: usize) {
    feeder.push(&input(from));
    let mut block = vec![0.0; BLOCK * 2];
    rig.renderer.render(&mut block);
}

#[test]
fn a_printed_take_keeps_the_effects_and_drops_their_latency() {
    let (mut rig, mut feeder, mut reader) = rig();
    // Nothing is printed before recording.
    render(&mut rig, &mut feeder, 0);
    let mut printed = Vec::new();
    assert_eq!(reader.drain_into(&mut printed), 0);
    rig.send(EngineCommand::StartRecording {
        count_in_bars: 0,
        loop_song: false,
    });
    for block in 1..12 {
        render(&mut rig, &mut feeder, block * BLOCK);
    }
    reader.drain_into(&mut printed);
    let left: Vec<f32> = printed.iter().step_by(2).copied().collect();
    let mark = left.iter().position(|sample| *sample > 0.5);
    // Recording starts at engine frame BLOCK, where the bus holds input
    // frame BLOCK and the print input frame BLOCK - DELAY. The take drops
    // the track's effect latency, the master's latency (the same effect)
    // and the block the input waited in the ring, so the marker lands
    // where it was sung against the song the singer heard.
    let skip = DELAY + DELAY + BLOCK;
    assert_eq!(mark, Some(MARK + DELAY - BLOCK - skip), "{left:?}");
    // Before the fader: the half volume is not printed.
    assert!((left[0] - QUIET).abs() < 1e-6, "{}", left[0]);
    rig.send(EngineCommand::EndRecording);
    render(&mut rig, &mut feeder, 12 * BLOCK);
    printed.clear();
    assert_eq!(reader.drain_into(&mut printed), 0);
}

#[test]
fn a_replaced_capture_is_handed_back() {
    let (mut rig, mut feeder, _reader) = rig();
    render(&mut rig, &mut feeder, 0);
    rig.handle.collect_garbage();
    rig.send(EngineCommand::SetPrintCapture(None));
    render(&mut rig, &mut feeder, BLOCK);
    assert_eq!(rig.handle.collect_garbage(), 1);
}
