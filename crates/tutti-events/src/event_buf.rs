//! [`EventBuf`], the owned form of [`Events`].

use crate::{Events, EventsMut, Timed};
use alloc::boxed::Box;
use alloc::vec::Vec;
use core::fmt;
use tutti_units::Samples;

/// Events that you own, with room for a fixed number of them.
///
/// The room is set when the buffer is made and never grows. So you can make it ahead of time and
/// fill it on the audio thread, which must not allocate.
///
/// # Examples
///
/// Room for two events; a third is refused:
///
/// ```
/// use tutti_events::{EventBuf, Timed};
/// use tutti_units::Samples;
///
/// let mut buf = EventBuf::with_capacity(2);
/// let block = Samples::new(64);
/// let mut out = buf.events_mut(block);
/// out.push(Timed::new(Samples::new(0), 'a'))?;
/// out.push(Timed::new(Samples::new(10), 'b'))?;
/// assert!(out.push(Timed::new(Samples::new(11), 'c')).is_err());
/// assert_eq!(buf.len(), 2);
/// assert_eq!(buf.events(block).len(), 2);
/// # Ok::<(), tutti_events::PushError<char>>(())
/// ```
///
/// # The block length
///
/// The buffer stores offsets, not the length of the block. You give the length each time you take a
/// view: [`events`](Self::events) to read, [`events_mut`](Self::events_mut) to write.
///
/// The write view is the only way to fill a buffer, so its events are always in order.
pub struct EventBuf<T> {
    /// The slots, as many as the capacity; the first `len` hold the stored events.
    slots: Box<[Timed<T>]>,
    /// The count of stored events.
    len: usize,
}

impl<T: Clone> Clone for EventBuf<T> {
    /// A buffer with the same capacity and events.
    fn clone(&self) -> Self {
        Self {
            slots: self.slots.clone(),
            len: self.len,
        }
    }
}

impl<T: fmt::Debug> fmt::Debug for EventBuf<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("EventBuf")
            .field("capacity", &self.slots.len())
            .field("items", &self.stored())
            .finish()
    }
}

impl<T: PartialEq> PartialEq for EventBuf<T> {
    /// Two buffers are equal if they hold equal events; their capacities may differ.
    fn eq(&self, other: &Self) -> bool {
        self.stored() == other.stored()
    }
}

impl<T: Eq> Eq for EventBuf<T> {}

impl<T: Default> EventBuf<T> {
    /// Creates an empty buffer with room for `capacity` events.
    ///
    /// All its memory is allocated here: each slot holds `T::default()` until an event replaces it.
    ///
    /// # Panics
    ///
    /// Panics if the slots would take more than `isize::MAX` bytes. The program aborts if the memory
    /// cannot be had.
    ///
    /// # Examples
    ///
    /// The capacity is the room; the length is what is stored:
    ///
    /// ```
    /// use tutti_events::EventBuf;
    ///
    /// let buf = EventBuf::<u8>::with_capacity(4);
    /// assert_eq!((buf.capacity(), buf.len()), (4, 0));
    /// ```
    #[must_use]
    pub fn with_capacity(capacity: usize) -> Self {
        let mut slots = Vec::with_capacity(capacity);
        slots.resize_with(capacity, || Timed {
            offset: Samples::ZERO,
            value: T::default(),
        });
        Self {
            slots: slots.into_boxed_slice(),
            len: 0,
        }
    }
}

impl<T> EventBuf<T> {
    /// The stored events.
    fn stored(&self) -> &[Timed<T>] {
        &self.slots[..self.len]
    }

    /// Returns how many events the buffer can hold.
    #[inline]
    #[must_use]
    pub fn capacity(&self) -> usize {
        self.slots.len()
    }

    /// Returns how many events are stored.
    #[inline]
    #[must_use]
    pub fn len(&self) -> usize {
        self.len
    }

    /// Returns `true` if no event is stored.
    #[inline]
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Removes every event and keeps the room, so that one buffer can serve every block.
    ///
    /// It only resets the count, so it takes constant time. A value is dropped later, when a push
    /// overwrites it or the buffer is dropped.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_events::{EventBuf, Timed};
    /// use tutti_units::Samples;
    ///
    /// let mut buf = EventBuf::with_capacity(2);
    /// buf.events_mut(Samples::new(8)).push(Timed::new(Samples::new(1), 'a'))?;
    /// buf.clear();
    /// assert_eq!((buf.len(), buf.capacity()), (0, 2));
    /// # Ok::<(), tutti_events::PushError<char>>(())
    /// ```
    #[inline]
    pub fn clear(&mut self) {
        self.len = 0;
    }

    /// Returns a read view of the events, for a block of `frames` frames.
    ///
    /// It only checks the last offset, so it takes constant time.
    ///
    /// # Panics
    ///
    /// Panics if the last stored event is at or past `frames`. That cannot happen if `frames` is at
    /// least the length you wrote them with.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_events::{EventBuf, Timed};
    /// use tutti_units::Samples;
    ///
    /// let mut buf = EventBuf::with_capacity(2);
    /// let block = Samples::new(64);
    /// buf.events_mut(block).push(Timed::new(Samples::new(10), 'a'))?;
    /// let events = buf.events(block);
    /// assert_eq!(events.iter().next().unwrap().offset, Samples::new(10));
    /// # Ok::<(), tutti_events::PushError<char>>(())
    /// ```
    ///
    /// A shorter block than the events need panics:
    ///
    /// ```should_panic
    /// # use tutti_events::{EventBuf, Timed};
    /// # use tutti_units::Samples;
    /// let mut buf = EventBuf::with_capacity(1);
    /// buf.events_mut(Samples::new(64)).push(Timed::new(Samples::new(10), 'a')).unwrap();
    /// let _ = buf.events(Samples::new(8));
    /// ```
    #[must_use]
    #[track_caller]
    pub fn events(&self, frames: Samples) -> Events<'_, T> {
        self.check_fits(frames);
        Events::trusted(self.stored(), frames)
    }

    /// Returns a write view that appends after the stored events, for a block of `frames` frames.
    ///
    /// It only checks the last offset, so it takes constant time.
    ///
    /// # Panics
    ///
    /// Panics if the last stored event is at or past `frames`.
    ///
    /// # Examples
    ///
    /// A second view carries on after the first:
    ///
    /// ```
    /// use tutti_events::{EventBuf, PushError, Timed};
    /// use tutti_units::Samples;
    ///
    /// let mut buf = EventBuf::with_capacity(4);
    /// let block = Samples::new(16);
    /// buf.events_mut(block).push(Timed::new(Samples::new(8), 1))?;
    /// let early = Timed::new(Samples::new(3), 2);
    /// assert!(matches!(buf.events_mut(block).push(early), Err(PushError::OutOfOrder(_))));
    /// # Ok::<(), PushError<i32>>(())
    /// ```
    #[must_use]
    #[track_caller]
    pub fn events_mut(&mut self, frames: Samples) -> EventsMut<'_, T> {
        self.check_fits(frames);
        EventsMut::trusted(&mut self.slots, &mut self.len, frames)
    }

    /// Panics unless the stored events fit a block of `frames` frames. They are sorted, because
    /// only [`EventsMut`] writes them, so the last offset is the largest.
    #[track_caller]
    fn check_fits(&self, frames: Samples) {
        if let Some(last) = self.stored().last() {
            assert!(
                last.offset < frames,
                "the stored events do not fit {frames} frames: the last is at offset {}",
                last.offset
            );
        }
        debug_assert!(Events::new(self.stored(), frames).is_ok());
    }
}
