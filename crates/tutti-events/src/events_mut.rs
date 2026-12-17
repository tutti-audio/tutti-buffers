//! [`EventsMut`], the write view of a block's events, and the errors and counts of writing.

use crate::{EventBuf, Events, Timed};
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

/// A view for appending events to an [`EventBuf`] for one block.
///
/// It is append-only: it never allocates and never grows the buffer, and a push that would break
/// the order, pass the end of the block or exceed the capacity returns an error
/// ([`push`](Self::push)). The length lives in the buffer, so the events written stay there when
/// the view is dropped, and a second view of the same buffer appends after them. Get one from
/// [`EventBuf::events_mut`]. It is the counterpart of `PlanesMut` in `tutti-buffers`, which also
/// allows writing in place; this view does not.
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
    pub(crate) buf: &'a mut EventBuf<T>,
    pub(crate) frames: Samples,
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
            .buf
            .items
            .last()
            .is_some_and(|last| item.offset < last.offset)
        {
            return Err(PushError::OutOfOrder(item));
        }
        if self.remaining() == 0 {
            return Err(PushError::Full(item));
        }
        self.buf.items.push(item);
        Ok(())
    }

    /// The number of events that still fit in the buffer.
    #[inline]
    #[must_use]
    pub fn remaining(&self) -> usize {
        self.buf.capacity.saturating_sub(self.buf.items.len())
    }

    /// The number of events stored, those written earlier included.
    #[inline]
    #[must_use]
    pub fn len(&self) -> usize {
        self.buf.items.len()
    }

    /// Whether no event is stored.
    #[inline]
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.buf.items.is_empty()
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
        Events::trusted(&self.buf.items, self.frames)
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
                .buf
                .items
                .last()
                .map_or(Samples::ZERO, |last| last.offset);
            let offset = asked.max(floor);
            self.buf.items.push(Timed { offset, value });
            placement.placed += 1;
            if offset > asked || frame < start {
                placement.late += 1;
            }
        }
        placement
    }
}
