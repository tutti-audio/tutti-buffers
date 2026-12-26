//! [`InterleavedBuf`], the owned form of [`Interleaved`].

use crate::{BufferError, ChannelCount, Interleaved, InterleavedMut, Sample};
use alloc::collections::TryReserveError;
use alloc::vec;
use alloc::vec::Vec;
use tutti_units::Samples;

/// Interleaved audio that owns its samples: a `Vec` that knows its channel count.
///
/// It is to [`Interleaved`] what `String` is to `str`. The channel count travels with the samples,
/// so they cannot be read as the wrong number of channels.
///
/// # Examples
///
/// Three frames of silence, with one sample changed:
///
/// ```
/// use tutti_buffers::{ChannelCount, InterleavedBuf};
/// use tutti_units::Samples;
///
/// let mut buf = InterleavedBuf::<f32>::zero(ChannelCount::STEREO, Samples::new(3));
/// buf.as_interleaved_mut().samples_mut()[2] = 0.5;
/// assert_eq!(buf.frames(), Samples::new(3));
/// assert_eq!(buf.as_interleaved().frame(1), &[0.5, 0.0]);
/// ```
#[derive(Clone, Debug, PartialEq)]
pub struct InterleavedBuf<S: Sample = f32> {
    data: Vec<S>,
    channels: ChannelCount,
}

impl<S: Sample> InterleavedBuf<S> {
    /// Creates an empty buffer of `channels` channels.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_buffers::{ChannelCount, InterleavedBuf};
    ///
    /// let buf = InterleavedBuf::<f32>::new(ChannelCount::STEREO);
    /// assert!(buf.is_empty());
    /// ```
    #[must_use]
    pub fn new(channels: ChannelCount) -> Self {
        Self::with_capacity(channels, Samples::ZERO)
    }

    /// Creates an empty buffer with room for `capacity` frames.
    ///
    /// # Panics
    ///
    /// Panics if the room is more than `isize::MAX` bytes.
    ///
    /// # Examples
    ///
    /// Capacity is room, not audio:
    ///
    /// ```
    /// use tutti_buffers::{ChannelCount, InterleavedBuf};
    /// use tutti_units::Samples;
    ///
    /// let buf = InterleavedBuf::<f32>::with_capacity(ChannelCount::STEREO, Samples::new(512));
    /// assert_eq!(buf.frames(), Samples::ZERO);
    /// ```
    #[must_use]
    pub fn with_capacity(channels: ChannelCount, capacity: Samples) -> Self {
        Self {
            data: Vec::with_capacity(channels.interleaved_len(capacity)),
            channels,
        }
    }

    /// Creates a buffer of `frames` frames of silence ([`Sample::SILENCE`]).
    ///
    /// # Panics
    ///
    /// Panics if `channels` is empty and `frames` is not zero, or if the buffer would be more than
    /// `isize::MAX` bytes.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_buffers::{ChannelCount, InterleavedBuf};
    /// use tutti_units::Samples;
    ///
    /// let buf = InterleavedBuf::<i16>::zero(ChannelCount::STEREO, Samples::new(2));
    /// assert_eq!(buf.into_vec(), [0; 4]); // two frames of two samples
    /// ```
    #[must_use]
    pub fn zero(channels: ChannelCount, frames: Samples) -> Self {
        assert!(
            channels != ChannelCount::EMPTY || frames.is_zero(),
            "a buffer with no channels holds no frames"
        );
        Self {
            data: vec![S::SILENCE; channels.interleaved_len(frames)],
            channels,
        }
    }

    /// Wraps a `Vec` of interleaved samples without copying it.
    ///
    /// # Errors
    ///
    /// Returns [`BufferError::PartialFrame`] if `data` ends in the middle of a frame. With
    /// [`ChannelCount::EMPTY`], any `data` that is not empty does.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_buffers::{ChannelCount, InterleavedBuf};
    ///
    /// let buf = InterleavedBuf::from_vec(vec![1i16, 2, 3, 4], ChannelCount::STEREO)?;
    /// assert_eq!(buf.frames().get(), 2);
    /// assert!(InterleavedBuf::from_vec(vec![1i16], ChannelCount::STEREO).is_err());
    /// # Ok::<(), tutti_buffers::BufferError>(())
    /// ```
    pub fn from_vec(data: Vec<S>, channels: ChannelCount) -> Result<Self, BufferError> {
        // The one check of a view, run once for the owner.
        Interleaved::new(&data, channels)?;
        Ok(Self { data, channels })
    }

    /// Returns the samples as a `Vec`, without copying them.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_buffers::{ChannelCount, InterleavedBuf};
    ///
    /// let buf = InterleavedBuf::from_vec(vec![1i16, 2], ChannelCount::STEREO)?;
    /// assert_eq!(buf.into_vec(), [1, 2]);
    /// # Ok::<(), tutti_buffers::BufferError>(())
    /// ```
    #[must_use]
    pub fn into_vec(self) -> Vec<S> {
        self.data
    }

    /// Returns the number of channels in each frame.
    #[inline]
    #[must_use]
    pub const fn channels(&self) -> ChannelCount {
        self.channels
    }

    /// Returns the number of frames, not samples.
    #[inline]
    #[must_use]
    pub fn frames(&self) -> Samples {
        self.channels.from_interleaved_len(self.data.len())
    }

    /// Returns `true` if the buffer has no frames.
    #[inline]
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.data.is_empty()
    }

    /// Returns a view of the whole buffer.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_buffers::{ChannelCount, InterleavedBuf};
    ///
    /// let buf = InterleavedBuf::from_vec(vec![1i16, 2], ChannelCount::STEREO)?;
    /// assert_eq!(buf.as_interleaved().frame(0), [1, 2]);
    /// # Ok::<(), tutti_buffers::BufferError>(())
    /// ```
    #[inline]
    #[must_use]
    pub fn as_interleaved(&self) -> Interleaved<'_, S> {
        match Interleaved::new(&self.data, self.channels) {
            Ok(view) => view,
            Err(_) => unreachable!("an InterleavedBuf holds whole frames"),
        }
    }

    /// Returns a writable view of the whole buffer.
    ///
    /// You can change samples through it, but not the length.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_buffers::{ChannelCount, InterleavedBuf};
    ///
    /// let mut buf = InterleavedBuf::from_vec(vec![1i16, 2], ChannelCount::STEREO)?;
    /// buf.as_interleaved_mut().frame_mut(0).swap(0, 1);
    /// assert_eq!(buf.into_vec(), [2, 1]);
    /// # Ok::<(), tutti_buffers::BufferError>(())
    /// ```
    #[inline]
    #[must_use]
    pub fn as_interleaved_mut(&mut self) -> InterleavedMut<'_, S> {
        match InterleavedMut::new(&mut self.data, self.channels) {
            Ok(view) => view,
            Err(_) => unreachable!("an InterleavedBuf holds whole frames"),
        }
    }

    /// Appends frames to the end of the buffer.
    ///
    /// # Errors
    ///
    /// Returns [`BufferError::WidthMismatch`] if `block` has a different number of channels. Nothing is
    /// appended then.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_buffers::{ChannelCount, Interleaved, InterleavedBuf};
    ///
    /// let mut buf = InterleavedBuf::new(ChannelCount::MONO);
    /// buf.append(Interleaved::mono(&[1i16, 2]))?;
    /// assert!(buf.append(Interleaved::new(&[3, 4], ChannelCount::STEREO)?).is_err());
    /// assert_eq!(buf.into_vec(), [1, 2]);
    /// # Ok::<(), tutti_buffers::BufferError>(())
    /// ```
    pub fn append(&mut self, block: Interleaved<'_, S>) -> Result<(), BufferError> {
        crate::bounds::same_layout(block.channels(), self.channels)?;
        self.data.extend_from_slice(block.samples());
        Ok(())
    }

    /// Removes every frame, keeping the allocated memory.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_buffers::{ChannelCount, InterleavedBuf};
    /// use tutti_units::Samples;
    ///
    /// let mut buf = InterleavedBuf::<i16>::zero(ChannelCount::STEREO, Samples::new(4));
    /// buf.clear();
    /// assert!(buf.is_empty());
    /// ```
    pub fn clear(&mut self) {
        self.data.clear();
    }

    /// Makes room for `frames` more frames.
    ///
    /// # Panics
    ///
    /// Panics if the new capacity is more than `isize::MAX` bytes. The program aborts if the allocator
    /// fails; use [`try_reserve`](Self::try_reserve) to handle that.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_buffers::{ChannelCount, InterleavedBuf};
    /// use tutti_units::Samples;
    ///
    /// let mut buf = InterleavedBuf::<f32>::new(ChannelCount::STEREO);
    /// buf.reserve(Samples::new(48_000)); // one second at 48 kHz
    /// assert!(buf.is_empty()); // room only
    /// ```
    pub fn reserve(&mut self, frames: Samples) {
        self.data
            .reserve_exact(self.channels.interleaved_len(frames));
    }

    /// Makes room for `frames` more frames, returning an error instead of aborting.
    ///
    /// # Errors
    ///
    /// Returns [`TryReserveError`] if the capacity is too large or the allocator fails.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_buffers::{ChannelCount, InterleavedBuf};
    /// use tutti_units::Samples;
    ///
    /// let mut buf = InterleavedBuf::<f32>::new(ChannelCount::STEREO);
    /// assert!(buf.try_reserve(Samples::new(usize::MAX / 2)).is_err());
    /// ```
    pub fn try_reserve(&mut self, frames: Samples) -> Result<(), TryReserveError> {
        self.data
            .try_reserve_exact(self.channels.interleaved_len(frames))
    }
}
