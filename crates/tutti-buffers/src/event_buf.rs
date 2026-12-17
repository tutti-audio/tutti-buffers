//! [`EventBuf`], the owned form of [`Events`].

use crate::{Events, EventsMut, Timed};
use alloc::vec::Vec;
use core::fmt;
use tutti_units::Samples;

/// Owned timed events with a capacity fixed when it is created.
///
/// The owned form of [`Events`], as [`PlanesBuf`](crate::PlanesBuf) is of
/// [`Planes`](crate::Planes): [`events`](Self::events) gives the read view and
/// [`events_mut`](Self::events_mut) the write view. [`with_capacity`](Self::with_capacity) is
/// the only call that allocates. A push past the capacity is refused and the buffer never grows,
/// so a buffer built on the control side can be filled on the audio thread.
///
/// The buffer stores offsets, not the block length: the length of the block is given with each
/// view, and a view refuses events at or past it.
///
/// ```
/// use tutti_buffers::{EventBuf, Timed};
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
    /// The room asked for; `items.capacity()` may be larger.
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

impl<T> EventBuf<T> {
    /// An empty buffer with room for `capacity` events.
    ///
    /// This allocates, and it is the only call that does.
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

    /// Removes every event and keeps the capacity.
    ///
    /// The values are dropped here; a `T` that owns memory frees it.
    #[inline]
    pub fn clear(&mut self) {
        self.items.clear();
    }

    /// The stored events as those of a block of `frames` frames.
    ///
    /// # Panics
    ///
    /// If a stored offset is at or past `frames`. A buffer filled through
    /// [`events_mut`](Self::events_mut) with the same `frames` never does.
    #[must_use]
    #[track_caller]
    pub fn events(&self, frames: Samples) -> Events<'_, T> {
        match Events::new(&self.items, frames) {
            Ok(events) => events,
            Err(error) => panic!("the stored events do not fit {frames} frames: {error}"),
        }
    }

    /// A write view over the room left, for a block of `frames` frames. It appends after what is
    /// stored, so the order rules of [`EventsMut::push`] apply against the last stored event.
    ///
    /// # Panics
    ///
    /// If a stored offset is at or past `frames`.
    ///
    /// ```
    /// use tutti_buffers::{EventBuf, PushError, Timed};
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
        if let Err(error) = Events::new(&self.items, frames).map(|_| ()) {
            panic!("the stored events do not fit {frames} frames: {error}");
        }
        EventsMut { buf: self, frames }
    }
}
