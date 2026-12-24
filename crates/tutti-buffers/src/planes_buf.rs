//! [`PlanesBuf`], the owned form of [`Planes`].

use crate::{BufferError, ChannelCount, Interleaved, Planes, PlanesMut, Sample};
use alloc::collections::TryReserveError;
use alloc::vec;
use alloc::vec::Vec;
use core::fmt;
use tutti_units::Samples;

/// Owned planar audio: the samples of every channel in one allocation, channel after channel.
///
/// The owned form of [`Planes`], as `String` is of `str`: [`as_planes`](Self::as_planes) and
/// [`as_planes_mut`](Self::as_planes_mut) give the views. [`append`](Self::append) grows
/// the buffer as a `Vec` grows; call [`reserve`](Self::reserve) first and the append does not
/// allocate. After an append there may be unused room between the channels, so the
/// [`stride`](Planes::stride) of a view can be larger than its frame count. Mono is a `Vec<S>`, which a slice or [`Planes::mono`] views.
///
/// A buffer may have no channels, and then it has no frames to read.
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
    /// An empty buffer of `channels` channels.
    #[must_use]
    pub fn new(channels: ChannelCount) -> Self {
        Self {
            data: Vec::new(),
            stride: 0,
            channels,
            frames: Samples::ZERO,
        }
    }

    /// An empty buffer of `channels` channels with room for `capacity` frames in every channel.
    #[must_use]
    pub fn with_capacity(channels: ChannelCount, capacity: Samples) -> Self {
        Self {
            data: Vec::with_capacity(channels.interleaved_len(capacity)),
            stride: 0,
            channels,
            frames: Samples::ZERO,
        }
    }

    /// A buffer of `channels` channels holding `frames` frames of silence ([`Sample::SILENCE`]).
    ///
    /// # Panics
    ///
    /// If `channels` is empty and `frames` is not zero: no channel holds them.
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

    /// A buffer holding a copy of `planes`.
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

    /// A one-channel buffer holding a copy of `samples`.
    #[must_use]
    pub fn from_mono(samples: &[S]) -> Self {
        Self {
            data: samples.to_vec(),
            stride: samples.len(),
            channels: ChannelCount::MONO,
            frames: Samples::new(samples.len()),
        }
    }

    /// A buffer holding the frames of `block`, deinterleaved.
    #[must_use]
    pub fn from_interleaved(block: Interleaved<'_, S>) -> Self {
        let mut buf = Self::with_capacity(block.channels(), block.frames());
        // The buffer is the block's width, the one thing `append` refuses.
        let appended = buf.append(block);
        debug_assert!(appended.is_ok());
        buf
    }

    /// A buffer taking one `Vec` per channel, copied into one run.
    ///
    /// # Errors
    ///
    /// [`BufferError::Layout`] for more than `u16::MAX` channels and
    /// [`BufferError::RaggedPlane`] for a channel whose length differs from the first's.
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

    /// The buffer as `Vec`s, one per channel (copies).
    #[must_use]
    pub fn to_channels(&self) -> Vec<Vec<S>> {
        self.as_planes().iter().map(|p| p.to_vec()).collect()
    }

    /// A buffer of `f` applied to every sample, the same shape.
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

    /// The channel count.
    #[inline]
    #[must_use]
    pub const fn channels(&self) -> ChannelCount {
        self.channels
    }

    /// The frame count of every channel.
    #[inline]
    #[must_use]
    pub const fn frames(&self) -> Samples {
        self.frames
    }

    /// Whether there are no frames.
    #[inline]
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.frames.is_zero()
    }

    /// Every channel as one view. A buffer with no channels reads as [`Planes::default`].
    #[inline]
    #[must_use]
    pub fn as_planes(&self) -> Planes<'_, S> {
        if self.channels == ChannelCount::EMPTY {
            return Planes::default();
        }
        Planes::spaced(&self.data, self.channels, self.frames, self.stride)
    }

    /// Every channel as one writable view. The shape cannot change through it.
    #[inline]
    #[must_use]
    pub fn as_planes_mut(&mut self) -> PlanesMut<'_, S> {
        if self.channels == ChannelCount::EMPTY {
            return PlanesMut::default();
        }
        PlanesMut::spaced(&mut self.data, self.channels, self.frames, self.stride)
    }

    /// Appends the frames of `block`.
    ///
    /// Like a `Vec`, the buffer allocates more than it needs, so appending many blocks takes time
    /// proportional to their total length.
    ///
    /// # Errors
    ///
    /// [`BufferError::WidthMismatch`] if `block` is not [`channels`](Self::channels) wide. Nothing is
    /// appended then.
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

    /// Appends the frames of `planes`, plane `c` to channel `c`.
    ///
    /// # Errors
    ///
    /// As [`append`](Self::append).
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

    /// Reserves room for `frames` more frames in every channel, so the next
    /// [`append`](Self::append) of that many allocates nothing.
    ///
    /// # Panics
    ///
    /// If the new capacity exceeds `isize::MAX` bytes. Aborts if the allocator fails; use
    /// [`try_reserve`](Self::try_reserve) to handle that.
    pub fn reserve(&mut self, frames: Samples) {
        self.data.reserve_exact(self.missing(frames));
    }

    /// Reserves room for `frames` more frames in every channel, or reports that the allocator
    /// refused: the way to size a buffer from a caller's duration, where
    /// [`reserve`](Self::reserve) would abort the process.
    ///
    /// # Errors
    ///
    /// [`TryReserveError`] when the room cannot be had.
    pub fn try_reserve(&mut self, frames: Samples) -> Result<(), TryReserveError> {
        self.data.try_reserve_exact(self.missing(frames))
    }
}
