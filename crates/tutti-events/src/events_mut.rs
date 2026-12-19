//! [`EventsMut`], the write view of a block's events, and the errors and counts of writing.

use crate::{Events, EventsError, Timed};
use core::error::Error;
use core::fmt;
use core::iter::Peekable;
use tutti_units::{Frame, Samples};

/// Why [`EventsMut::push`] refused an event; each variant hands the event back.
///
/// Like `std::sync::mpsc::TrySendError`, the error needs no `Debug` or `Display` of `T` to be
/// an [`Error`].
///
/// ```
/// use tutti_events::{EventBuf, PushError, Timed};
/// use tutti_units::Samples;
///
/// let mut buf = EventBuf::with_capacity(1);
/// let mut out = buf.events_mut(Samples::new(4));
/// let late = Timed { offset: Samples::new(4), value: String::from("x") };
/// let Err(PushError::PastBlock(back)) = out.push(late) else { panic!() };
/// assert_eq!(back.value, "x");
/// ```
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum PushError<T> {
    /// The buffer has no capacity left.
    Full(Timed<T>),
    /// The offset is at or past the end of the block.
    PastBlock(Timed<T>),
    /// The offset is smaller than that of the last event.
    OutOfOrder(Timed<T>),
}

impl<T> PushError<T> {
    /// The event that was refused.
    #[must_use]
    pub fn into_inner(self) -> Timed<T> {
        match self {
            Self::Full(item) | Self::PastBlock(item) | Self::OutOfOrder(item) => item,
        }
    }
}

impl<T> fmt::Debug for PushError<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Full(_) => f.write_str("Full(..)"),
            Self::PastBlock(_) => f.write_str("PastBlock(..)"),
            Self::OutOfOrder(_) => f.write_str("OutOfOrder(..)"),
        }
    }
}

impl<T> fmt::Display for PushError<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Full(_) => "the event buffer is full",
            Self::PastBlock(_) => "the event is at or past the end of the block",
            Self::OutOfOrder(_) => "the event is before the last event",
        })
    }
}

impl<T> Error for PushError<T> {}

/// What [`EventsMut::place_from`] did.
///
/// ```
/// use tutti_events::{EventBuf, Placement};
/// use tutti_units::{Frame, Samples};
///
/// let queue = [(Frame::new(98), 'a'), (Frame::new(103), 'b'), (Frame::new(104), 'c')];
/// let mut items = queue.into_iter().peekable();
/// let mut buf = EventBuf::with_capacity(2);
/// let placement = buf
///     .events_mut(Samples::new(100))
///     .place_from(Frame::new(100), &mut items);
/// // `a` was due before the block, so it went in late; the buffer filled before `c`.
/// assert_eq!(placement, Placement { placed: 2, late: 1, full: true });
/// assert_eq!(items.next(), Some((Frame::new(104), 'c')));
/// ```
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Placement {
    /// The events written to the view.
    pub placed: usize,
    /// Of those, the events written at an offset later than their frame asks for.
    pub late: usize,
    /// `true` if placing stopped because the buffer ran out of capacity while an event for this
    /// block was still waiting. That event was not consumed: it is the next item of the iterator.
    pub full: bool,
}

/// A view for writing a block's events into slots: those of an [`EventBuf`](crate::EventBuf), or any others.
///
/// It is append-only: it never allocates and never grows the buffer, and a push that would break
/// the order, pass the end of the block or exceed the capacity returns an error
/// ([`push`](Self::push)). The count of stored events lives with the slots' owner, so the events
/// written stay when the view is dropped, and a second view of the same slots appends after them. Get one from
/// [`EventBuf::events_mut`](crate::EventBuf::events_mut), or from [`new`](Self::new) over slots the caller owns, such as a
/// range of a larger arena whose events count lives beside it. It is the counterpart of
/// `PlanesMut` in `tutti-buffers`.
///
/// Besides appending, it edits in place the events already stored, in the two ways that keep
/// them sorted: [`values_mut`](Self::values_mut) changes values and never offsets, and
/// [`retain`](Self::retain) removes events and keeps the order of the rest.
///
/// ```
/// use tutti_events::{EventBuf, Timed};
/// use tutti_units::Samples;
///
/// let mut buf = EventBuf::with_capacity(8);
/// let mut out = buf.events_mut(Samples::new(32));
/// out.push(Timed { offset: Samples::new(4), value: 60u8 }).unwrap();
/// assert_eq!(out.remaining(), 7);
/// assert_eq!(out.as_events().len(), 1);
/// ```
pub struct EventsMut<'a, T> {
    /// The slots; the first `*len` hold the stored events, sorted and inside the block.
    slots: &'a mut [Timed<T>],
    /// The count of stored events, kept by the owner of the slots.
    len: &'a mut usize,
    frames: Samples,
}

impl<'a, T> EventsMut<'a, T> {
    /// A write view over `slots`, of which the first `len` hold events already stored, for a
    /// block of `frames` frames. A push writes into `slots[len]` and adds one to `len`; the
    /// capacity is `slots.len()`. The slots after `len` hold any value: a push overwrites one,
    /// dropping what it held.
    ///
    /// The slots may belong to an [`EventBuf`](crate::EventBuf) or to anything else, such as a range of an arena
    /// that serves many values, with each value's count beside it. Nothing is allocated.
    ///
    /// # Errors
    ///
    /// [`EventsError::PastSlots`] if `len` is more than `slots.len()`, and the errors of
    /// [`Events::new`] if the stored events are not sorted or not inside the block.
    ///
    /// ```
    /// use tutti_events::{EventsMut, Timed};
    /// use tutti_units::Samples;
    ///
    /// // Four slots of an arena, and the count of events stored in them.
    /// let mut slots = [Timed { offset: Samples::ZERO, value: 0u8 }; 4];
    /// let mut len = 0;
    /// let mut out = EventsMut::new(&mut slots, &mut len, Samples::new(16))?;
    /// out.push(Timed { offset: Samples::new(2), value: 60 }).unwrap();
    /// out.push(Timed { offset: Samples::new(9), value: 64 }).unwrap();
    /// assert_eq!(out.remaining(), 2);
    /// assert_eq!(len, 2);
    /// assert_eq!(slots[1].value, 64);
    /// # Ok::<(), tutti_events::EventsError>(())
    /// ```
    pub fn new(
        slots: &'a mut [Timed<T>],
        len: &'a mut usize,
        frames: Samples,
    ) -> Result<Self, EventsError> {
        let Some(stored) = slots.get(..*len) else {
            return Err(EventsError::PastSlots {
                len: *len,
                slots: slots.len(),
            });
        };
        Events::new(stored, frames)?;
        Ok(Self { slots, len, frames })
    }

    /// A view of slots whose owner keeps the stored events sorted, inside `frames` and within the
    /// slots; the full check runs in debug builds only.
    pub(crate) fn trusted(slots: &'a mut [Timed<T>], len: &'a mut usize, frames: Samples) -> Self {
        debug_assert!(
            slots
                .get(..*len)
                .is_some_and(|stored| Events::new(stored, frames).is_ok())
        );
        Self { slots, len, frames }
    }
}

impl<T> EventsMut<'_, T> {
    /// The stored events.
    fn stored(&self) -> &[Timed<T>] {
        &self.slots[..*self.len]
    }

    /// Appends `item`; the caller has checked that there is room, order and block.
    fn append(&mut self, item: Timed<T>) {
        self.slots[*self.len] = item;
        *self.len += 1;
    }
}

impl<T: fmt::Debug> fmt::Debug for EventsMut<'_, T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("EventsMut")
            .field("frames", &self.frames)
            .field("remaining", &self.remaining())
            .finish_non_exhaustive()
    }
}

impl<T> EventsMut<'_, T> {
    /// Appends `item`, if it keeps the events sorted and inside the block and the buffer has
    /// capacity left.
    ///
    /// The checks run in this order, so the error does not depend on how full the buffer is: the
    /// offset at or past [`frames`](Self::frames) is [`PushError::PastBlock`]; an offset smaller
    /// than the last event's is [`PushError::OutOfOrder`] (an equal one is accepted and follows
    /// it); no capacity left is [`PushError::Full`]. This never allocates.
    ///
    /// # Errors
    ///
    /// The refusals above, each carrying `item` back.
    ///
    /// ```
    /// use tutti_events::{EventBuf, PushError, Timed};
    /// use tutti_units::Samples;
    ///
    /// let at = |n| Timed { offset: Samples::new(n), value: () };
    /// let mut buf = EventBuf::with_capacity(2);
    /// let mut out = buf.events_mut(Samples::new(8));
    /// out.push(at(5))?;
    /// out.push(at(5))?; // the same offset follows
    /// assert!(matches!(out.push(at(8)), Err(PushError::PastBlock(_))));
    /// assert!(matches!(out.push(at(2)), Err(PushError::OutOfOrder(_))));
    /// assert!(matches!(out.push(at(6)), Err(PushError::Full(_))));
    /// # Ok::<(), PushError<()>>(())
    /// ```
    pub fn push(&mut self, item: Timed<T>) -> Result<(), PushError<T>> {
        if item.offset >= self.frames {
            return Err(PushError::PastBlock(item));
        }
        if self
            .stored()
            .last()
            .is_some_and(|last| item.offset < last.offset)
        {
            return Err(PushError::OutOfOrder(item));
        }
        if self.remaining() == 0 {
            return Err(PushError::Full(item));
        }
        self.append(item);
        Ok(())
    }

    /// The number of events that still fit in the buffer.
    #[inline]
    #[must_use]
    pub fn remaining(&self) -> usize {
        self.slots.len() - *self.len
    }

    /// The number of events stored, those written earlier included.
    #[inline]
    #[must_use]
    pub fn len(&self) -> usize {
        *self.len
    }

    /// Whether no event is stored.
    #[inline]
    #[must_use]
    pub fn is_empty(&self) -> bool {
        *self.len == 0
    }

    /// The length of the block, in frames; every event is before it.
    #[inline]
    #[must_use]
    pub fn frames(&self) -> Samples {
        self.frames
    }

    /// A read view of what is stored.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_events::{EventBuf, Timed};
    /// use tutti_units::Samples;
    ///
    /// let mut buf = EventBuf::with_capacity(2);
    /// let mut out = buf.events_mut(Samples::new(8));
    /// out.push(Timed { offset: Samples::new(3), value: 'a' }).unwrap();
    /// let events = out.as_events();
    /// assert_eq!((events.len(), events.frames()), (1, Samples::new(8)));
    /// ```
    #[inline]
    #[must_use]
    pub fn as_events(&self) -> Events<'_, T> {
        Events::trusted(self.stored(), self.frames)
    }

    /// The values of the stored events, to change in place. Their offsets are not reachable, so
    /// the events stay sorted and inside the block.
    ///
    /// ```
    /// use tutti_events::{EventBuf, Timed};
    /// use tutti_units::Samples;
    ///
    /// // A transposer: every note up an octave, at the same offsets.
    /// let mut buf = EventBuf::with_capacity(2);
    /// let mut events = buf.events_mut(Samples::new(8));
    /// events.push(Timed { offset: Samples::new(1), value: 60u8 }).unwrap();
    /// events.push(Timed { offset: Samples::new(5), value: 64 }).unwrap();
    /// events.values_mut().for_each(|note| *note += 12);
    /// let notes: Vec<_> = events.as_events().iter().map(|e| *e.value).collect();
    /// assert_eq!(notes, [72, 76]);
    /// ```
    pub fn values_mut(&mut self) -> impl Iterator<Item = &mut T> {
        self.slots[..*self.len]
            .iter_mut()
            .map(|item| &mut item.value)
    }

    /// Keeps the stored events for which `keep` returns `true` and removes the others; the kept
    /// events keep their order. This never allocates.
    ///
    /// A removed event is moved past the stored events, where a later push overwrites it.
    ///
    /// ```
    /// use tutti_events::{EventBuf, Timed};
    /// use tutti_units::Samples;
    ///
    /// // A filter: drop the notes below middle C.
    /// let mut buf = EventBuf::with_capacity(3);
    /// let mut events = buf.events_mut(Samples::new(8));
    /// for (offset, note) in [(0, 48u8), (2, 60), (6, 40)] {
    ///     events.push(Timed { offset: Samples::new(offset), value: note }).unwrap();
    /// }
    /// events.retain(|e| e.value >= 60);
    /// assert_eq!(events.len(), 1);
    /// assert_eq!(events.as_events().iter().next().map(|e| *e.value), Some(60));
    /// ```
    pub fn retain(&mut self, mut keep: impl FnMut(&Timed<T>) -> bool) {
        let mut kept = 0;
        for index in 0..*self.len {
            if keep(&self.slots[index]) {
                self.slots.swap(kept, index);
                kept += 1;
            }
        }
        *self.len = kept;
    }

    /// Appends the events from `items` that fall in the block starting at frame `start`, and
    /// returns what it placed. This never allocates.
    ///
    /// `items` is in order of frame and is taken as a [`Peekable`] so that the first event that
    /// is not placed is not consumed (compare [`Peekable::next_if`]); it is left for the next
    /// block. For each event the frame decides the offset:
    ///
    /// - at or past the end of the block (`start` plus [`frames`](Self::frames)): it is left in
    ///   the iterator, unconsumed, and the call ends;
    /// - before `start`, or before the offset of the last stored event: it goes at the earliest
    ///   offset still open, which is that last offset or 0, and counts as late;
    /// - otherwise it goes at `frame - start`.
    ///
    /// An event that finds no capacity left is not consumed either: it stays at the front of the
    /// iterator, [`Placement::full`] is set and the call ends, so the caller still owns it and
    /// can place it in the next block. No event is dropped.
    ///
    /// ```
    /// use tutti_events::{EventBuf, Placement};
    /// use tutti_units::{Frame, Samples};
    ///
    /// let queue = [(Frame::new(98), 'a'), (Frame::new(103), 'b'), (Frame::new(200), 'c')];
    /// let mut items = queue.into_iter().peekable();
    /// let mut buf = EventBuf::with_capacity(4);
    /// let mut out = buf.events_mut(Samples::new(100));
    /// let placement = out.place_from(Frame::new(100), &mut items);
    /// assert_eq!((placement.placed, placement.late, placement.full), (2, 1, false));
    /// assert_eq!(items.next(), Some((Frame::new(200), 'c'))); // for a later block
    /// ```
    pub fn place_from<I>(&mut self, start: Frame, items: &mut Peekable<I>) -> Placement
    where
        I: Iterator<Item = (Frame, T)>,
    {
        let end = start + self.frames;
        let mut placement = Placement::default();
        while items.peek().is_some_and(|(frame, _)| *frame < end) {
            if self.remaining() == 0 {
                placement.full = true;
                break;
            }
            let Some((frame, value)) = items.next() else {
                break;
            };
            let asked = frame.checked_samples_since(start).unwrap_or(Samples::ZERO);
            // The last stored offset is below `frames`, and so is `asked`: the frame is below
            // the end, so neither the order nor the block can refuse the push.
            let floor = self
                .stored()
                .last()
                .map_or(Samples::ZERO, |last| last.offset);
            let offset = asked.max(floor);
            self.append(Timed { offset, value });
            placement.placed += 1;
            if offset > asked || frame < start {
                placement.late += 1;
            }
        }
        placement
    }
}
