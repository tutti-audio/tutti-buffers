//! [`EventsMut`], the write view of a block's events, with its error and its report.

use crate::{Events, EventsError, Timed};
use core::error::Error;
use core::fmt;
use core::iter::Peekable;
use tutti_units::{Frame, Samples};

/// Why [`EventsMut::push`] refused an event. Every variant gives the event back.
///
/// It is an [`Error`] whatever `T` is, as `std::sync::mpsc::TrySendError` is.
///
/// # Examples
///
/// ```
/// use tutti_events::{EventBuf, PushError, Timed};
/// use tutti_units::Samples;
///
/// let mut buf = EventBuf::with_capacity(1);
/// let mut out = buf.events_mut(Samples::new(4));
/// let late = Timed::new(Samples::new(4), String::from("x")); // frames are 0..4
/// let Err(PushError::PastBlock(back)) = out.push(late) else { panic!() };
/// assert_eq!(back.value, "x");
/// ```
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum PushError<T> {
    /// There is no room left.
    Full(Timed<T>),
    /// The offset is at or past the end of the block.
    PastBlock(Timed<T>),
    /// The offset is smaller than the last event's.
    OutOfOrder(Timed<T>),
}

impl<T> PushError<T> {
    /// Returns the refused event.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_events::{EventBuf, Timed};
    /// use tutti_units::Samples;
    ///
    /// let mut buf = EventBuf::with_capacity(0);
    /// let error = buf.events_mut(Samples::new(8)).push(Timed::new(Samples::new(0), 'a')).unwrap_err();
    /// assert_eq!(error.into_inner().value, 'a');
    /// ```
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
/// # Examples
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
/// // `a` was due before the block, so it went in late. The buffer filled before `c`.
/// assert_eq!(placement, Placement { placed: 2, late: 1, full: true });
/// assert_eq!(items.next(), Some((Frame::new(104), 'c')));
/// ```
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Placement {
    /// The number of events written.
    pub placed: usize,
    /// How many of those were written later than their frame asked for.
    pub late: usize,
    /// `true` if there was no room for an event that was due in this block.
    ///
    /// That event is still the next item of the iterator.
    pub full: bool,
}

/// A view that writes a block's events into *slots*: a slice of room, plus a count of how much is
/// used.
///
/// It only appends, never allocates and never grows. Get one from
/// [`EventBuf::events_mut`](crate::EventBuf::events_mut), or call [`new`](Self::new) on slots of
/// your own.
///
/// # Examples
///
/// ```
/// use tutti_events::{EventBuf, Timed};
/// use tutti_units::Samples;
///
/// let mut buf = EventBuf::with_capacity(8);
/// let mut out = buf.events_mut(Samples::new(32));
/// out.push(Timed::new(Samples::new(4), 60u8))?; // middle C
/// assert_eq!((out.len(), out.remaining()), (1, 7));
/// # Ok::<(), tutti_events::PushError<u8>>(())
/// ```
///
/// # Editing what is stored
///
/// [`values_mut`](Self::values_mut) changes events but not their times, and
/// [`retain`](Self::retain) removes some. Neither can break the order.
///
/// The count belongs to the owner of the slots. So events stay when the view is dropped, and the
/// next view appends after them.
pub struct EventsMut<'a, T> {
    /// The slots; the first `*len` hold the stored events, sorted and inside the block.
    slots: &'a mut [Timed<T>],
    /// The count of stored events, kept by the owner of the slots.
    len: &'a mut usize,
    frames: Samples,
}

impl<'a, T> EventsMut<'a, T> {
    /// Creates a write view over `slots`, whose first `len` hold events already.
    ///
    /// A push writes `slots[len]` and adds one to `len`. The other slots may hold anything, and a
    /// push drops what it overwrites. The slots can be any slice, for example part of one large
    /// pool shared by many queues.
    ///
    /// # Errors
    ///
    /// Returns [`EventsError::PastSlots`] if `len` is more than the slots. Returns the errors of
    /// [`Events::new`] if the stored events are not sorted or not inside the block.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_events::{EventsMut, Timed};
    /// use tutti_units::Samples;
    ///
    /// let mut slots = [Timed::new(Samples::ZERO, 0u8); 4];
    /// let mut len = 0;
    /// let mut out = EventsMut::new(&mut slots, &mut len, Samples::new(16))?;
    /// out.push(Timed::new(Samples::new(2), 60)).unwrap();
    /// out.push(Timed::new(Samples::new(9), 64)).unwrap();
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
    /// Appends an event.
    ///
    /// It never allocates.
    ///
    /// # Errors
    ///
    /// The checks run in this order, so the error does not depend on how full the buffer is:
    ///
    /// 1. [`PushError::PastBlock`] if the offset is at or past [`frames`](Self::frames).
    /// 2. [`PushError::OutOfOrder`] if the offset is smaller than the last event's.
    /// 3. [`PushError::Full`] if there is no room.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_events::{EventBuf, PushError, Timed};
    /// use tutti_units::Samples;
    ///
    /// let at = |n| Timed::new(Samples::new(n), ());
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

    /// Returns how many more events fit.
    #[inline]
    #[must_use]
    pub fn remaining(&self) -> usize {
        self.slots.len() - *self.len
    }

    /// Returns the number of stored events, including those written through earlier views.
    #[inline]
    #[must_use]
    pub fn len(&self) -> usize {
        *self.len
    }

    /// Returns `true` if no event is stored.
    #[inline]
    #[must_use]
    pub fn is_empty(&self) -> bool {
        *self.len == 0
    }

    /// Returns the length of the block in frames.
    #[inline]
    #[must_use]
    pub fn frames(&self) -> Samples {
        self.frames
    }

    /// Returns a read view of the stored events.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_events::{EventBuf, Timed};
    /// use tutti_units::Samples;
    ///
    /// let mut buf = EventBuf::with_capacity(2);
    /// let mut out = buf.events_mut(Samples::new(8));
    /// out.push(Timed::new(Samples::new(3), 'a'))?;
    /// let events = out.as_events();
    /// assert_eq!((events.len(), events.frames()), (1, Samples::new(8)));
    /// # Ok::<(), tutti_events::PushError<char>>(())
    /// ```
    #[inline]
    #[must_use]
    pub fn as_events(&self) -> Events<'_, T> {
        Events::trusted(self.stored(), self.frames)
    }

    /// Returns the values of the stored events, to change in place. Their offsets cannot be
    /// changed.
    ///
    /// # Examples
    ///
    /// Transposing every note up an octave:
    ///
    /// ```
    /// use tutti_events::{EventBuf, Timed};
    /// use tutti_units::Samples;
    ///
    /// let mut buf = EventBuf::with_capacity(2);
    /// let mut events = buf.events_mut(Samples::new(8));
    /// events.push(Timed::new(Samples::new(1), 60u8))?;
    /// events.push(Timed::new(Samples::new(5), 64))?;
    /// events.values_mut().for_each(|note| *note += 12);
    /// let notes: Vec<_> = events.as_events().iter().map(|e| *e.value).collect();
    /// assert_eq!(notes, [72, 76]);
    /// # Ok::<(), tutti_events::PushError<u8>>(())
    /// ```
    pub fn values_mut(&mut self) -> impl Iterator<Item = &mut T> {
        self.slots[..*self.len]
            .iter_mut()
            .map(|item| &mut item.value)
    }

    /// Keeps only the events for which `keep` returns `true`, in their order.
    ///
    /// It never allocates. A removed event moves past the stored ones, where a later push
    /// overwrites it.
    ///
    /// # Examples
    ///
    /// Dropping the notes below middle C (note 60):
    ///
    /// ```
    /// use tutti_events::{EventBuf, Timed};
    /// use tutti_units::Samples;
    ///
    /// let mut buf = EventBuf::with_capacity(3);
    /// let mut events = buf.events_mut(Samples::new(8));
    /// for (offset, note) in [(0, 48u8), (2, 60), (6, 40)] {
    ///     events.push(Timed::new(Samples::new(offset), note))?;
    /// }
    /// events.retain(|e| e.value >= 60);
    /// assert_eq!(events.len(), 1);
    /// assert_eq!(events.as_events().iter().next().map(|e| *e.value), Some(60));
    /// # Ok::<(), tutti_events::PushError<u8>>(())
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

    /// Moves the events due in this block from a queue into the view.
    ///
    /// `items` gives events with their absolute frames, in order. `start` is the block's first
    /// frame. It never allocates.
    ///
    /// # Where each event goes
    ///
    /// - At or past the block's end: it stays in the iterator, and the call stops.
    /// - Before `start`, or before the last stored event: at the earliest open offset. It counts as
    ///   late.
    /// - Otherwise: at `frame - start`.
    ///
    /// If the view is full, the event also stays in the iterator and [`Placement::full`] is set. No
    /// event is dropped. It takes a [`Peekable`] so that it can look without consuming, as
    /// [`Peekable::next_if`] does.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_events::EventBuf;
    /// use tutti_units::{Frame, Samples};
    ///
    /// let queue = [(Frame::new(98), 'a'), (Frame::new(103), 'b'), (Frame::new(200), 'c')];
    /// let mut items = queue.into_iter().peekable();
    /// let mut buf = EventBuf::with_capacity(4);
    /// let mut out = buf.events_mut(Samples::new(100)); // frames 100..200
    /// let placement = out.place_from(Frame::new(100), &mut items);
    /// assert_eq!((placement.placed, placement.late, placement.full), (2, 1, false));
    /// assert_eq!(items.next(), Some((Frame::new(200), 'c'))); // for the next block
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
