use studio_core::{ChannelParam, EngineCommand, MixerParam, PreviewRequest};
use studio_utils::gain::linear_to_db;

use super::fixture::{LEVEL, RATE, Rig, channel, dc, first_sound, note, song, track};
use crate::voice::pool::declick_frames;

const SETTLED: usize = 2_000;

#[track_caller]
fn assert_sides(actual: (f32, f32), expected: (f32, f32)) {
    let close = (actual.0 - expected.0).abs() < 1e-5 && (actual.1 - expected.1).abs() < 1e-5;
    assert!(close, "{actual:?} is not {expected:?}");
}

/// Two channels on inserts 1 and 2, both holding a note.
fn two_inserts() -> studio_core::RenderSong {
    let mut two = song(vec![note(0, 300, 0), note(0, 300, 1)]);
    two.channels.push(channel(2));
    two.channels[1].pan = 1.0;
    two.channels[0].pan = -1.0;
    two
}

/// Left carries insert 1 and right carries insert 2.
fn sides(rig: &mut Rig) -> (f32, f32) {
    let out = rig.stereo(SETTLED);
    (out[out.len() - 2], out[out.len() - 1])
}

#[test]
fn center_pan_is_minus_three_db() {
    let mut rig = Rig::playing(song(vec![note(0, 300, 0)]));
    let out = rig.stereo(SETTLED);
    for side in [out[SETTLED], out[SETTLED + 1]] {
        assert!((linear_to_db(side / LEVEL) + 3.0103).abs() < 0.1, "{side}");
    }
}

#[test]
fn note_pan_adds_to_channel_pan() {
    let mut panned = song(vec![note(0, 300, 0)]);
    panned.channels[0].pan = 0.5;
    panned.patterns[0].notes[0].pan = 0.5;
    let (left, right) = sides(&mut Rig::playing(panned));
    assert!(left.abs() < 1e-6);
    assert!((right - LEVEL).abs() < 1e-4);
}

#[test]
fn mute_silences_one_insert() {
    let mut rig = Rig::playing(two_inserts());
    assert_sides(sides(&mut rig), (LEVEL, LEVEL));
    rig.send(EngineCommand::SetMixerParam {
        track: 1,
        param: MixerParam::Mute,
        value: 1.0,
    });
    assert_sides(sides(&mut rig), (0.0, LEVEL));
}

#[test]
fn solo_silences_the_others() {
    let mut rig = Rig::playing(two_inserts());
    rig.send(EngineCommand::SetMixerParam {
        track: 2,
        param: MixerParam::Solo,
        value: 1.0,
    });
    assert_sides(sides(&mut rig), (0.0, LEVEL));
    rig.send(EngineCommand::SetMixerParam {
        track: 2,
        param: MixerParam::Solo,
        value: 0.0,
    });
    assert_sides(sides(&mut rig), (LEVEL, LEVEL));
}

#[test]
fn solo_keeps_a_feeding_track() {
    let mut chained = two_inserts();
    chained.mixer = vec![track(0), track(2), track(0)];
    chained.mixer[2].solo = true;
    let (left, right) = sides(&mut Rig::playing(chained));
    assert_sides((left, right), (LEVEL, LEVEL));
}

#[test]
fn volume_changes_ramp() {
    let mut rig = Rig::playing(song(vec![note(0, 300, 0)]));
    let before = rig.left(SETTLED)[SETTLED - 1];
    rig.send(EngineCommand::SetMixerParam {
        track: 0,
        param: MixerParam::Volume,
        value: 0.0,
    });
    let out = rig.left(SETTLED);
    // 10 ms at 48 kHz.
    assert!((out[239] - before / 2.0).abs() < 0.01);
    assert_eq!(out[480], 0.0);
}

#[test]
fn channel_params_apply_live() {
    let mut rig = Rig::playing(song(vec![note(0, 300, 0)]));
    rig.left(SETTLED);
    rig.send(EngineCommand::SetChannelParam {
        channel: 0,
        param: ChannelParam::Mute,
        value: 1.0,
    });
    assert_eq!(rig.left(SETTLED)[SETTLED - 1], 0.0);
}

#[test]
fn meters_and_activity_rise_and_fall() {
    let mut rig = Rig::playing(song(vec![note(0, 24, 0)]));
    rig.left(1_000);
    let state = rig.state();
    assert!(state.meters[1].left > 0.3 && state.meters[0].right > 0.3);
    assert_eq!(state.meters[2].left, 0.0);
    assert!(state.channel_activity[0] > 0.3);
    rig.send(EngineCommand::Stop);
    rig.left(RATE as usize * 3);
    let state = rig.state();
    assert_eq!(state.meters[0].left, 0.0);
    assert_eq!(state.channel_activity[0], 0.0);
}

#[test]
fn rms_follows_the_output_and_loudness_ignores_dc() {
    let mut rig = Rig::playing(song(vec![note(0, 96, 0)]));
    rig.left(RATE as usize / 2);
    let state = rig.state();
    // The DC test signal: RMS climbs towards its level under the peak,
    // while K-weighting's high pass leaves no loudness.
    assert!(state.rms[1].left > 0.3 && state.rms[1].left <= state.meters[1].left);
    assert_eq!(state.rms[2].left, 0.0);
    assert_eq!(state.loudness, None);
    rig.send(EngineCommand::Stop);
    rig.left(RATE as usize * 3);
    let state = rig.state();
    // About 43 dB down after 3 s with the 300 ms time constant.
    assert!(state.rms[0].left < 0.01, "{}", state.rms[0].left);
    assert_eq!(state.loudness, None);
}

#[test]
fn note_on_and_off_audition_while_stopped() {
    let mut rig = Rig::new(song(Vec::new()));
    rig.send(EngineCommand::NoteOn {
        channel: 0,
        key: 60,
        velocity: 1.0,
    });
    assert!(rig.left(256)[0] > 0.1);
    rig.send(EngineCommand::NoteOff {
        channel: 0,
        key: 60,
    });
    assert_eq!(
        first_sound(&rig.left(256)[declick_frames(RATE) as usize..]),
        None
    );
}

#[test]
fn panic_silences_within_the_declick() {
    let mut rig = Rig::playing(song(vec![note(0, 300, 0)]));
    rig.send(EngineCommand::Preview(PreviewRequest {
        buffer: dc(RATE as usize),
        max_frames: None,
    }));
    rig.left(1_000);
    rig.send(EngineCommand::Panic);
    let out = rig.left(1_000);
    assert!(out[0] > 0.0, "the fade starts from the signal");
    assert_eq!(first_sound(&out[declick_frames(RATE) as usize..]), None);
}

#[test]
fn a_preview_stops_at_its_limit_or_on_request() {
    let mut rig = Rig::new(song(Vec::new()));
    let preview = |max_frames| {
        EngineCommand::Preview(PreviewRequest {
            buffer: dc(RATE as usize),
            max_frames,
        })
    };
    rig.send(preview(Some(1_000)));
    let out = rig.left(2_000);
    assert!((out[999] - LEVEL).abs() < 1e-5);
    assert_eq!(
        first_sound(&out[1_000 + declick_frames(RATE) as usize..]),
        None
    );

    rig.send(preview(None));
    rig.left(1_000);
    rig.send(EngineCommand::StopPreview);
    assert_eq!(first_sound(&rig.left(1_000)[200..]), None);
}

/// Insert 1 holds a hard-left note and sends to insert 2, a bus whose
/// output is scaled by `bus_volume` so its share of the sum is known.
fn sent_to_bus(level: f32) -> studio_core::RenderSong {
    let mut sent = song(vec![note(0, 300, 0)]);
    sent.channels[0].pan = -1.0;
    sent.mixer[1].sends[0] = Some(studio_core::RenderSend {
        to: 2,
        level,
        sidechain: false,
    });
    sent
}

#[test]
fn a_send_adds_a_post_fader_copy() {
    let mut rig = Rig::playing(sent_to_bus(0.5));
    // Direct route plus half of it through the bus.
    assert_sides(sides(&mut rig), (LEVEL * 1.5, 0.0));
    rig.send(EngineCommand::SetMixerParam {
        track: 1,
        param: MixerParam::Volume,
        value: 0.5,
    });
    assert_sides(sides(&mut rig), (LEVEL * 0.75, 0.0));
    rig.send(EngineCommand::SetMixerSendLevel {
        track: 1,
        to: 2,
        level: 1.0,
    });
    assert_sides(sides(&mut rig), (LEVEL, 0.0));
    rig.send(EngineCommand::SetMixerParam {
        track: 2,
        param: MixerParam::Mute,
        value: 1.0,
    });
    assert_sides(sides(&mut rig), (LEVEL * 0.5, 0.0));
}

#[test]
fn muting_the_source_silences_its_sends() {
    let mut rig = Rig::playing(sent_to_bus(1.0));
    rig.send(EngineCommand::SetMixerParam {
        track: 1,
        param: MixerParam::Mute,
        value: 1.0,
    });
    assert_sides(sides(&mut rig), (0.0, 0.0));
}

#[test]
fn soloing_a_send_bus_keeps_its_source() {
    let mut sent = sent_to_bus(1.0);
    sent.mixer[2].solo = true;
    assert_sides(sides(&mut Rig::playing(sent)), (LEVEL * 2.0, 0.0));
}
