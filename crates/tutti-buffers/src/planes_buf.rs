//! [`PlanesBuf`], the owned form of [`Planes`].

use crate::{BufferError, ChannelCount, Interleaved, Planes, PlanesMut, Sample};
use alloc::collections::TryReserveError;
use alloc::vec;
use alloc::vec::Vec;
use core::fmt;
use tutti_units::Samples;

/// Planar audio that owns its samples, and can grow.
///
/// It is to [`Planes`] what `String` is to `str`. Use it to collect audio whose length you do not
/// know in advance. For one channel, a `Vec` is enough.
///
/// # Examples
///
/// Append interleaved audio, then read one channel:
///
/// ```
/// use tutti_buffers::{ChannelCount, Interleaved, PlanesBuf};
/// use tutti_units::Samples;
///
/// let mut buf = PlanesBuf::<f32>::new(ChannelCount::STEREO);
/// buf.append(Interleaved::new(&[0.5, -0.5, 0.25, -0.25], ChannelCount::STEREO)?)?;
/// assert_eq!(buf.frames(), Samples::new(2));
/// assert_eq!(buf.as_planes().plane(1), &[-0.5, -0.25]);
/// # Ok::<(), tutti_buffers::BufferError>(())
/// ```
///
/// # Capacity
///
/// [`append`](Self::append) grows the buffer as `Vec` does. After [`reserve`](Self::reserve), an
/// append of that many frames does not allocate.
///
/// There may then be unused room between the channels. So the [`stride`](Planes::stride) of a view
/// can be larger than its frame count.
///
/// A buffer with no channels is allowed, and it has no frames to read.
pub struct PlanesBuf<S: Sample = f32> {
    /// `channels` runs of `stride` samples, channel after channel. The first `frames` samples of a
    /// run are the channel's; the rest is room to append, with unspecified values.
    data: Vec<S>,
    /// The samples from the start of one channel to the start of the next, at least `frames`.
    stride: usize,
    channels: ChannelCount,
    frames: Samples,
}

/// The clone has no spare room.
impl<S: Sample> Clone for PlanesBuf<S> {
    fn clone(&self) -> Self {
        Self::from_planes(self.as_planes())
    }
}

impl<S: Sample> PartialEq for PlanesBuf<S> {
    fn eq(&self, other: &Self) -> bool {
        self.as_planes() == other.as_planes()
    }
}

impl<S: Sample> fmt::Debug for PlanesBuf<S> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PlanesBuf")
            .field("channels", &self.channels)
            .field("frames", &self.frames)
            .finish_non_exhaustive()
    }
}

impl<S: Sample> PlanesBuf<S> {
    /// Creates an empty buffer of `channels` channels.
    ///
    /// # Examples
    ///
    /// A new buffer has channels but no frames yet:
    ///
    /// ```
    /// use tutti_buffers::{ChannelCount, PlanesBuf};
    ///
    /// let buf = PlanesBuf::<f32>::new(ChannelCount::STEREO);
    /// assert_eq!((buf.channels(), buf.frames().get()), (ChannelCount::STEREO, 0));
    /// ```
    #[must_use]
    pub fn new(channels: ChannelCount) -> Self {
        Self {
            data: Vec::new(),
            stride: 0,
            channels,
            frames: Samples::ZERO,
        }
    }

    /// Creates an empty buffer with room for `capacity` frames in every channel.
    ///
    /// # Panics
    ///
    /// Panics if the room is more than `isize::MAX` bytes.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_buffers::{ChannelCount, PlanesBuf};
    /// use tutti_units::Samples;
    ///
    /// let buf = PlanesBuf::<f32>::with_capacity(ChannelCount::STEREO, Samples::new(512));
    /// assert!(buf.is_empty());
    /// ```
    #[must_use]
    pub fn with_capacity(channels: ChannelCount, capacity: Samples) -> Self {
        Self {
            data: Vec::with_capacity(channels.interleaved_len(capacity)),
            stride: 0,
            channels,
            frames: Samples::ZERO,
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
    /// use tutti_buffers::{ChannelCount, PlanesBuf};
    /// use tutti_units::Samples;
    ///
    /// let buf = PlanesBuf::<u8>::zero(ChannelCount::MONO, Samples::new(2));
    /// assert_eq!(buf.as_planes().plane(0), &[128, 128]);
    /// ```
    #[must_use]
    pub fn zero(channels: ChannelCount, frames: Samples) -> Self {
        assert!(
            channels != ChannelCount::EMPTY || frames.is_zero(),
            "a buffer with no channels holds no frames"
        );
        Self {
            data: vec![S::SILENCE; channels.interleaved_len(frames)],
            stride: frames.get(),
            channels,
            frames,
        }
    }

    /// Creates a buffer that holds a copy of `planes`.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_buffers::{Planes, PlanesBuf};
    ///
    /// let mut source = [1i16, 2];
    /// let buf = PlanesBuf::from_planes(Planes::mono(&source));
    /// source[0] = 9; // the buffer has its own copy
    /// assert_eq!(buf.as_planes().plane(0), [1, 2]);
    /// ```
    #[must_use]
    pub fn from_planes(planes: Planes<'_, S>) -> Self {
        let mut data = Vec::with_capacity(planes.channels().interleaved_len(planes.frames()));
        for plane in planes {
            data.extend_from_slice(plane);
        }
        Self {
            data,
            stride: planes.frames().get(),
            channels: planes.channels(),
            frames: planes.frames(),
        }
    }

    /// Creates a one-channel buffer that holds a copy of `samples`.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_buffers::{ChannelCount, PlanesBuf};
    ///
    /// let buf = PlanesBuf::from_mono(&[0.5f32]);
    /// assert_eq!(buf.channels(), ChannelCount::MONO);
    /// ```
    #[must_use]
    pub fn from_mono(samples: &[S]) -> Self {
        Self {
            data: samples.to_vec(),
            stride: samples.len(),
            channels: ChannelCount::MONO,
            frames: Samples::new(samples.len()),
        }
    }

    /// Creates a buffer from interleaved audio, separating the channels.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_buffers::{ChannelCount, Interleaved, PlanesBuf};
    ///
    /// let audio = Interleaved::new(&[1i16, 2, 3, 4], ChannelCount::STEREO)?;
    /// let buf = PlanesBuf::from_interleaved(audio);
    /// assert_eq!(buf.to_channels(), [[1, 3], [2, 4]]);
    /// # Ok::<(), tutti_buffers::BufferError>(())
    /// ```
    #[must_use]
    pub fn from_interleaved(block: Interleaved<'_, S>) -> Self {
        let mut buf = Self::with_capacity(block.channels(), block.frames());
        // The buffer is the block's width, the one thing `append` refuses.
        let appended = buf.append(block);
        debug_assert!(appended.is_ok());
        buf
    }

    /// Creates a buffer from one `Vec` per channel, copying them.
    ///
    /// # Errors
    ///
    /// - [`BufferError::Layout`] for more than `u16::MAX` channels.
    /// - [`BufferError::RaggedPlane`] if a channel's length differs from the first one's.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_buffers::{BufferError, PlanesBuf};
    ///
    /// let buf = PlanesBuf::from_channels(&[vec![1i16, 2], vec![3, 4]])?;
    /// assert_eq!(buf.as_planes().plane(1), &[3, 4]);
    ///
    /// let uneven = PlanesBuf::from_channels(&[vec![1i16], vec![]]);
    /// assert!(matches!(uneven, Err(BufferError::RaggedPlane { .. })));
    /// # Ok::<(), BufferError>(())
    /// ```
    pub fn from_channels(channels: &[Vec<S>]) -> Result<Self, BufferError> {
        let layout = ChannelCount::try_from(channels.len())?;
        let frames = Samples::new(channels.first().map_or(0, Vec::len));
        let mut data = Vec::with_capacity(layout.interleaved_len(frames));
        for (plane, channel) in layout.indices().zip(channels) {
            let found = Samples::new(channel.len());
            if found != frames {
                return Err(BufferError::RaggedPlane {
                    plane,
                    expected: frames,
                    found,
                });
            }
            data.extend_from_slice(channel);
        }
        Ok(Self {
            data,
            stride: frames.get(),
            channels: layout,
            frames,
        })
    }

    /// Copies the audio out as one `Vec` per channel.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_buffers::PlanesBuf;
    ///
    /// let buf = PlanesBuf::from_mono(&[1i16, 2]);
    /// assert_eq!(buf.to_channels(), [[1, 2]]);
    /// ```
    #[must_use]
    pub fn to_channels(&self) -> Vec<Vec<S>> {
        self.as_planes().iter().map(|p| p.to_vec()).collect()
    }

    /// Returns a new buffer of the same shape, with `f` applied to every sample.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_buffers::PlanesBuf;
    ///
    /// let doubled = PlanesBuf::from_mono(&[1i16, 2]).map(|x| x * 2);
    /// assert_eq!(doubled.as_planes().plane(0), &[2, 4]);
    /// ```
    #[must_use]
    pub fn map<T: Sample>(&self, f: impl FnMut(S) -> T) -> PlanesBuf<T> {
        let mut data = Vec::with_capacity(self.channels.interleaved_len(self.frames));
        data.extend(self.as_planes().iter().flatten().copied().map(f));
        PlanesBuf {
            data,
            stride: self.frames.get(),
            channels: self.channels,
            frames: self.frames,
        }
    }

    /// Returns the number of channels.
    #[inline]
    #[must_use]
    pub const fn channels(&self) -> ChannelCount {
        self.channels
    }

    /// Returns the number of frames in every channel.
    #[inline]
    #[must_use]
    pub const fn frames(&self) -> Samples {
        self.frames
    }

    /// Returns `true` if the buffer has no frames.
    #[inline]
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.frames.is_zero()
    }

    /// Returns a view of the whole buffer.
    ///
    /// A buffer with no channels gives [`Planes::default`].
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_buffers::{ChannelCount, PlanesBuf};
    ///
    /// assert_eq!(PlanesBuf::from_mono(&[1i16]).as_planes().plane(0), [1]);
    ///
    /// let none = PlanesBuf::<i16>::new(ChannelCount::EMPTY);
    /// assert_eq!(none.as_planes().get_plane(0), None);
    /// ```
    #[inline]
    #[must_use]
    pub fn as_planes(&self) -> Planes<'_, S> {
        if self.channels == ChannelCount::EMPTY {
            return Planes::default();
        }
        Planes::spaced(&self.data, self.channels, self.frames, self.stride)
    }

    /// Returns a writable view of the whole buffer.
    ///
    /// You can change samples through it, but not the number of channels or frames.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_buffers::{ChannelCount, PlanesBuf};
    /// use tutti_units::Samples;
    ///
    /// let mut buf = PlanesBuf::<i16>::zero(ChannelCount::STEREO, Samples::new(1));
    /// buf.as_planes_mut().plane_mut(1)[0] = 9;
    /// assert_eq!(buf.to_channels(), [[0], [9]]);
    /// ```
    #[inline]
    #[must_use]
    pub fn as_planes_mut(&mut self) -> PlanesMut<'_, S> {
        if self.channels == ChannelCount::EMPTY {
            return PlanesMut::default();
        }
        PlanesMut::spaced(&mut self.data, self.channels, self.frames, self.stride)
    }

    /// Appends interleaved frames to the end of the buffer.
    ///
    /// The buffer allocates more than it needs, as `Vec` does. So appending many blocks takes time in
    /// proportion to their total length.
    ///
    /// # Errors
    ///
    /// Returns [`BufferError::WidthMismatch`] if `block` has a different number of channels. Nothing is
    /// appended then.
    ///
    /// # Examples
    ///
    /// A block with the wrong number of channels changes nothing:
    ///
    /// ```
    /// use tutti_buffers::{ChannelCount, Interleaved, PlanesBuf};
    ///
    /// let mut buf = PlanesBuf::<i16>::new(ChannelCount::STEREO);
    /// assert!(buf.append(Interleaved::mono(&[1])).is_err());
    /// buf.append(Interleaved::new(&[1, 2], ChannelCount::STEREO)?)?;
    /// assert_eq!(buf.to_channels(), [[1], [2]]);
    /// # Ok::<(), tutti_buffers::BufferError>(())
    /// ```
    pub fn append(&mut self, block: Interleaved<'_, S>) -> Result<(), BufferError> {
        crate::bounds::same_layout(block.channels(), self.channels)?;
        let old = self.frames;
        self.grow(block.frames());
        let new = self.frames;
        self.as_planes_mut()
            .slice_mut(old.get()..new.get())
            .deinterleave_from(block.samples())
            .map(|_| ())
    }

    /// Appends planar frames to the end of the buffer, channel `c` to channel `c`.
    ///
    /// # Errors
    ///
    /// The same as [`append`](Self::append).
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_buffers::{Planes, PlanesBuf};
    ///
    /// let mut buf = PlanesBuf::from_mono(&[1i16]);
    /// buf.append_planes(Planes::mono(&[2, 3]))?;
    /// assert_eq!(buf.as_planes().plane(0), &[1, 2, 3]);
    /// # Ok::<(), tutti_buffers::BufferError>(())
    /// ```
    pub fn append_planes(&mut self, planes: Planes<'_, S>) -> Result<(), BufferError> {
        crate::bounds::same_layout(planes.channels(), self.channels)?;
        let old = self.frames;
        self.grow(planes.frames());
        let new = self.frames;
        let mut dst = self.as_planes_mut();
        for (to, from) in dst.slice_mut(old.get()..new.get()).iter_mut().zip(planes) {
            to.copy_from_slice(from);
        }
        Ok(())
    }

    /// Adds `extra` frames to every channel, with unspecified values.
    fn grow(&mut self, extra: Samples) {
        let frames = self.frames + extra;
        if frames.get() > self.stride {
            self.widen(frames.get());
        }
        self.frames = frames;
    }

    /// Moves the channels apart, so that each has room for `needed` samples or more.
    fn widen(&mut self, needed: usize) {
        let channels = self.channels.count();
        let (old, frames) = (self.stride, self.frames.get());
        // The room that is already allocated, if it is enough, or else twice as much as before.
        let allocated = self.data.capacity().checked_div(channels).unwrap_or(0);
        let new = if allocated >= needed {
            allocated
        } else {
            needed.max(old.saturating_mul(2))
        };
        let len = channels.saturating_mul(new);
        self.data.reserve_exact(len - self.data.len());
        self.data.resize(len, S::SILENCE);
        // The last channel first, so none is overwritten before it is moved.
        for c in (1..channels).rev() {
            self.data.copy_within(c * old..c * old + frames, c * new);
        }
        self.stride = new;
    }

    /// The samples to add to `data` for room for `frames` more frames in every channel.
    fn missing(&self, frames: Samples) -> usize {
        self.channels
            .interleaved_len(self.frames + frames)
            .saturating_sub(self.data.len())
    }

    /// Makes room for `frames` more frames in every channel.
    ///
    /// The next [`append`](Self::append) of up to that many frames does not allocate. Do this before
    /// recording on a thread that must not allocate.
    ///
    /// # Panics
    ///
    /// Panics if the new capacity is more than `isize::MAX` bytes. The program aborts if the allocator
    /// fails; use [`try_reserve`](Self::try_reserve) to handle that.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_buffers::{Planes, PlanesBuf};
    /// use tutti_units::Samples;
    ///
    /// let mut take = PlanesBuf::from_mono(&[0.0f32]);
    /// take.reserve(Samples::new(512));
    /// take.append_planes(Planes::mono(&[0.0; 512]))?; // no allocation
    /// assert_eq!(take.frames(), Samples::new(513));
    /// # Ok::<(), tutti_buffers::BufferError>(())
    /// ```
    pub fn reserve(&mut self, frames: Samples) {
        self.data.reserve_exact(self.missing(frames));
    }

    /// Makes room for `frames` more frames, returning an error instead of aborting.
    ///
    /// Use it when the size comes from outside, such as a duration that a user typed.
    ///
    /// # Errors
    ///
    /// Returns [`TryReserveError`] if the capacity is too large or the allocator fails.
    ///
    /// # Examples
    ///
    /// An impossible size is an error, not a crash:
    ///
    /// ```
    /// use tutti_buffers::PlanesBuf;
    /// use tutti_units::Samples;
    ///
    /// let mut buf = PlanesBuf::from_mono(&[0.0f32]);
    /// assert!(buf.try_reserve(Samples::new(usize::MAX / 2)).is_err());
    /// assert!(buf.try_reserve(Samples::new(48_000)).is_ok());
    /// ```
    pub fn try_reserve(&mut self, frames: Samples) -> Result<(), TryReserveError> {
        self.data.try_reserve_exact(self.missing(frames))
    }
}
