//! `EventsMut` over borrowed slots, and the two in-place edits `values_mut` and `retain`. Each case
//! pins the events by hand; where an `EventBuf` runs the same sequence, the owned and the borrowed
//! slots are checked to agree with those figures.

use assert_no_alloc::assert_no_alloc;
use tutti_events::{EventBuf, EventsError, EventsMut, Placement, PushError, Timed};
use tutti_units::{Frame, Samples};

fn at<T>(offset: usize, value: T) -> Timed<T> {
    Timed {
        offset: Samples::new(offset),
        value,
    }
}

/// `n` slots holding a value no test writes, so a slot a test did not fill shows it.
fn slots(n: usize) -> Vec<Timed<i32>> {
    vec![at(0, -1); n]
}

fn pairs(out: &EventsMut<'_, i32>) -> Vec<(usize, i32)> {
    out.as_events()
        .iter()
        .map(|e| (e.offset.get(), *e.value))
        .collect()
}

/// The refusal a push gives, by name, so the two stores compare without `T: Debug`.
fn refusal(result: Result<(), PushError<i32>>) -> &'static str {
    match result {
        Ok(()) => "ok",
        Err(PushError::Full(_)) => "full",
        Err(PushError::PastBlock(_)) => "past block",
        Err(PushError::OutOfOrder(_)) => "out of order",
    }
}

#[test]
fn a_push_into_slots_answers_as_a_push_into_a_buffer() {
    let pushes = [
        at(3, 1),
        at(3, 2),
        at(1, 3),
        at(8, 4),
        at(7, 5),
        at(7, 6),
        at(7, 7),
    ];
    let mut buf = EventBuf::with_capacity(4);
    let mut owned = buf.events_mut(Samples::new(8));
    let mut store = slots(4);
    let mut len = 0;
    let mut borrowed = EventsMut::new(&mut store, &mut len, Samples::new(8)).unwrap();
    for item in pushes {
        assert_eq!(refusal(borrowed.push(item)), refusal(owned.push(item)));
        assert_eq!(borrowed.remaining(), owned.remaining());
    }
    assert_eq!(pairs(&borrowed), pairs(&owned));
    assert_eq!(pairs(&borrowed), [(3, 1), (3, 2), (7, 5), (7, 6)]);
}

#[test]
fn the_count_stays_beside_the_slots_and_a_second_view_appends_after_it() {
    let mut store = slots(4);
    let mut len = 0;
    EventsMut::new(&mut store, &mut len, Samples::new(8))
        .unwrap()
        .push(at(2, 10))
        .unwrap();
    assert_eq!(len, 1);
    let mut again = EventsMut::new(&mut store, &mut len, Samples::new(8)).unwrap();
    assert!(matches!(
        again.push(at(1, 11)),
        Err(PushError::OutOfOrder(_))
    ));
    again.push(at(5, 12)).unwrap();
    assert_eq!(pairs(&again), [(2, 10), (5, 12)]);
    assert_eq!(len, 2);
    // The slots past the count are untouched.
    assert_eq!((store[2].value, store[3].value), (-1, -1));
}

#[test]
fn a_count_past_the_slots_is_refused_by_name() {
    let mut store = slots(2);
    let mut len = 3;
    assert_eq!(
        EventsMut::new(&mut store, &mut len, Samples::new(8)).err(),
        Some(EventsError::PastSlots { len: 3, slots: 2 })
    );
}

#[test]
fn stored_events_out_of_order_or_past_the_block_are_refused() {
    let mut store = vec![at(4, 0), at(2, 0), at(0, 0)];
    let mut len = 2;
    assert_eq!(
        EventsMut::new(&mut store, &mut len, Samples::new(8)).err(),
        Some(EventsError::Unsorted { index: 1 })
    );
    let mut store = vec![at(1, 0), at(8, 0)];
    let mut len = 2;
    assert_eq!(
        EventsMut::new(&mut store, &mut len, Samples::new(8)).err(),
        Some(EventsError::OutOfBlock { index: 1 })
    );
    // Only the stored events are checked: a stale slot past the count may hold anything.
    let mut len = 1;
    assert!(EventsMut::new(&mut store, &mut len, Samples::new(8)).is_ok());
}

#[test]
fn zero_slots_take_nothing() {
    let mut store: Vec<Timed<i32>> = Vec::new();
    let mut len = 0;
    let mut out = EventsMut::new(&mut store, &mut len, Samples::new(8)).unwrap();
    assert!(matches!(out.push(at(0, 1)), Err(PushError::Full(_))));
    assert!(out.is_empty());
}

#[test]
fn place_from_fills_slots_as_it_fills_a_buffer() {
    let queue = [(98, 1), (103, 2), (103, 3), (150, 4), (250, 5)];
    let mut owned_queue = queue
        .map(|(f, v)| (Frame::new(f), v))
        .into_iter()
        .peekable();
    let mut slot_queue = owned_queue.clone();
    let mut buf = EventBuf::with_capacity(3);
    let mut owned = buf.events_mut(Samples::new(100));
    let owned_placement = owned.place_from(Frame::new(100), &mut owned_queue);
    let mut store = slots(3);
    let mut len = 0;
    let mut borrowed = EventsMut::new(&mut store, &mut len, Samples::new(100)).unwrap();
    let placement = borrowed.place_from(Frame::new(100), &mut slot_queue);
    assert_eq!(placement, owned_placement);
    assert_eq!(
        placement,
        Placement {
            placed: 3,
            late: 1,
            full: true
        }
    );
    assert_eq!(pairs(&borrowed), pairs(&owned));
    assert_eq!(slot_queue.next(), Some((Frame::new(150), 4)));
}

#[test]
fn values_mut_changes_every_value_and_no_offset_in_both_stores() {
    let mut buf = EventBuf::with_capacity(3);
    let mut owned = buf.events_mut(Samples::new(8));
    let mut store = slots(3);
    let mut len = 0;
    let mut borrowed = EventsMut::new(&mut store, &mut len, Samples::new(8)).unwrap();
    for item in [at(0, 1), at(4, 2), at(4, 3)] {
        owned.push(item).unwrap();
        borrowed.push(item).unwrap();
    }
    owned.values_mut().for_each(|v| *v *= 10);
    borrowed.values_mut().for_each(|v| *v *= 10);
    assert_eq!(pairs(&owned), [(0, 10), (4, 20), (4, 30)]);
    assert_eq!(pairs(&borrowed), pairs(&owned));
}

#[test]
fn retain_keeps_the_order_of_the_kept_events_in_both_stores_and_later_pushes_follow_them() {
    let mut buf = EventBuf::with_capacity(5);
    let mut owned = buf.events_mut(Samples::new(16));
    let mut store = slots(5);
    let mut len = 0;
    let mut borrowed = EventsMut::new(&mut store, &mut len, Samples::new(16)).unwrap();
    for item in [at(1, 1), at(2, 2), at(2, 3), at(5, 4), at(9, 5)] {
        owned.push(item).unwrap();
        borrowed.push(item).unwrap();
    }
    owned.retain(|e| e.value % 2 == 1);
    borrowed.retain(|e| e.value % 2 == 1);
    assert_eq!(pairs(&owned), [(1, 1), (2, 3), (9, 5)]);
    assert_eq!(pairs(&borrowed), pairs(&owned));
    assert_eq!(borrowed.remaining(), 2);
    // The order rule applies against the last kept event.
    assert!(matches!(
        borrowed.push(at(8, 6)),
        Err(PushError::OutOfOrder(_))
    ));
    borrowed.push(at(12, 7)).unwrap();
    assert_eq!(pairs(&borrowed), [(1, 1), (2, 3), (9, 5), (12, 7)]);
    assert_eq!(len, 4);
}

#[test]
fn retain_of_nothing_and_of_everything() {
    let mut store = slots(3);
    let mut len = 0;
    let mut out = EventsMut::new(&mut store, &mut len, Samples::new(8)).unwrap();
    for item in [at(0, 1), at(3, 2)] {
        out.push(item).unwrap();
    }
    out.retain(|_| true);
    assert_eq!(pairs(&out), [(0, 1), (3, 2)]);
    out.retain(|_| false);
    assert!(out.is_empty());
    assert_eq!(out.remaining(), 3);
}

#[test]
fn the_slot_paths_allocate_nothing() {
    let mut store = slots(8);
    let mut len = 0;
    let mut queue = [(Frame::new(3), 4), (Frame::new(6), 5)]
        .into_iter()
        .peekable();
    assert_no_alloc(|| {
        let mut out = EventsMut::new(&mut store, &mut len, Samples::new(8)).unwrap();
        out.push(at(1, 1)).unwrap();
        out.push(at(2, 2)).unwrap();
        out.place_from(Frame::ZERO, &mut queue);
        out.values_mut().for_each(|v| *v += 1);
        out.retain(|e| e.value != 3);
        assert_eq!(out.len(), 3);
    });
}
