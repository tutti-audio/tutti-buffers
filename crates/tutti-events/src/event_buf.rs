//! [`EventBuf`], the owned form of [`Events`].

use crate::{Events, EventsMut, Timed};
use alloc::vec::Vec;
use core::fmt;
use tutti_units::Samples;

/// Owned timed events with a capacity fixed when it is created.
///
/// The owned form of [`Events`], as `PlanesBuf` (in `tutti-buffers`) is of
/// `Planes`: [`events`](Self::events) gives the read view and
/// [`events_mut`](Self::events_mut) the write view. [`with_capacity`](Self::with_capacity) and
/// [`clone`](Clone::clone) allocate; no other call does, and the buffer never grows. A push past
/// the capacity is refused, so a buffer built ahead of time can be filled on the audio thread,
/// the thread that renders audio and must not allocate or wait.
///
/// The only way to fill a buffer is through [`events_mut`](Self::events_mut), whose view keeps
/// the events sorted by offset and inside the block they were written for.
///
/// The buffer stores offsets, not the block length: the length of the block is given with each
/// view, and a view refuses events at or past it.
///
/// ```
/// use tutti_events::{EventBuf, Timed};
/// use tutti_units::Samples;
///
/// let mut buf = EventBuf::with_capacity(2);
/// let frames = Samples::new(64);
/// let mut out = buf.events_mut(frames);
/// out.push(Timed { offset: Samples::new(0), value: 'a' }).unwrap();
/// out.push(Timed { offset: Samples::new(10), value: 'b' }).unwrap();
/// assert!(out.push(Timed { offset: Samples::new(11), value: 'c' }).is_err());
/// assert_eq!(buf.len(), 2);
/// assert_eq!(buf.events(frames).len(), 2);
/// ```
pub struct EventBuf<T> {
    /// Never holds more than `capacity` items, so it never grows.
    pub(crate) items: Vec<Timed<T>>,
    /// The capacity asked for; `items.capacity()` may be larger.
    pub(crate) capacity: usize,
}

impl<T: Clone> Clone for EventBuf<T> {
    /// A buffer with the same capacity and events.
    fn clone(&self) -> Self {
        let mut items = Vec::with_capacity(self.capacity);
        items.extend_from_slice(&self.items);
        Self {
            items,
            capacity: self.capacity,
        }
    }
}

impl<T: fmt::Debug> fmt::Debug for EventBuf<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("EventBuf")
            .field("capacity", &self.capacity)
            .field("items", &self.items)
            .finish()
    }
}

impl<T: PartialEq> PartialEq for EventBuf<T> {
    /// Two buffers are equal if they hold equal events; their capacities may differ.
    fn eq(&self, other: &Self) -> bool {
        self.items == other.items
    }
}

impl<T: Eq> Eq for EventBuf<T> {}

impl<T> EventBuf<T> {
    /// Creates an empty buffer that holds `capacity` events at most and never grows.
    ///
    /// All the memory is allocated here.
    ///
    /// # Panics
    ///
    /// If `capacity * size_of::<Timed<T>>()` is more than `isize::MAX` bytes. If the allocator
    /// cannot supply the memory, the program aborts.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_events::EventBuf;
    ///
    /// let buf = EventBuf::<u8>::with_capacity(4);
    /// assert_eq!((buf.capacity(), buf.len()), (4, 0));
    /// ```
    #[must_use]
    pub fn with_capacity(capacity: usize) -> Self {
        Self {
            items: Vec::with_capacity(capacity),
            capacity,
        }
    }

    /// The number of events the buffer holds at most.
    #[inline]
    #[must_use]
    pub fn capacity(&self) -> usize {
        self.capacity
    }

    /// The number of events stored.
    #[inline]
    #[must_use]
    pub fn len(&self) -> usize {
        self.items.len()
    }

    /// Whether no event is stored.
    #[inline]
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// Removes every event and keeps the capacity, so one buffer serves every block.
    ///
    /// The values are dropped here; a `T` that owns memory frees it.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_events::{EventBuf, Timed};
    /// use tutti_units::Samples;
    ///
    /// let mut buf = EventBuf::with_capacity(2);
    /// buf.events_mut(Samples::new(8)).push(Timed { offset: Samples::new(1), value: 'a' }).unwrap();
    /// buf.clear();
    /// assert_eq!((buf.len(), buf.capacity()), (0, 2));
    /// ```
    #[inline]
    pub fn clear(&mut self) {
        self.items.clear();
    }

    /// Returns the stored events as those of a block of `frames` frames.
    ///
    /// The stored events are already sorted, so this only checks that the last offset is before
    /// `frames`; it takes constant time.
    ///
    /// # Panics
    ///
    /// If the last stored offset is at or past `frames`. A buffer filled through
    /// [`events_mut`](Self::events_mut) with the same `frames`, or a larger one, never panics.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_events::{EventBuf, Timed};
    /// use tutti_units::Samples;
    ///
    /// let mut buf = EventBuf::with_capacity(2);
    /// let frames = Samples::new(64);
    /// buf.events_mut(frames).push(Timed { offset: Samples::new(10), value: 'a' }).unwrap();
    /// let events = buf.events(frames);
    /// assert_eq!(events.len(), 1);
    /// assert_eq!(events.iter().next().unwrap().offset, Samples::new(10));
    /// ```
    #[must_use]
    #[track_caller]
    pub fn events(&self, frames: Samples) -> Events<'_, T> {
        self.check_fits(frames);
        Events::trusted(&self.items, frames)
    }

    /// Returns a write view that appends after the stored events, for a block of `frames`
    /// frames. The order rules of [`EventsMut::push`] apply against the last stored event.
    ///
    /// The stored events are already sorted, so this only checks that the last offset is before
    /// `frames`; it takes constant time.
    ///
    /// # Panics
    ///
    /// If the last stored offset is at or past `frames`.
    ///
    /// ```
    /// use tutti_events::{EventBuf, PushError, Timed};
    /// use tutti_units::Samples;
    ///
    /// let mut buf = EventBuf::with_capacity(4);
    /// let frames = Samples::new(16);
    /// buf.events_mut(frames).push(Timed { offset: Samples::new(8), value: 1 }).unwrap();
    /// // A second view continues after the first event.
    /// let early = Timed { offset: Samples::new(3), value: 2 };
    /// assert!(matches!(buf.events_mut(frames).push(early), Err(PushError::OutOfOrder(_))));
    /// ```
    #[must_use]
    #[track_caller]
    pub fn events_mut(&mut self, frames: Samples) -> EventsMut<'_, T> {
        self.check_fits(frames);
        EventsMut { buf: self, frames }
    }

    /// Panics unless the stored events fit a block of `frames` frames. They are sorted, because
    /// only [`EventsMut`] writes them, so the last offset is the largest.
    #[track_caller]
    fn check_fits(&self, frames: Samples) {
        if let Some(last) = self.items.last() {
            assert!(
                last.offset < frames,
                "the stored events do not fit {frames} frames: the last is at offset {}",
                last.offset
            );
        }
        debug_assert!(Events::new(&self.items, frames).is_ok());
    }
}
