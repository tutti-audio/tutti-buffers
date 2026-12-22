//! [`Events`], the borrowed view of a block's timed events, and what walks it.

use core::fmt;
use core::iter::FusedIterator;
use core::ops::Range;
use core::slice;
use tutti_units::{Frame, Samples};

/// A value `T` that takes effect `offset` frames into a block.
///
/// ```
/// use tutti_events::Timed;
/// use tutti_units::Samples;
///
/// let on = Timed { offset: Samples::new(32), value: "note on" };
/// assert_eq!(on.offset.get(), 32);
/// ```
///
/// A `Timed<T>` is [`Zeroable`](bytemuck::Zeroable) when `T` is: memory of zeros reads as a `T` of
/// zeros at offset 0.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, bytemuck::Zeroable)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Timed<T> {
    /// The position of the event in the block, in frames from its start.
    pub offset: Samples,
    /// The event itself, such as a MIDI message.
    pub value: T,
}

impl<T> Timed<T> {
    /// `value` at `offset` frames into the block: the same as writing the struct, without
    /// naming the fields at each push.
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

/// The error from [`Events::new`]: the slice is not a block's events.
///
/// The events are checked in slice order, and for each one its offset is compared with the end
/// of the block before it is compared with the previous event's offset. The error names the
/// first event, in slice order, that fails either check.
///
/// ```
/// use tutti_events::{Events, EventsError, Timed};
/// use tutti_units::Samples;
///
/// let at = |n| Timed { offset: Samples::new(n), value: () };
/// assert_eq!(
///     Events::new(&[at(4), at(2)], Samples::new(8)).unwrap_err(),
///     EventsError::Unsorted { index: 1 }
/// );
/// assert_eq!(
///     Events::new(&[at(4), at(8)], Samples::new(8)).unwrap_err(),
///     EventsError::OutOfBlock { index: 1 }
/// );
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, thiserror::Error)]
pub enum EventsError {
    /// The event at this index has a smaller offset than the one before it.
    #[error("event {index} has a smaller offset than the event before it")]
    Unsorted {
        /// The index in the slice.
        index: usize,
    },
    /// The event at this index is at or past the end of the block.
    #[error("event {index} is at or past the end of the block")]
    OutOfBlock {
        /// The index in the slice.
        index: usize,
    },
    /// The count of stored events is more than the slots hold.
    #[error("{len} events are stored in {slots} slots")]
    PastSlots {
        /// The count of stored events.
        len: usize,
        /// The number of slots.
        slots: usize,
    },
}

/// A read-only view of a block's events, sorted by offset and all inside the block.
///
/// [`new`](Self::new) checks this when the view is made; the other methods rely on it. The view
/// borrows a slice, allocates nothing and is `Copy`, as `Planes` in `tutti-buffers` is for
/// planar audio. [`EventsMut`](crate::EventsMut) appends events and [`EventBuf`](crate::EventBuf)
/// owns them. Sorted means non-decreasing: events at one offset keep their order.
///
/// A view reports offsets from its own start, which is what lets [`split_at`](Self::split_at)
/// and [`segments`](Self::segments) cut it without copying: the second half of a split sees an
/// event that was at the split point at offset 0.
///
/// ```
/// use tutti_events::{Events, Timed};
/// use tutti_units::{Frame, Samples};
///
/// let items = [
///     Timed { offset: Samples::new(0), value: 'a' },
///     Timed { offset: Samples::new(3), value: 'b' },
/// ];
/// let events = Events::new(&items, Samples::new(8))?;
/// assert_eq!(events.len(), 2);
/// assert_eq!(events.frames(), Samples::new(8));
/// let values: Vec<char> = events.iter().map(|e| *e.value).collect();
/// assert_eq!(values, ['a', 'b']);
///
/// let stamped: Vec<(Frame, &char)> = events.stamped(Frame::new(1000)).collect();
/// assert_eq!(stamped[1], (Frame::new(1003), &'b'));
/// # Ok::<(), tutti_events::EventsError>(())
/// ```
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
    /// Views `items` as the events of a block of `frames` frames, after checking that they are
    /// sorted by offset and all inside the block.
    ///
    /// This checks every event, so it takes time proportional to `items.len()`.
    ///
    /// # Errors
    ///
    /// Returns the error for the first event, in slice order, that is not valid:
    /// [`OutOfBlock`](EventsError::OutOfBlock) if its offset is at or past `frames`, otherwise
    /// [`Unsorted`](EventsError::Unsorted) if its offset is smaller than the previous event's.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_events::{Events, EventsError, Timed};
    /// use tutti_units::Samples;
    ///
    /// let at = |n| Timed { offset: Samples::new(n), value: 'x' };
    /// let frames = Samples::new(8);
    /// let items = [at(1), at(1), at(7)];
    /// let events = Events::new(&items, frames)?;
    /// assert_eq!(events.len(), 3);
    /// assert_eq!(
    ///     Events::new(&[at(5), at(2)], frames).unwrap_err(),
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

    /// The length of the block, in frames; every event is before it.
    #[inline]
    #[must_use]
    pub fn frames(&self) -> Samples {
        self.frames
    }

    /// The number of events.
    #[inline]
    #[must_use]
    pub fn len(&self) -> usize {
        self.items.len()
    }

    /// Whether there are no events.
    #[inline]
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// The events in order, each with its offset from the start of this view and a reference to
    /// its value.
    ///
    /// ```
    /// use tutti_events::{Events, Timed};
    /// use tutti_units::Samples;
    ///
    /// let items = [Timed { offset: Samples::new(2), value: 7 }];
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

    /// Returns an iterator over the events paired with their absolute [`Frame`], taking the view
    /// to start at frame `start`.
    ///
    /// The frame of an event is `start` plus its offset, stopping at the largest frame instead of
    /// wrapping.
    ///
    /// ```
    /// use tutti_events::{Events, Timed};
    /// use tutti_units::{Frame, Samples};
    ///
    /// let items = [Timed { offset: Samples::new(5), value: 'x' }];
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

    /// Splits the events at `at` into those before it and those at or after it.
    ///
    /// The first view covers `at` frames. The second covers the rest and counts its offsets
    /// from `at`, so an event at the split point is at offset 0 there.
    ///
    /// # Panics
    ///
    /// If `at` is past [`frames`](Self::frames).
    ///
    /// ```
    /// use tutti_events::{Events, Timed};
    /// use tutti_units::Samples;
    ///
    /// let at = |n, value| Timed { offset: Samples::new(n), value };
    /// let items = [at(1, 'a'), at(4, 'b'), at(4, 'c'), at(6, 'd')];
    /// let events = Events::new(&items, Samples::new(8))?;
    /// let (head, tail) = events.split_at(Samples::new(4));
    /// assert_eq!((head.len(), head.frames()), (1, Samples::new(4)));
    /// let offsets: Vec<usize> = tail.iter().map(|e| e.offset.get()).collect();
    /// assert_eq!(offsets, [0, 0, 2]);
    /// assert_eq!(tail.frames(), Samples::new(4));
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

    /// Splits the block into segments at each distinct event offset.
    ///
    /// Each item is the range of frames of one segment and the events at its first frame. The
    /// ranges cover the block without gaps: the first starts at frame 0 (its events are empty if
    /// no event is at 0), each next one starts at the next event's offset, and the last ends at
    /// [`frames`](Self::frames). Events at one offset come together, in order. A block of no
    /// frames has no segments.
    ///
    /// A caller applies a segment's events, then renders its frames, so every event takes effect
    /// on its own frame. The ranges are `usize` indices into the block, so one can be passed to
    /// `Planes::slice` of the audio of the same block. The events of a segment are a view that
    /// counts offsets from the segment's start, so each is at offset 0.
    ///
    /// ```
    /// use tutti_events::{Events, Timed};
    /// use tutti_units::Samples;
    ///
    /// let at = |n, value| Timed { offset: Samples::new(n), value };
    /// let items = [at(2, 'a'), at(2, 'b'), at(5, 'c')];
    /// let events = Events::new(&items, Samples::new(8))?;
    /// let segments: Vec<(std::ops::Range<usize>, usize)> =
    ///     events.segments().map(|(frames, here)| (frames, here.len())).collect();
    /// // Frames 0..2 have no event; 2..5 start with two; 5..8 start with one.
    /// assert_eq!(segments, [(0..2, 0), (2..5, 2), (5..8, 1)]);
    /// # Ok::<(), tutti_events::EventsError>(())
    /// ```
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

/// An iterator over the events of an [`Events`], created by [`Events::iter`].
///
/// Each item is a [`Timed<&T>`](Timed) with the offset counted from the start of the view. It is
/// double-ended and knows its exact length.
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

/// The events of an [`Events`] with the absolute frame of each: the iterator
/// [`Events::stamped`] returns.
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

/// An iterator over a block's segments, created by [`Events::segments`].
///
/// It walks the slice it was built from and allocates nothing. Its [`size_hint`] is a bound, not
/// the exact count, since counting the distinct offsets would take a pass over the events.
///
/// [`size_hint`]: Iterator::size_hint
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
