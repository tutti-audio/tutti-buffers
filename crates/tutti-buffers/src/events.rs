//! [`Events`], the borrowed view of a block's timed events, and what walks it.

use core::fmt;
use core::iter::FusedIterator;
use core::ops::Range;
use core::slice;
use tutti_units::{Frame, Samples};

/// A value `T` that takes effect `offset` frames into a block.
///
/// ```
/// use tutti_buffers::Timed;
/// use tutti_units::Samples;
///
/// let on = Timed { offset: Samples::new(32), value: "note on" };
/// assert_eq!(on.offset.get(), 32);
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Timed<T> {
    /// The frames from the start of the block to the instant `value` takes effect.
    pub offset: Samples,
    /// The payload.
    pub value: T,
}

/// The error from [`Events::new`]: the slice is not a block's events.
///
/// Each index is checked in turn, its bounds before its order, so the error names the first
/// offending index.
///
/// ```
/// use tutti_buffers::{EventOrderError, Events, Timed};
/// use tutti_units::Samples;
///
/// let at = |n| Timed { offset: Samples::new(n), value: () };
/// assert_eq!(
///     Events::new(&[at(4), at(2)], Samples::new(8)).unwrap_err(),
///     EventOrderError::Unsorted { at: 1 }
/// );
/// assert_eq!(
///     Events::new(&[at(4), at(8)], Samples::new(8)).unwrap_err(),
///     EventOrderError::OutOfBlock { at: 1 }
/// );
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum EventOrderError {
    /// The event at this index has a smaller offset than the one before it.
    #[error("event {at} has a smaller offset than the event before it")]
    Unsorted {
        /// The index in the slice.
        at: usize,
    },
    /// The event at this index is at or past the end of the block.
    #[error("event {at} is at or past the end of the block")]
    OutOfBlock {
        /// The index in the slice.
        at: usize,
    },
}

/// A block's events: sorted by offset, every offset inside the block, checked once in
/// [`new`](Self::new).
///
/// The read view of the event family, as [`Planes`](crate::Planes) is of planar audio: it
/// borrows a slice and allocates nothing, and it is `Copy`. [`EventsMut`](crate::EventsMut)
/// writes the same shape and [`EventBuf`](crate::EventBuf) owns it. Sorted means non-decreasing:
/// events at one offset keep their order. A reader never re-checks either property.
///
/// A view reports offsets from its own start, which is what lets [`split_at`](Self::split_at)
/// and [`runs`](Self::runs) cut it without copying: the second half of a split sees its first
/// event at offset 0 if that event was at the split point.
///
/// ```
/// use tutti_buffers::{Events, Timed};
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
/// # Ok::<(), tutti_buffers::EventOrderError>(())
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

impl<'a, T> Events<'a, T> {
    /// A view of `items` as the events of a block of `frames` frames.
    ///
    /// # Errors
    ///
    /// [`EventOrderError::OutOfBlock`] for the first event at or past `frames` and
    /// [`EventOrderError::Unsorted`] for the first event whose offset is smaller than its
    /// predecessor's; an index's bounds are checked before its order.
    pub fn new(items: &'a [Timed<T>], frames: Samples) -> Result<Self, EventOrderError> {
        let mut previous = Samples::ZERO;
        for (at, item) in items.iter().enumerate() {
            if item.offset >= frames {
                return Err(EventOrderError::OutOfBlock { at });
            }
            if item.offset < previous {
                return Err(EventOrderError::Unsorted { at });
            }
            previous = item.offset;
        }
        Ok(Self {
            items,
            base: Samples::ZERO,
            frames,
        })
    }

    /// A view of items the caller's own rules keep sorted and inside `frames`, checked in debug
    /// builds.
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
    /// use tutti_buffers::{Events, Timed};
    /// use tutti_units::Samples;
    ///
    /// let items = [Timed { offset: Samples::new(2), value: 7 }];
    /// let events = Events::new(&items, Samples::new(4))?;
    /// let first = events.iter().next().unwrap();
    /// assert_eq!((first.offset, *first.value), (Samples::new(2), 7));
    /// # Ok::<(), tutti_buffers::EventOrderError>(())
    /// ```
    #[inline]
    pub fn iter(&self) -> EventIter<'a, T> {
        EventIter {
            items: self.items.iter(),
            base: self.base,
        }
    }

    /// The events with the frame each takes effect at, if the view starts at frame `start`:
    /// `start + offset`.
    ///
    /// The sum stops at the largest frame instead of wrapping.
    ///
    /// ```
    /// use tutti_buffers::{Events, Timed};
    /// use tutti_units::{Frame, Samples};
    ///
    /// let items = [Timed { offset: Samples::new(5), value: 'x' }];
    /// let events = Events::new(&items, Samples::new(8))?;
    /// let (frame, value) = events.stamped(Frame::new(96_000)).next().unwrap();
    /// assert_eq!((frame, *value), (Frame::new(96_005), 'x'));
    /// # Ok::<(), tutti_buffers::EventOrderError>(())
    /// ```
    #[inline]
    pub fn stamped(&self, start: Frame) -> Stamped<'a, T> {
        Stamped {
            events: self.iter(),
            start,
        }
    }

    /// Splits the events at `offset` into those before it and those at or after it.
    ///
    /// The first view covers `offset` frames. The second covers the rest and counts its offsets
    /// from `offset`, so an event at the split point is at offset 0 there.
    ///
    /// # Panics
    ///
    /// If `offset` is past [`frames`](Self::frames).
    ///
    /// ```
    /// use tutti_buffers::{Events, Timed};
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
    /// # Ok::<(), tutti_buffers::EventOrderError>(())
    /// ```
    #[must_use]
    #[track_caller]
    pub fn split_at(&self, offset: Samples) -> (Self, Self) {
        assert!(
            offset <= self.frames,
            "split at {offset} is past the {} frames",
            self.frames
        );
        let cut = self.base + offset;
        let at = self.items.partition_point(|item| item.offset < cut);
        let (head, tail) = self.items.split_at(at);
        (
            Self {
                items: head,
                base: self.base,
                frames: offset,
            },
            Self {
                items: tail,
                base: cut,
                frames: self.frames.saturating_sub(offset),
            },
        )
    }

    /// The block cut at each distinct event offset.
    ///
    /// Each item is a range of frames and the events at its first frame. The ranges tile the
    /// block: the first starts at frame 0 whether or not an event is there (its events are then
    /// empty), each ends where the next event's offset begins the next, and the last ends at
    /// [`frames`](Self::frames). Events at one offset come together, in order. A block of no
    /// frames has no runs. A caller applies a run's events, then renders its frames, and every
    /// event takes effect on its own frame. The events of a run are a view of its own: they
    /// count offsets from the run's start, so they are all at offset 0, and they cover the
    /// run's frames.
    ///
    /// ```
    /// use tutti_buffers::{Events, Timed};
    /// use tutti_units::Samples;
    ///
    /// let at = |n, value| Timed { offset: Samples::new(n), value };
    /// let items = [at(2, 'a'), at(2, 'b'), at(5, 'c')];
    /// let events = Events::new(&items, Samples::new(8))?;
    /// let runs: Vec<(std::ops::Range<usize>, usize)> =
    ///     events.runs().map(|(frames, here)| (frames, here.len())).collect();
    /// // Frames 0..2 have no event; 2..5 start with two; 5..8 start with one.
    /// assert_eq!(runs, [(0..2, 0), (2..5, 2), (5..8, 1)]);
    /// # Ok::<(), tutti_buffers::EventOrderError>(())
    /// ```
    #[inline]
    #[must_use]
    pub fn runs(&self) -> Runs<'a, T> {
        Runs {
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

/// The events of an [`Events`], in order: each item is the offset from the view's start and a
/// reference to the value.
///
/// A named type so a struct can hold one; it knows its remaining length and runs from either
/// end.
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

/// A block cut at its event offsets: the iterator [`Events::runs`] returns.
///
/// It walks the slice it was built from and allocates nothing.
pub struct Runs<'a, T> {
    /// The events not yet yielded.
    items: &'a [Timed<T>],
    base: Samples,
    /// The first frame of the next run, from the view's start.
    at: usize,
    frames: usize,
}

impl<T> Clone for Runs<'_, T> {
    fn clone(&self) -> Self {
        Self { ..*self }
    }
}

impl<T> fmt::Debug for Runs<'_, T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Runs")
            .field("at", &self.at)
            .field("frames", &self.frames)
            .finish_non_exhaustive()
    }
}

impl<'a, T> Iterator for Runs<'a, T> {
    type Item = (Range<usize>, Events<'a, T>);

    fn next(&mut self) -> Option<Self::Item> {
        if self.at >= self.frames {
            return None;
        }
        let start = self.base + Samples::new(self.at);
        // The events before `at` went out with earlier runs, so the ones not after it are the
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
}

impl<T> FusedIterator for Runs<'_, T> {}
