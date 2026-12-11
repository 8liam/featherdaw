use studio_core::{EngineCommand, EngineControl as _, MonitorInput, MonitorRoute, MonitorSource};

use super::*;
use crate::renderer::Renderer;

#[test]
fn the_ring_reads_back_what_was_pushed_and_skips_old_input() {
    let (mut feeder, mut ring) = monitor_ring(2, 8);
    assert_eq!(feeder.push(&[1.0, 2.0, 3.0, 4.0]), 4);
    assert_eq!(ring.available(), 4);
    ring.skip(2);
    let mut out = [0.0; 4];
    assert_eq!(ring.read(&mut out), 2);
    assert_eq!(&out[..2], &[3.0, 4.0]);
    // A full ring takes what fits.
    assert_eq!(feeder.push(&[0.5; 12]), 8);
}

fn render(renderer: &mut Renderer, frames: usize) -> Vec<f32> {
    let mut out = vec![0.0; frames * 2];
    renderer.render(&mut out);
    out
}

#[test]
fn monitored_input_reaches_the_output_through_its_track() {
    let (mut renderer, mut handle) = Renderer::new(48_000, 256);
    let (mut feeder, ring) = monitor_ring(4, 4096);
    handle
        .send(EngineCommand::SetMonitorInput(Some(MonitorInput(
            Box::new(ring),
        ))))
        .unwrap();
    let mut routes = [None; studio_core::MAX_MONITOR_ROUTES];
    // Inputs 3 and 4 into master. The empty song has no inserts, so the
    // route to insert 5 is ignored rather than sent to master.
    routes[0] = Some(MonitorRoute { track: 0, pair: 1 });
    routes[1] = Some(MonitorRoute { track: 5, pair: 0 });
    handle
        .send(EngineCommand::SetMonitorRoutes(routes))
        .unwrap();
    let frame = [0.0, 0.0, 0.25, 0.5];
    let input: Vec<f32> = frame.iter().copied().cycle().take(4 * 256).collect();
    feeder.push(&input);
    let out = render(&mut renderer, 256);
    let (left, right) = (out[out.len() - 2], out[out.len() - 1]);
    assert!(left > 0.2 && right > left, "{left} {right}");
    assert!((right - 2.0 * left).abs() < 1e-3, "{left} {right}");

    // Without routes the input is drained but not heard.
    handle
        .send(EngineCommand::SetMonitorRoutes(
            [None; studio_core::MAX_MONITOR_ROUTES],
        ))
        .unwrap();
    feeder.push(&input);
    let quiet = render(&mut renderer, 256);
    assert!(quiet.iter().all(|sample| *sample == 0.0));
}

#[test]
fn a_backed_up_input_is_trimmed_to_keep_latency_low() {
    let (mut renderer, mut handle) = Renderer::new(48_000, 256);
    let (mut feeder, ring) = monitor_ring(2, 48_000);
    feeder.push(&vec![0.1; 2 * 10_000]);
    handle
        .send(EngineCommand::SetMonitorInput(Some(MonitorInput(
            Box::new(ring),
        ))))
        .unwrap();
    render(&mut renderer, 256);
    // The old input is dropped, so the next block hears fresh input.
    feeder.push(&[0.9; 2 * 256]);
    let mut routes = [None; studio_core::MAX_MONITOR_ROUTES];
    routes[0] = Some(MonitorRoute { track: 0, pair: 0 });
    handle
        .send(EngineCommand::SetMonitorRoutes(routes))
        .unwrap();
    let out = render(&mut renderer, 256);
    assert!(out[out.len() - 1] > 0.5, "{}", out[out.len() - 1]);
}
