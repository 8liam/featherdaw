use super::*;
use crate::config::MAX_EVENTS_PER_BLOCK;
use crate::param::ParamId;

fn param(offset: u32, value: f64) -> Event {
    Event {
        offset,
        kind: EventKind::Param {
            id: ParamId(0),
            value,
        },
    }
}

#[test]
fn events_sort_by_offset_and_keep_send_order() {
    let mut list = EventList::new();
    for event in [param(5, 0.0), param(1, 1.0), param(5, 2.0), param(0, 3.0)] {
        assert!(list.push(event));
    }
    let order: Vec<_> = list.as_slice().iter().map(|e| (e.offset, e.kind)).collect();
    assert_eq!(
        order,
        [
            (0, param(0, 3.0).kind),
            (1, param(1, 1.0).kind),
            (5, param(5, 0.0).kind),
            (5, param(5, 2.0).kind),
        ]
    );
}

#[test]
fn a_full_list_drops_without_growing() {
    let mut list = EventList::new();
    for index in 0..MAX_EVENTS_PER_BLOCK {
        assert!(list.push(param(index as u32, 0.0)));
    }
    let capacity = list.events.capacity();
    assert!(!list.push(param(0, 1.0)));
    assert_eq!(list.events.capacity(), capacity);
    assert_eq!(list.dropped(), 1);
    list.clear();
    assert!(list.is_empty());
}

#[test]
fn the_sample_position_follows_the_song_position() {
    let at = |position_beats: f64| TransportInfo {
        playing: true,
        tempo: 120.0,
        position_beats,
        beats_per_bar: 4,
    };
    // Two beats a second at 120 BPM.
    assert_eq!(at(4.0).position_samples(48_000), 96_000);
    assert_eq!(at(4.0).position_seconds(), 2.0);
    // A seek back, a loop wrap or a stop at the start.
    assert_eq!(at(0.0).position_samples(48_000), 0);
    assert_eq!(at(1.0).position_samples(44_100), 22_050);
    let no_tempo = TransportInfo {
        tempo: 0.0,
        ..at(8.0)
    };
    assert_eq!(no_tempo.position_samples(48_000), 0);
}

#[test]
fn a_late_signal_hears_an_earlier_position() {
    let transport = TransportInfo {
        playing: true,
        tempo: 120.0,
        position_beats: 0.0,
        beats_per_bar: 4,
    };
    // Half a second is one beat at 120 BPM.
    assert_eq!(transport.behind(24_000, 48_000).position_beats, -1.0);
    assert_eq!(transport.behind(0, 48_000), transport);
    let stopped = TransportInfo {
        playing: false,
        ..transport
    };
    assert_eq!(stopped.behind(24_000, 48_000), stopped);
}
