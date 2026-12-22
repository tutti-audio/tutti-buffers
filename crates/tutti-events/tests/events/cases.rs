//! The event family: the checks of `Events::new` and `push`, the cuts of `split_at` and
//! `segments`, `stamped`, `place_from`, and the fixed capacity of `EventBuf`.

use assert_no_alloc::assert_no_alloc;
use tutti_events::{EventBuf, Events, EventsError, Placement, PushError, Timed};
use tutti_units::{Frame, Samples};

fn at<T>(offset: usize, value: T) -> Timed<T> {
    Timed {
        offset: Samples::new(offset),
        value,
    }
}

fn offsets<T>(events: Events<'_, T>) -> Vec<usize> {
    events.iter().map(|e| e.offset.get()).collect()
}

fn values<T: Copy>(events: Events<'_, T>) -> Vec<T> {
    events.iter().map(|e| *e.value).collect()
}

const BLOCK: Samples = Samples::new(8);

#[test]
fn new_accepts_equal_offsets_and_an_empty_slice() {
    let items = [at(0, 'a'), at(3, 'b'), at(3, 'c'), at(7, 'd')];
    let events = Events::new(&items, BLOCK).unwrap();
    assert_eq!(values(events), ['a', 'b', 'c', 'd']);
    assert_eq!(offsets(events), [0, 3, 3, 7]);
    let none = Events::<char>::new(&[], BLOCK).unwrap();
    assert!(none.is_empty());
    assert_eq!(none.frames(), BLOCK);
}

#[test]
fn new_names_the_first_unsorted_index() {
    let items = [at(1, ()), at(5, ()), at(4, ()), at(2, ())];
    assert_eq!(
        Events::new(&items, BLOCK).unwrap_err(),
        EventsError::Unsorted { index: 2 }
    );
}

#[test]
fn new_names_the_first_index_at_or_past_the_end() {
    let items = [at(1, ()), at(8, ()), at(9, ())];
    assert_eq!(
        Events::new(&items, BLOCK).unwrap_err(),
        EventsError::OutOfBlock { index: 1 }
    );
    // Offset `frames - 1` is the last frame and is accepted.
    assert!(Events::new(&[at(7, ())], BLOCK).is_ok());
    // No frame is inside a block of no frames.
    assert_eq!(
        Events::new(&[at(0, ())], Samples::ZERO).unwrap_err(),
        EventsError::OutOfBlock { index: 0 }
    );
}

#[test]
fn new_checks_the_bounds_of_an_index_before_its_order() {
    let items = [at(9, ()), at(1, ())];
    assert_eq!(
        Events::new(&items, BLOCK).unwrap_err(),
        EventsError::OutOfBlock { index: 0 }
    );
    let items = [at(5, ()), at(9, ())];
    assert_eq!(
        Events::new(&items, BLOCK).unwrap_err(),
        EventsError::OutOfBlock { index: 1 }
    );
}

#[test]
fn split_at_the_start_leaves_everything_in_the_second_half() {
    let items = [at(0, 'a'), at(5, 'b')];
    let events = Events::new(&items, BLOCK).unwrap();
    let (head, tail) = events.split_at(Samples::ZERO);
    assert!(head.is_empty());
    assert_eq!(head.frames(), Samples::ZERO);
    assert_eq!(tail, events);
    assert_eq!(offsets(tail), [0, 5]);
}

#[test]
fn split_at_the_middle_rebases_the_second_half() {
    let items = [at(1, 'a'), at(3, 'b'), at(4, 'c'), at(7, 'd')];
    let events = Events::new(&items, BLOCK).unwrap();
    let (head, tail) = events.split_at(Samples::new(4));
    assert_eq!(values(head), ['a', 'b']);
    assert_eq!(offsets(head), [1, 3]);
    assert_eq!(head.frames(), Samples::new(4));
    assert_eq!(values(tail), ['c', 'd']);
    assert_eq!(offsets(tail), [0, 3]);
    assert_eq!(tail.frames(), Samples::new(4));
}

#[test]
fn split_at_the_end_leaves_everything_in_the_first_half() {
    let items = [at(0, 'a'), at(7, 'b')];
    let events = Events::new(&items, BLOCK).unwrap();
    let (head, tail) = events.split_at(BLOCK);
    assert_eq!(head, events);
    assert!(tail.is_empty());
    assert_eq!(tail.frames(), Samples::ZERO);
}

#[test]
fn split_at_equal_offsets_keeps_them_together_in_the_second_half() {
    let items = [at(2, 'a'), at(4, 'b'), at(4, 'c'), at(4, 'd'), at(6, 'e')];
    let events = Events::new(&items, BLOCK).unwrap();
    let (head, tail) = events.split_at(Samples::new(4));
    assert_eq!(values(head), ['a']);
    assert_eq!(values(tail), ['b', 'c', 'd', 'e']);
    assert_eq!(offsets(tail), [0, 0, 0, 2]);
}

#[test]
fn a_split_of_a_split_counts_from_the_new_start() {
    let items = [at(1, 'a'), at(5, 'b'), at(6, 'c')];
    let (_, tail) = Events::new(&items, BLOCK)
        .unwrap()
        .split_at(Samples::new(4));
    let (head, tail) = tail.split_at(Samples::new(2));
    assert_eq!(offsets(head), [1]);
    assert_eq!(values(tail), ['c']);
    assert_eq!(offsets(tail), [0]);
    assert_eq!(tail.frames(), Samples::new(2));
}

#[test]
#[should_panic(expected = "split at 9 is past the 8 frames")]
fn split_at_past_the_end_panics() {
    let _ = Events::<()>::new(&[], BLOCK)
        .unwrap()
        .split_at(Samples::new(9));
}

fn segments_of(items: &[Timed<char>], frames: usize) -> Vec<(std::ops::Range<usize>, Vec<char>)> {
    Events::new(items, Samples::new(frames))
        .unwrap()
        .segments()
        .map(|(range, here)| (range, values(here)))
        .collect()
}

#[test]
fn runs_without_events_is_the_whole_block() {
    assert_eq!(segments_of(&[], 8), [(0..8, vec![])]);
}

#[test]
fn runs_of_no_frames_is_empty() {
    assert_eq!(segments_of(&[], 0), []);
}

#[test]
fn runs_with_an_event_at_zero_starts_with_it() {
    assert_eq!(
        segments_of(&[at(0, 'a'), at(5, 'b')], 8),
        [(0..5, vec!['a']), (5..8, vec!['b'])]
    );
}

#[test]
fn runs_with_no_event_at_zero_start_with_an_empty_run() {
    assert_eq!(
        segments_of(&[at(3, 'a'), at(6, 'b')], 8),
        [(0..3, vec![]), (3..6, vec!['a']), (6..8, vec!['b'])]
    );
}

#[test]
fn runs_gather_events_at_one_offset_in_order() {
    assert_eq!(
        segments_of(&[at(2, 'a'), at(2, 'b'), at(2, 'c'), at(5, 'd')], 8),
        [
            (0..2, vec![]),
            (2..5, vec!['a', 'b', 'c']),
            (5..8, vec!['d'])
        ]
    );
}

#[test]
fn an_event_on_the_last_frame_gets_a_run_of_one_frame() {
    assert_eq!(
        segments_of(&[at(7, 'a')], 8),
        [(0..7, vec![]), (7..8, vec!['a'])]
    );
}

#[test]
fn the_runs_tile_the_block_and_see_every_event_once() {
    let items = [
        at(0, 'a'),
        at(0, 'b'),
        at(1, 'c'),
        at(4, 'd'),
        at(4, 'e'),
        at(7, 'f'),
    ];
    let events = Events::new(&items, BLOCK).unwrap();
    let mut next = 0;
    let mut seen = Vec::new();
    for (range, here) in events.segments() {
        assert_eq!(range.start, next, "a run starts where the last ended");
        assert!(!range.is_empty());
        assert_eq!(here.frames(), Samples::new(range.len()));
        assert!(
            offsets(here).iter().all(|&o| o == 0),
            "offsets count from the run"
        );
        seen.extend(values(here));
        next = range.end;
    }
    assert_eq!(next, 8);
    assert_eq!(seen, ['a', 'b', 'c', 'd', 'e', 'f']);
}

#[test]
fn the_runs_of_a_split_half_are_in_its_own_frames() {
    let items = [at(1, 'a'), at(5, 'b'), at(6, 'c')];
    let (_, tail) = Events::new(&items, BLOCK)
        .unwrap()
        .split_at(Samples::new(4));
    let segments: Vec<_> = tail.segments().map(|(r, here)| (r, values(here))).collect();
    assert_eq!(
        segments,
        [(0..1, vec![]), (1..2, vec!['b']), (2..4, vec!['c'])]
    );
}

#[test]
fn stamped_adds_the_offset_to_the_start_frame() {
    let items = [at(0, 'a'), at(5, 'b')];
    let events = Events::new(&items, BLOCK).unwrap();
    let stamped: Vec<_> = events.stamped(Frame::new(1_000)).collect();
    assert_eq!(
        stamped,
        [(Frame::new(1_000), &'a'), (Frame::new(1_005), &'b')]
    );
    // A split half counts from its own start, so the same frames come out.
    let (_, tail) = events.split_at(Samples::new(4));
    let stamped: Vec<_> = tail.stamped(Frame::new(1_004)).collect();
    assert_eq!(stamped, [(Frame::new(1_005), &'b')]);
}

#[test]
fn stamped_stops_at_the_last_frame_instead_of_wrapping() {
    let items = [at(5, ())];
    let events = Events::new(&items, BLOCK).unwrap();
    let (frame, ()) = events.stamped(Frame::new(u64::MAX - 2)).next().unwrap();
    assert_eq!(frame, Frame::new(u64::MAX));
}

#[test]
fn push_refuses_past_the_block_before_anything_else() {
    let mut buf = EventBuf::with_capacity(1);
    let mut out = buf.events_mut(BLOCK);
    out.push(at(5, 'a')).unwrap();
    // Past the block, out of order and without room at once: the block is named.
    let err = out.push(at(8, 'b')).unwrap_err();
    assert!(matches!(&err, PushError::PastBlock(item) if item.value == 'b'));
    assert_eq!(err.into_inner(), at(8, 'b'));
}

#[test]
fn push_refuses_out_of_order_before_full() {
    let mut buf = EventBuf::with_capacity(1);
    let mut out = buf.events_mut(BLOCK);
    out.push(at(5, 'a')).unwrap();
    // Out of order and without room at once: the order is named.
    assert_eq!(out.push(at(4, 'b')), Err(PushError::OutOfOrder(at(4, 'b'))));
}

#[test]
fn push_refuses_a_full_buffer_and_hands_the_item_back() {
    let mut buf = EventBuf::with_capacity(2);
    let mut out = buf.events_mut(BLOCK);
    out.push(at(1, String::from("a"))).unwrap();
    out.push(at(1, String::from("b"))).unwrap();
    assert_eq!(out.remaining(), 0);
    let refused = out.push(at(2, String::from("c")));
    assert_eq!(refused, Err(PushError::Full(at(2, String::from("c")))));
    assert_eq!(out.len(), 2);
}

#[test]
fn push_accepts_an_equal_offset_after_the_last_and_keeps_the_order() {
    let mut buf = EventBuf::with_capacity(3);
    let mut out = buf.events_mut(BLOCK);
    out.push(at(3, 'a')).unwrap();
    out.push(at(3, 'b')).unwrap();
    out.push(at(7, 'c')).unwrap();
    assert_eq!(values(out.as_events()), ['a', 'b', 'c']);
    assert_eq!(out.frames(), BLOCK);
}

#[test]
fn a_refused_push_changes_nothing() {
    let mut buf = EventBuf::with_capacity(4);
    let mut out = buf.events_mut(BLOCK);
    out.push(at(3, 'a')).unwrap();
    assert!(out.push(at(2, 'b')).is_err());
    assert!(out.push(at(9, 'c')).is_err());
    assert_eq!(out.remaining(), 3);
    assert_eq!(values(out.as_events()), ['a']);
}

#[test]
fn push_error_is_an_error_and_prints_without_the_payload_bounds() {
    struct Opaque;
    fn is_error<E: std::error::Error>(_: &E) {}
    let err = PushError::Full(at(0, Opaque));
    is_error(&err);
    assert_eq!(format!("{err:?}"), "Full(..)");
    assert_eq!(err.to_string(), "the event buffer is full");
    assert_eq!(
        PushError::PastBlock(at(0, Opaque)).to_string(),
        "the event is at or past the end of the block"
    );
    assert_eq!(
        PushError::OutOfOrder(at(0, Opaque)).to_string(),
        "the event is before the last event"
    );
}

#[test]
fn events_mut_appends_after_what_is_stored_and_keeps_the_order_rules() {
    let mut buf = EventBuf::with_capacity(4);
    buf.events_mut(BLOCK).push(at(4, 'a')).unwrap();
    let mut again = buf.events_mut(BLOCK);
    assert_eq!(again.len(), 1);
    assert_eq!(again.remaining(), 3);
    assert_eq!(
        again.push(at(3, 'b')),
        Err(PushError::OutOfOrder(at(3, 'b')))
    );
    again.push(at(4, 'c')).unwrap();
    again.push(at(6, 'd')).unwrap();
    assert_eq!(values(buf.events(BLOCK)), ['a', 'c', 'd']);
    assert_eq!(buf.len(), 3);
}

#[test]
#[should_panic(expected = "the stored events do not fit 4 frames")]
fn events_panics_if_a_stored_offset_is_past_the_block() {
    let mut buf = EventBuf::with_capacity(1);
    buf.events_mut(BLOCK).push(at(5, ())).unwrap();
    let _ = buf.events(Samples::new(4));
}

#[test]
#[should_panic(expected = "the stored events do not fit 4 frames")]
fn events_mut_panics_if_a_stored_offset_is_past_the_block() {
    let mut buf = EventBuf::with_capacity(1);
    buf.events_mut(BLOCK).push(at(5, ())).unwrap();
    let _ = buf.events_mut(Samples::new(4));
}

#[test]
fn the_capacity_never_changes_and_clear_keeps_it() {
    let mut buf = EventBuf::<u32>::with_capacity(3);
    assert_eq!((buf.capacity(), buf.len()), (3, 0));
    assert!(buf.is_empty());
    for round in 0..4 {
        {
            let mut out = buf.events_mut(BLOCK);
            for i in 0..3 {
                out.push(at(i, round)).unwrap();
            }
            assert!(matches!(out.push(at(5, round)), Err(PushError::Full(_))));
        }
        assert_eq!((buf.capacity(), buf.len()), (3, 3));
        buf.clear();
        assert_eq!((buf.capacity(), buf.len()), (3, 0));
    }
}

/// The address of the first stored value, to see whether the allocation moved.
fn first_address(buf: &EventBuf<u32>) -> *const u32 {
    let events = buf.events(BLOCK);
    core::ptr::from_ref(events.iter().next().unwrap().value)
}

#[test]
fn the_storage_is_never_reallocated() {
    let mut buf = EventBuf::<u32>::with_capacity(4);
    buf.events_mut(BLOCK).push(at(0, 0)).unwrap();
    let before = first_address(&buf);
    let mut out = buf.events_mut(BLOCK);
    for i in 1..8 {
        let _ = out.push(at(i, 0));
    }
    assert_eq!(out.len(), 4);
    assert_eq!(first_address(&buf), before);
}

#[test]
fn a_zero_capacity_buffer_refuses_every_push() {
    let mut buf = EventBuf::<()>::with_capacity(0);
    let mut out = buf.events_mut(BLOCK);
    assert_eq!(out.remaining(), 0);
    assert!(matches!(out.push(at(0, ())), Err(PushError::Full(_))));
}

fn queue(frames: &[(u64, char)]) -> std::iter::Peekable<std::vec::IntoIter<(Frame, char)>> {
    frames
        .iter()
        .map(|&(f, c)| (Frame::new(f), c))
        .collect::<Vec<_>>()
        .into_iter()
        .peekable()
}

#[test]
fn place_from_puts_an_event_before_the_start_at_offset_zero_as_late() {
    let mut buf = EventBuf::with_capacity(4);
    let mut out = buf.events_mut(Samples::new(100));
    let mut items = queue(&[(90, 'a'), (99, 'b')]);
    let placement = out.place_from(Frame::new(100), &mut items);
    assert_eq!(
        placement,
        Placement {
            placed: 2,
            late: 2,
            full: false
        }
    );
    assert_eq!(offsets(buf.events(Samples::new(100))), [0, 0]);
    assert_eq!(items.next(), None);
}

#[test]
fn place_from_puts_an_event_inside_at_its_offset() {
    let mut buf = EventBuf::with_capacity(4);
    let mut out = buf.events_mut(Samples::new(100));
    let mut items = queue(&[(100, 'a'), (137, 'b'), (199, 'c')]);
    let placement = out.place_from(Frame::new(100), &mut items);
    assert_eq!(
        placement,
        Placement {
            placed: 3,
            late: 0,
            full: false
        }
    );
    let events = buf.events(Samples::new(100));
    assert_eq!(offsets(events), [0, 37, 99]);
    assert_eq!(values(events), ['a', 'b', 'c']);
}

#[test]
fn place_from_leaves_the_event_at_the_end_in_the_iterator() {
    let mut buf = EventBuf::with_capacity(4);
    let mut out = buf.events_mut(Samples::new(100));
    let mut items = queue(&[(150, 'a'), (200, 'b'), (201, 'c')]);
    let placement = out.place_from(Frame::new(100), &mut items);
    assert_eq!(placement.placed, 1);
    assert!(!placement.full);
    // Frame 200 is the first frame of the next block.
    assert_eq!(items.next(), Some((Frame::new(200), 'b')));
    assert_eq!(items.next(), Some((Frame::new(201), 'c')));
}

#[test]
fn place_from_stops_at_an_event_past_the_end() {
    let mut buf = EventBuf::with_capacity(4);
    let mut out = buf.events_mut(Samples::new(10));
    let mut items = queue(&[(1_000, 'a')]);
    assert_eq!(
        out.place_from(Frame::new(0), &mut items),
        Placement::default()
    );
    assert_eq!(items.peek(), Some(&(Frame::new(1_000), 'a')));
    assert!(buf.is_empty());
}

#[test]
fn place_from_leaves_the_event_that_did_not_fit_in_the_iterator() {
    let mut buf = EventBuf::with_capacity(2);
    let mut out = buf.events_mut(Samples::new(100));
    let mut items = queue(&[(100, 'a'), (110, 'b'), (120, 'c'), (130, 'd'), (500, 'e')]);
    let placement = out.place_from(Frame::new(100), &mut items);
    assert_eq!(
        placement,
        Placement {
            placed: 2,
            late: 0,
            full: true
        }
    );
    assert_eq!(values(buf.events(Samples::new(100))), ['a', 'b']);
    // The event that found no room is the next one, then the rest, none lost.
    let rest: Vec<_> = items.collect();
    assert_eq!(
        rest,
        [
            (Frame::new(120), 'c'),
            (Frame::new(130), 'd'),
            (Frame::new(500), 'e')
        ]
    );
}

#[test]
fn place_from_does_not_report_a_refusal_for_an_event_of_a_later_block() {
    let mut buf = EventBuf::with_capacity(1);
    let mut out = buf.events_mut(Samples::new(100));
    let mut items = queue(&[(100, 'a'), (300, 'b')]);
    let placement = out.place_from(Frame::new(100), &mut items);
    assert_eq!((placement.placed, placement.full), (1, false));
}

#[test]
fn place_from_never_goes_back_before_an_event_already_stored() {
    let mut buf = EventBuf::with_capacity(4);
    buf.events_mut(Samples::new(100)).push(at(40, 'a')).unwrap();
    let mut out = buf.events_mut(Samples::new(100));
    let mut items = queue(&[(90, 'b'), (120, 'c'), (150, 'd')]);
    let placement = out.place_from(Frame::new(100), &mut items);
    // `b` is before the start; `c` is at 20, before the stored 40: both go at 40 and are late.
    assert_eq!(
        placement,
        Placement {
            placed: 3,
            late: 2,
            full: false
        }
    );
    let events = buf.events(Samples::new(100));
    assert_eq!(values(events), ['a', 'b', 'c', 'd']);
    assert_eq!(offsets(events), [40, 40, 40, 50]);
}

#[test]
fn place_from_stops_without_wrapping_at_the_last_frame() {
    let mut buf = EventBuf::with_capacity(2);
    let mut out = buf.events_mut(Samples::new(8));
    let mut items = queue(&[(u64::MAX - 1, 'a'), (u64::MAX, 'b')]);
    let placement = out.place_from(Frame::new(u64::MAX - 4), &mut items);
    assert_eq!(placement.placed, 1);
    assert_eq!(offsets(buf.events(Samples::new(8))), [3]);
    assert_eq!(items.next(), Some((Frame::new(u64::MAX), 'b')));
}

#[test]
fn the_views_and_the_writes_allocate_nothing() {
    let mut buf = EventBuf::<u32>::with_capacity(6);
    let frames = Samples::new(64);
    let mut items = (0..8u64)
        .map(|i| (Frame::new(10 + i * 8), i as u32))
        .collect::<Vec<_>>()
        .into_iter()
        .peekable();
    let mut total = 0u64;
    assert_no_alloc(|| {
        for _ in 0..10 {
            buf.clear();
            let mut out = buf.events_mut(frames);
            let _ = out.push(at(1, 1));
            let _ = out.push(at(0, 2)); // refused
            let _ = out.push(at(64, 3)); // refused
            let events = out.as_events();
            total += events.iter().count() as u64;
            let (head, tail) = events.split_at(Samples::new(32));
            total += (head.len() + tail.len()) as u64;
            total += events.segments().count() as u64;
            total += events.stamped(Frame::new(5)).count() as u64;
        }
        buf.clear();
        let mut out = buf.events_mut(frames);
        let placement = out.place_from(Frame::new(0), &mut items);
        total += placement.placed as u64;
    });
    // Per round: 1 event, a split into 1 + 0, 2 segments, 1 stamped, then 6 placed at the end.
    assert_eq!(total, 10 * (1 + 1 + 2 + 1) + 6);
    assert!(items.peek().is_some(), "the refused event is still queued");
}

#[test]
fn events_are_equal_by_frames_and_offsets_from_their_starts() {
    let a = [at(4, 'x'), at(6, 'y')];
    let b = [at(0, 'x'), at(2, 'y')];
    let (_, tail) = Events::new(&a, BLOCK).unwrap().split_at(Samples::new(4));
    assert_eq!(tail, Events::new(&b, Samples::new(4)).unwrap());
    assert_ne!(tail, Events::new(&b, Samples::new(5)).unwrap());
}

#[test]
fn a_clone_of_a_buffer_keeps_the_capacity() {
    let mut buf = EventBuf::with_capacity(5);
    buf.events_mut(BLOCK).push(at(1, 'a')).unwrap();
    let copy = buf.clone();
    assert_eq!(copy.capacity(), 5);
    assert_eq!(copy, buf);
}

#[test]
fn a_view_fits_exactly_when_the_last_offset_is_before_the_block() {
    let mut buf = EventBuf::with_capacity(3);
    let written = Samples::new(64);
    let mut out = buf.events_mut(written);
    out.push(at(2, 'a')).unwrap();
    out.push(at(40, 'b')).unwrap();
    // The last offset is 40: 41 frames is the shortest block that holds it.
    assert_eq!(buf.events(Samples::new(41)).len(), 2);
    assert_eq!(buf.events(written).len(), 2);
    assert_eq!(buf.events(Samples::new(1000)).len(), 2);
    assert_eq!(buf.events_mut(Samples::new(41)).len(), 2);
    let shorter = std::panic::catch_unwind(core::panic::AssertUnwindSafe(|| {
        let _ = buf.events(Samples::new(40));
    }));
    assert!(shorter.is_err());
}

#[test]
fn an_empty_buffer_fits_any_block() {
    let buf = EventBuf::<()>::with_capacity(1);
    assert_eq!(buf.events(Samples::ZERO).len(), 0);
}

#[test]
fn segments_report_a_bound_that_holds_the_count() {
    let items = [at(2, 'a'), at(2, 'b'), at(5, 'c')];
    let events = Events::new(&items, BLOCK).unwrap();
    let mut segments = events.segments();
    let mut seen = 0;
    loop {
        let (low, high) = segments.size_hint();
        let left = segments.clone().count();
        assert!(
            low <= left && left <= high.unwrap(),
            "{low} {left} {high:?}"
        );
        if segments.next().is_none() {
            break;
        }
        seen += 1;
    }
    assert_eq!(seen, 3);
    assert_eq!(segments.size_hint(), (0, Some(0)));
    let empty = Events::<()>::new(&[], Samples::ZERO).unwrap();
    assert_eq!(empty.segments().size_hint(), (0, Some(0)));
    // A one-frame block has one segment however many events share it.
    let one = [at(0, 'a'), at(0, 'b')];
    let one = Events::new(&one, Samples::new(1)).unwrap();
    assert_eq!(one.segments().size_hint(), (1, Some(1)));
}

#[test]
fn equal_events_hash_equal() {
    use std::collections::HashSet;
    let set: HashSet<_> = [at(3, 'a'), at(3, 'a'), at(4, 'a')].into_iter().collect();
    assert_eq!(set.len(), 2);
    let errors: HashSet<_> = [
        EventsError::Unsorted { index: 1 },
        EventsError::Unsorted { index: 1 },
        EventsError::OutOfBlock { index: 1 },
    ]
    .into_iter()
    .collect();
    assert_eq!(errors.len(), 2);
}

#[test]
fn views_and_buffers_of_equal_events_are_equal() {
    fn is_eq<T: Eq>(_: &T) {}
    let items = [at(1, 'a')];
    let events = Events::new(&items, BLOCK).unwrap();
    is_eq(&events);
    let mut buf = EventBuf::with_capacity(1);
    buf.events_mut(BLOCK).push(at(1, 'a')).unwrap();
    is_eq(&buf);
    assert_eq!(buf.events(BLOCK), events);
}

#[test]
fn zeroed_memory_is_a_zero_event_at_the_start_of_the_block() {
    let event: Timed<u32> = bytemuck::Zeroable::zeroed();
    assert_eq!(
        event,
        Timed {
            offset: Samples::ZERO,
            value: 0
        }
    );
}

#[cfg(feature = "serde")]
#[test]
fn a_timed_value_is_its_offset_and_its_value_on_the_wire() {
    let event = at(3, 'a');
    let json = r#"{"offset":3,"value":"a"}"#;
    assert_eq!(serde_json::to_string(&event).unwrap(), json);
    assert_eq!(serde_json::from_str::<Timed<char>>(json).unwrap(), event);
}
