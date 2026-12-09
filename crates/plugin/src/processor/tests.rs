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
