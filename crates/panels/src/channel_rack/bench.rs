//! Rack render timing with plugin channels that carry saved state.
//!
//! Run with `cargo test -p studio-panels --release -- --ignored rack_render_bench --nocapture`.

use std::time::Instant;

use gpui::{Render as _, TestAppContext};
use studio_core::{Channel, ChannelId, ChannelKind, Edit, MixerTrackIndex, Rgb};
use studio_plugin::{ProcessorConfig, ProcessorId, ProcessorState, StateBlob};
use studio_state::AppState;

use super::ChannelRack;

const ROUNDS: u32 = 200;
const CHANNELS: [usize; 2] = [25, 50];
const BLOB_BYTES: [usize; 2] = [0, 512 * 1024];

fn plugin_channel(id: ChannelId, blob: usize) -> Channel {
    Channel {
        id,
        name: format!("Plugin {}", id.0),
        color: Rgb::default(),
        kind: ChannelKind::Instrument {
            processor: ProcessorConfig {
                processor: ProcessorId::new("bench.plugin"),
                state: ProcessorState {
                    params: Vec::new(),
                    blob: StateBlob(vec![7; blob]),
                    chain: None,
                },
                sandbox: None,
            },
        },
        volume: 0.8,
        pan: 0.0,
        muted: false,
        mixer_track: MixerTrackIndex(1),
        voice: Default::default(),
        icon: None,
        mute_locked: false,
        loop_steps: None,
        group: None,
    }
}

fn render_us(channels: usize, blob: usize) -> f64 {
    let mut cx = TestAppContext::single();
    cx.update(|cx| {
        gpui::init(cx);
        studio_ui::init(cx);
        studio_utils::paths::isolate_config_dir();
        AppState::init_demo(cx);
        let project = AppState::global(cx).project.clone();
        project.update(cx, |store, cx| {
            let start = store.project().channels.len();
            for index in start..channels {
                let channel = plugin_channel(store.allocate_channel_id(), blob);
                store.apply(Edit::AddChannel { channel, index }, cx).ok();
            }
        });
    });
    let (rack, cx) = cx.add_window_view(ChannelRack::new);
    cx.run_until_parked();
    cx.update(|window, cx| {
        rack.update(cx, |rack, cx| {
            drop(rack.render(window, cx));
            let start = Instant::now();
            for _ in 0..ROUNDS {
                drop(rack.render(window, cx));
            }
            start.elapsed().as_secs_f64() * 1e6 / f64::from(ROUNDS)
        })
    })
}

#[test]
#[ignore = "timing harness, run by hand"]
fn rack_render_bench() {
    for channels in CHANNELS {
        for blob in BLOB_BYTES {
            let us = render_us(channels, blob);
            println!("rack render: {channels} channels, {blob} byte blobs: {us:.1} us");
        }
    }
}

#[test]
fn row_channel_keeps_everything_but_processor_state() {
    let channel = plugin_channel(ChannelId(9), 16);
    let row = super::row_channel(&channel);
    assert_eq!(
        row,
        Channel {
            kind: ChannelKind::Instrument {
                processor: ProcessorConfig {
                    processor: ProcessorId::new("bench.plugin"),
                    state: ProcessorState::default(),
                    sandbox: None,
                },
            },
            ..channel.clone()
        }
    );
    let sampler = Channel {
        kind: ChannelKind::Sampler {
            sample: None,
            root_key: 48,
        },
        ..channel
    };
    assert_eq!(super::row_channel(&sampler), sampler);
}
