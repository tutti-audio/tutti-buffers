//! [`Events`], the read view of a block's events, and the iterators over it.

use core::fmt;
use core::iter::FusedIterator;
use core::ops::Range;
use core::slice;
use tutti_units::{Frame, Samples};

/// An event and the frame of the block at which it takes effect.
///
/// # Examples
///
/// A note that starts 32 frames into its block:
///
/// ```
/// use tutti_events::Timed;
/// use tutti_units::Samples;
///
/// let on = Timed { offset: Samples::new(32), value: "note on" };
/// assert_eq!(on.offset.get(), 32);
/// ```
///
/// If `T` is [`Zeroable`](bytemuck::Zeroable), so is `Timed<T>`: memory of zeros reads as a zero `T`
/// at offset 0.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, bytemuck::Zeroable)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Timed<T> {
    /// Frames from the start of the block.
    pub offset: Samples,
    /// The event itself, such as a MIDI message.
    pub value: T,
}

impl<T> Timed<T> {
    /// Creates an event at `offset` frames into the block.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_events::Timed;
    /// use tutti_units::Samples;
    ///
    /// let on = Timed::new(Samples::new(32), "note on");
    /// assert_eq!(on, Timed { offset: Samples::new(32), value: "note on" });
    /// ```
    #[inline]
    #[must_use]
    pub const fn new(offset: Samples, value: T) -> Self {
        Self { offset, value }
    }
}

/// The error from viewing a slice as a block's events.
///
/// [`Events::new`] and [`EventsMut::new`](crate::EventsMut::new) return it. Events are checked in
/// slice order, each against the end of the block first and then against the one before it.
///
/// # Examples
///
/// ```
/// use tutti_events::{Events, EventsError, Timed};
/// use tutti_units::Samples;
///
/// let at = |n| Timed::new(Samples::new(n), ());
/// let block = Samples::new(8);
/// assert_eq!(
///     Events::new(&[at(4), at(2)], block).unwrap_err(),
///     EventsError::Unsorted { index: 1 }
/// );
/// assert_eq!(
///     Events::new(&[at(4), at(8)], block).unwrap_err(),
///     EventsError::OutOfBlock { index: 1 }
/// );
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, thiserror::Error)]
pub enum EventsError {
    /// An event's offset is smaller than the one before it.
    #[error("event {index} has a smaller offset than the event before it")]
    Unsorted {
        /// The position of the event in the slice.
        index: usize,
    },
    /// An event's offset is at or past the end of the block.
    #[error("event {index} is at or past the end of the block")]
    OutOfBlock {
        /// The position of the event in the slice.
        index: usize,
    },
    /// The stored count is larger than the number of slots. Only
    /// [`EventsMut::new`](crate::EventsMut::new) returns this.
    #[error("{len} events are stored in {slots} slots")]
    PastSlots {
        /// The count of stored events.
        len: usize,
        /// The number of slots.
        slots: usize,
    },
}

/// A read-only view of one block's events, in time order.
///
/// It borrows a slice, allocates nothing and is `Copy`. [`new`](Self::new) checks that the events
/// are sorted and inside the block. To write events, use [`EventsMut`](crate::EventsMut); to own
/// them, [`EventBuf`](crate::EventBuf).
///
/// # Examples
///
/// Two events in a block of 8 frames:
///
/// ```
/// use tutti_events::{Events, Timed};
/// use tutti_units::Samples;
///
/// let items = [Timed::new(Samples::new(0), 'a'), Timed::new(Samples::new(3), 'b')];
/// let events = Events::new(&items, Samples::new(8))?;
/// assert_eq!((events.len(), events.frames()), (2, Samples::new(8)));
/// let values: Vec<char> = events.iter().map(|e| *e.value).collect();
/// assert_eq!(values, ['a', 'b']);
/// # Ok::<(), tutti_events::EventsError>(())
/// ```
///
/// # Offsets are relative to the view
///
/// A view counts offsets from its own start. So a part cut with [`split_at`](Self::split_at) or
/// [`segments`](Self::segments) reads as a small block of its own, without copying.
pub struct Events<'a, T> {
    /// Sorted by offset; every offset is in `base..base + frames`.
    items: &'a [Timed<T>],
    /// What the stored offsets are counted from: the view's start within the original block.
    base: Samples,
    frames: Samples,
}

impl<T> Clone for Events<'_, T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> Copy for Events<'_, T> {}

impl<T> Default for Events<'_, T> {
    /// A view of no events over no frames.
    fn default() -> Self {
        Self {
            items: &[],
            base: Samples::ZERO,
            frames: Samples::ZERO,
        }
    }
}

impl<T: fmt::Debug> fmt::Debug for Events<'_, T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Events")
            .field("frames", &self.frames)
            .field("events", &DebugList(*self))
            .finish()
    }
}

/// The events of a view as a list.
struct DebugList<'a, T>(Events<'a, T>);

impl<T: fmt::Debug> fmt::Debug for DebugList<'_, T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_list().entries(self.0.iter()).finish()
    }
}

impl<T: PartialEq> PartialEq for Events<'_, T> {
    /// Two views are equal if they cover the same frames and hold equal events at the same
    /// offsets from their starts.
    fn eq(&self, other: &Self) -> bool {
        self.frames == other.frames && self.iter().eq(other.iter())
    }
}

impl<T: Eq> Eq for Events<'_, T> {}

impl<'a, T> Events<'a, T> {
    /// Views `items` as the events of a block of `frames` frames.
    ///
    /// It checks every event, so it takes time in proportion to their number.
    ///
    /// # Errors
    ///
    /// The first event that is wrong, in slice order, gives the error:
    ///
    /// - [`EventsError::OutOfBlock`] if its offset is at or past `frames`;
    /// - otherwise [`EventsError::Unsorted`] if its offset is smaller than the one before it.
    ///
    /// # Examples
    ///
    /// Equal offsets are allowed, going backwards is not:
    ///
    /// ```
    /// use tutti_events::{Events, EventsError, Timed};
    /// use tutti_units::Samples;
    ///
    /// let at = |n| Timed::new(Samples::new(n), 'x');
    /// let block = Samples::new(8);
    /// assert_eq!(Events::new(&[at(1), at(1), at(7)], block)?.len(), 3);
    /// assert_eq!(
    ///     Events::new(&[at(5), at(2)], block).unwrap_err(),
    ///     EventsError::Unsorted { index: 1 }
    /// );
    /// # Ok::<(), EventsError>(())
    /// ```
    pub fn new(items: &'a [Timed<T>], frames: Samples) -> Result<Self, EventsError> {
        let mut previous = Samples::ZERO;
        for (index, item) in items.iter().enumerate() {
            if item.offset >= frames {
                return Err(EventsError::OutOfBlock { index });
            }
            if item.offset < previous {
                return Err(EventsError::Unsorted { index });
            }
            previous = item.offset;
        }
        Ok(Self {
            items,
            base: Samples::ZERO,
            frames,
        })
    }

    /// A view of items the caller keeps sorted and inside `frames`; the full check runs in debug
    /// builds only.
    pub(crate) fn trusted(items: &'a [Timed<T>], frames: Samples) -> Self {
        debug_assert!(Self::new(items, frames).is_ok());
        Self {
            items,
            base: Samples::ZERO,
            frames,
        }
    }

    /// Returns the length of the block in frames. Every event is before it.
    #[inline]
    #[must_use]
    pub fn frames(&self) -> Samples {
        self.frames
    }

    /// Returns the number of events, not the length of the block.
    #[inline]
    #[must_use]
    pub fn len(&self) -> usize {
        self.items.len()
    }

    /// Returns `true` if there are no events.
    #[inline]
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// Returns an iterator over the events in order.
    ///
    /// Each item has the offset from the start of this view and a reference to the value.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_events::{Events, Timed};
    /// use tutti_units::Samples;
    ///
    /// let items = [Timed::new(Samples::new(2), 7)];
    /// let events = Events::new(&items, Samples::new(4))?;
    /// let first = events.iter().next().unwrap();
    /// assert_eq!((first.offset, *first.value), (Samples::new(2), 7));
    /// # Ok::<(), tutti_events::EventsError>(())
    /// ```
    #[inline]
    pub fn iter(&self) -> EventIter<'a, T> {
        EventIter {
            items: self.items.iter(),
            base: self.base,
        }
    }

    /// Returns the events with their absolute [`Frame`], for a view that starts at frame `start`.
    ///
    /// The frame is `start` plus the offset. It stops at the largest frame rather than wrap around.
    ///
    /// # Examples
    ///
    /// A block that starts two seconds into playback, at 48 kHz:
    ///
    /// ```
    /// use tutti_events::{Events, Timed};
    /// use tutti_units::{Frame, Samples};
    ///
    /// let items = [Timed::new(Samples::new(5), 'x')];
    /// let events = Events::new(&items, Samples::new(8))?;
    /// let (frame, value) = events.stamped(Frame::new(96_000)).next().unwrap();
    /// assert_eq!((frame, *value), (Frame::new(96_005), 'x'));
    /// # Ok::<(), tutti_events::EventsError>(())
    /// ```
    #[inline]
    pub fn stamped(&self, start: Frame) -> Stamped<'a, T> {
        Stamped {
            events: self.iter(),
            start,
        }
    }

    /// Splits the view at frame `at`, into the events before it and those from it on.
    ///
    /// The first view is `at` frames long. The second counts its offsets from `at`.
    ///
    /// # Panics
    ///
    /// Panics if `at` is past [`frames`](Self::frames).
    ///
    /// # Examples
    ///
    /// An event exactly at the split point lands in the second part, at offset 0:
    ///
    /// ```
    /// use tutti_events::{Events, Timed};
    /// use tutti_units::Samples;
    ///
    /// let at = |n, value| Timed::new(Samples::new(n), value);
    /// let items = [at(1, 'a'), at(4, 'b'), at(6, 'c')];
    /// let events = Events::new(&items, Samples::new(8))?;
    /// let (head, tail) = events.split_at(Samples::new(4));
    /// assert_eq!((head.len(), head.frames()), (1, Samples::new(4)));
    /// let offsets: Vec<usize> = tail.iter().map(|e| e.offset.get()).collect();
    /// assert_eq!(offsets, [0, 2]);
    /// # Ok::<(), tutti_events::EventsError>(())
    /// ```
    #[must_use]
    #[track_caller]
    pub fn split_at(&self, at: Samples) -> (Self, Self) {
        assert!(
            at <= self.frames,
            "split at {at} is past the {} frames",
            self.frames
        );
        let cut = self.base + at;
        let mid = self.items.partition_point(|item| item.offset < cut);
        let (head, tail) = self.items.split_at(mid);
        (
            Self {
                items: head,
                base: self.base,
                frames: at,
            },
            Self {
                items: tail,
                base: cut,
                frames: self.frames.saturating_sub(at),
            },
        )
    }

    /// Cuts the block at every event, giving the pieces to render one after another.
    ///
    /// Each item is a range of frames and the events at its first frame. Apply those events, then render
    /// the range, and every event takes effect on its own frame.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_events::{Events, Timed};
    /// use tutti_units::Samples;
    ///
    /// let at = |n, value| Timed::new(Samples::new(n), value);
    /// let items = [at(2, 'a'), at(2, 'b'), at(5, 'c')];
    /// let events = Events::new(&items, Samples::new(8))?;
    /// let pieces: Vec<_> = events.segments().map(|(range, here)| (range, here.len())).collect();
    /// // Nothing happens in 0..2; two events start 2..5; one starts 5..8.
    /// assert_eq!(pieces, [(0..2, 0), (2..5, 2), (5..8, 1)]);
    /// # Ok::<(), tutti_events::EventsError>(())
    /// ```
    ///
    /// A block of no frames has no pieces:
    ///
    /// ```
    /// # use tutti_events::Events;
    /// assert_eq!(Events::<char>::default().segments().count(), 0);
    /// ```
    ///
    /// # Details
    ///
    /// The ranges cover the block without gaps, and the first starts at frame 0. They are `usize`
    /// indices, so you can slice the block's audio with them. Inside each piece's view, the events are at
    /// offset 0.
    #[inline]
    #[must_use]
    pub fn segments(&self) -> Segments<'a, T> {
        Segments {
            items: self.items,
            base: self.base,
            at: 0,
            frames: self.frames.get(),
        }
    }
}

impl<'a, T> IntoIterator for Events<'a, T> {
    type Item = Timed<&'a T>;
    type IntoIter = EventIter<'a, T>;

    fn into_iter(self) -> EventIter<'a, T> {
        self.iter()
    }
}

impl<'a, T> IntoIterator for &Events<'a, T> {
    type Item = Timed<&'a T>;
    type IntoIter = EventIter<'a, T>;

    fn into_iter(self) -> EventIter<'a, T> {
        self.iter()
    }
}

/// An iterator over the events of a view, returned by [`Events::iter`].
///
/// It can run from either end and knows its length.
///
/// # Examples
///
/// ```
/// use tutti_events::{EventIter, Events, Timed};
/// use tutti_units::Samples;
///
/// let items = [Timed::new(Samples::new(0), 1), Timed::new(Samples::new(1), 2)];
/// let mut events: EventIter<'_, i32> = Events::new(&items, Samples::new(2))?.iter();
/// assert_eq!(events.next_back().map(|e| *e.value), Some(2));
/// assert_eq!(events.len(), 1);
/// # Ok::<(), tutti_events::EventsError>(())
/// ```
pub struct EventIter<'a, T> {
    items: slice::Iter<'a, Timed<T>>,
    base: Samples,
}

impl<T> Clone for EventIter<'_, T> {
    fn clone(&self) -> Self {
        Self {
            items: self.items.clone(),
            base: self.base,
        }
    }
}

impl<T> fmt::Debug for EventIter<'_, T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("EventIter")
            .field("remaining", &self.items.len())
            .finish()
    }
}

impl<'a, T> EventIter<'a, T> {
    fn rebase(&self, item: &'a Timed<T>) -> Timed<&'a T> {
        Timed {
            offset: item.offset.saturating_sub(self.base),
            value: &item.value,
        }
    }
}

impl<'a, T> Iterator for EventIter<'a, T> {
    type Item = Timed<&'a T>;

    #[inline]
    fn next(&mut self) -> Option<Timed<&'a T>> {
        let item = self.items.next()?;
        Some(self.rebase(item))
    }

    #[inline]
    fn size_hint(&self) -> (usize, Option<usize>) {
        self.items.size_hint()
    }
}

impl<T> DoubleEndedIterator for EventIter<'_, T> {
    #[inline]
    fn next_back(&mut self) -> Option<Self::Item> {
        let item = self.items.next_back()?;
        Some(self.rebase(item))
    }
}

impl<T> ExactSizeIterator for EventIter<'_, T> {}

impl<T> FusedIterator for EventIter<'_, T> {}

/// The iterator returned by [`Events::stamped`]: each event with its absolute frame.
///
/// # Examples
///
/// ```
/// use tutti_events::{Events, Stamped, Timed};
/// use tutti_units::{Frame, Samples};
///
/// let items = [Timed::new(Samples::new(1), 'a')];
/// let mut stamped: Stamped<'_, char> =
///     Events::new(&items, Samples::new(2))?.stamped(Frame::new(10));
/// assert_eq!(stamped.next(), Some((Frame::new(11), &'a')));
/// # Ok::<(), tutti_events::EventsError>(())
/// ```
pub struct Stamped<'a, T> {
    events: EventIter<'a, T>,
    start: Frame,
}

impl<T> Clone for Stamped<'_, T> {
    fn clone(&self) -> Self {
        Self {
            events: self.events.clone(),
            start: self.start,
        }
    }
}

impl<T> fmt::Debug for Stamped<'_, T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Stamped")
            .field("start", &self.start)
            .field("remaining", &self.events.len())
            .finish()
    }
}

impl<'a, T> Iterator for Stamped<'a, T> {
    type Item = (Frame, &'a T);

    #[inline]
    fn next(&mut self) -> Option<(Frame, &'a T)> {
        let event = self.events.next()?;
        Some((self.start + event.offset, event.value))
    }

    #[inline]
    fn size_hint(&self) -> (usize, Option<usize>) {
        self.events.size_hint()
    }
}

impl<T> DoubleEndedIterator for Stamped<'_, T> {
    #[inline]
    fn next_back(&mut self) -> Option<Self::Item> {
        let event = self.events.next_back()?;
        Some((self.start + event.offset, event.value))
    }
}

impl<T> ExactSizeIterator for Stamped<'_, T> {}

impl<T> FusedIterator for Stamped<'_, T> {}

/// The iterator returned by [`Events::segments`].
///
/// It allocates nothing. Its [`size_hint`] is only a bound, because counting the distinct offsets
/// would mean reading all the events.
///
/// [`size_hint`]: Iterator::size_hint
///
/// # Examples
///
/// ```
/// use tutti_events::{Events, Segments, Timed};
/// use tutti_units::Samples;
///
/// let items = [Timed::new(Samples::new(4), 'a')];
/// let mut pieces: Segments<'_, char> = Events::new(&items, Samples::new(8))?.segments();
/// assert_eq!(pieces.next().map(|(range, _)| range), Some(0..4));
/// assert_eq!(pieces.next().map(|(range, _)| range), Some(4..8));
/// assert!(pieces.next().is_none());
/// # Ok::<(), tutti_events::EventsError>(())
/// ```
pub struct Segments<'a, T> {
    /// The events not yet yielded.
    items: &'a [Timed<T>],
    base: Samples,
    /// The first frame of the next segment, from the view's start.
    at: usize,
    frames: usize,
}

impl<T> Clone for Segments<'_, T> {
    fn clone(&self) -> Self {
        Self { ..*self }
    }
}

impl<T> fmt::Debug for Segments<'_, T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Segments")
            .field("at", &self.at)
            .field("frames", &self.frames)
            .finish_non_exhaustive()
    }
}

impl<'a, T> Iterator for Segments<'a, T> {
    type Item = (Range<usize>, Events<'a, T>);

    fn next(&mut self) -> Option<Self::Item> {
        if self.at >= self.frames {
            return None;
        }
        let start = self.base + Samples::new(self.at);
        // The events before `at` went out with earlier segments, so the ones not after it are the
        // ones at it.
        let here = self.items.partition_point(|item| item.offset <= start);
        let (now, rest) = self.items.split_at(here);
        let end = rest.first().map_or(self.frames, |item| {
            item.offset.saturating_sub(self.base).get().min(self.frames)
        });
        let range = self.at..end;
        self.items = rest;
        self.at = end;
        Some((
            range.clone(),
            Events {
                items: now,
                base: start,
                frames: Samples::new(range.len()),
            },
        ))
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        let left = self.frames.saturating_sub(self.at);
        if left == 0 {
            return (0, Some(0));
        }
        // At least one segment remains. Each starts at a distinct frame, and a new one starts
        // only at an event or at the very first frame.
        (1, Some(left.min(self.items.len().saturating_add(1))))
    }
}

impl<T> FusedIterator for Segments<'_, T> {}
