//! [`PlanesBuf`], the owned form of [`Planes`].

use crate::{BufferError, ChannelCount, Interleaved, Mono, Planes, PlanesMut, Sample};
use alloc::collections::TryReserveError;
use alloc::vec;
use alloc::vec::Vec;
use core::fmt;
use tutti_units::Samples;

/// Owned planar audio: one equal-length run per channel, in one allocation.
///
/// The owner of what [`Planes`] borrows, as `PathBuf` is of `Path`: [`as_planes`](Self::as_planes)
/// and [`as_planes_mut`](Self::as_planes_mut) give the views. The channels lie one after the
/// other (channel-major), `frames` samples each, so growing by [`append`](Self::append) lays the
/// channels out again; reserve the room first ([`reserve`](Self::reserve)) and the append
/// allocates nothing. Mono is a `Vec<S>`, which [`Mono`] views.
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
/// assert_eq!(buf.as_planes().plane(1).samples(), &[-0.5, -0.25]);
/// # Ok::<(), tutti_buffers::BufferError>(())
/// ```
#[derive(Clone)]
pub struct PlanesBuf<S: Sample = f32> {
    /// `layout` channels of `frames` samples each, channel after channel.
    data: Vec<S>,
    layout: ChannelCount,
    frames: Samples,
}

impl<S: Sample> PartialEq for PlanesBuf<S> {
    fn eq(&self, other: &Self) -> bool {
        self.layout == other.layout && self.frames == other.frames && self.data == other.data
    }
}

impl<S: Sample> fmt::Debug for PlanesBuf<S> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PlanesBuf")
            .field("layout", &self.layout)
            .field("frames", &self.frames)
            .finish_non_exhaustive()
    }
}

impl<S: Sample> PlanesBuf<S> {
    /// An empty buffer `layout` wide.
    #[must_use]
    pub fn new(layout: ChannelCount) -> Self {
        Self {
            data: Vec::new(),
            layout,
            frames: Samples::ZERO,
        }
    }

    /// An empty buffer `layout` wide with room for `capacity` frames in every channel.
    #[must_use]
    pub fn with_capacity(layout: ChannelCount, capacity: Samples) -> Self {
        Self {
            data: Vec::with_capacity(layout.interleaved_len(capacity)),
            layout,
            frames: Samples::ZERO,
        }
    }

    /// A buffer `layout` wide holding `frames` frames of silence ([`Sample::SILENCE`]).
    ///
    /// # Panics
    ///
    /// If `layout` is empty and `frames` is not zero: no channel holds them.
    #[must_use]
    pub fn zero(layout: ChannelCount, frames: Samples) -> Self {
        assert!(
            layout != ChannelCount::EMPTY || frames.is_zero(),
            "a buffer with no channels holds no frames"
        );
        Self {
            data: vec![S::SILENCE; layout.interleaved_len(frames)],
            layout,
            frames,
        }
    }

    /// A buffer holding a copy of `planes`.
    #[must_use]
    pub fn from_planes(planes: Planes<'_, S>) -> Self {
        let mut data = Vec::with_capacity(planes.channels().interleaved_len(planes.frames()));
        for plane in planes {
            data.extend_from_slice(plane.samples());
        }
        Self {
            data,
            layout: planes.channels(),
            frames: planes.frames(),
        }
    }

    /// A one-channel buffer holding a copy of `samples`.
    #[must_use]
    pub fn from_mono(samples: Mono<'_, S>) -> Self {
        Self {
            data: samples.samples().to_vec(),
            layout: ChannelCount::MONO,
            frames: samples.frames(),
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
            layout,
            frames,
        })
    }

    /// The buffer as `Vec`s, one per channel (copies).
    #[must_use]
    pub fn to_channels(&self) -> Vec<Vec<S>> {
        self.as_planes()
            .iter()
            .map(|p| p.samples().to_vec())
            .collect()
    }

    /// A buffer of `f` applied to every sample, the same shape.
    #[must_use]
    pub fn map<T: Sample>(&self, f: impl FnMut(S) -> T) -> PlanesBuf<T> {
        PlanesBuf {
            data: self.data.iter().copied().map(f).collect(),
            layout: self.layout,
            frames: self.frames,
        }
    }

    /// The channel count.
    #[inline]
    #[must_use]
    pub const fn channels(&self) -> ChannelCount {
        self.layout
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
        if self.layout == ChannelCount::EMPTY {
            return Planes::default();
        }
        Planes::flat(&self.data, self.layout, self.frames)
    }

    /// Every channel as one writable view. The shape cannot change through it.
    #[inline]
    #[must_use]
    pub fn as_planes_mut(&mut self) -> PlanesMut<'_, S> {
        if self.layout == ChannelCount::EMPTY {
            return PlanesMut::default();
        }
        PlanesMut::flat(&mut self.data, self.layout, self.frames)
    }

    /// Appends the frames of `block`.
    ///
    /// # Errors
    ///
    /// [`BufferError::WidthMismatch`] if `block` is not [`channels`](Self::channels) wide. Nothing is
    /// appended then.
    pub fn append(&mut self, block: Interleaved<'_, S>) -> Result<(), BufferError> {
        crate::bounds::same_layout(block.channels(), self.layout)?;
        let old = self.frames;
        self.grow(block.frames());
        let new = self.frames;
        self.as_planes_mut()
            .slice_mut(old..new)
            .deinterleave_from(block)
            .map(|_| ())
    }

    /// Appends the frames of `planes`, plane `c` to channel `c`.
    ///
    /// # Errors
    ///
    /// As [`append`](Self::append).
    pub fn append_planes(&mut self, planes: Planes<'_, S>) -> Result<(), BufferError> {
        crate::bounds::same_layout(planes.channels(), self.layout)?;
        let old = self.frames;
        self.grow(planes.frames());
        let new = self.frames;
        let mut dst = self.as_planes_mut();
        for (mut to, from) in dst.slice_mut(old..new).iter_mut().zip(planes) {
            to.samples_mut().copy_from_slice(from.samples());
        }
        Ok(())
    }

    /// Lays the channels out again with `extra` more frames each, the new ones silent.
    fn grow(&mut self, extra: Samples) {
        let (old, new) = (self.frames.get(), (self.frames + extra).get());
        let channels = self.layout.count();
        self.data.resize(channels * new, S::SILENCE);
        // Move each channel to its new offset, last first, so none is overwritten unread.
        for c in (1..channels).rev() {
            self.data.copy_within(c * old..(c + 1) * old, c * new);
            self.data[c * new + old..(c + 1) * new].fill(S::SILENCE);
        }
        if channels > 0 {
            self.data[old..new].fill(S::SILENCE);
        }
        self.frames += extra;
    }

    /// Reserves room for `frames` more frames in every channel, so the next
    /// [`append`](Self::append) of that many allocates nothing.
    pub fn reserve(&mut self, frames: Samples) {
        self.data.reserve_exact(self.layout.interleaved_len(frames));
    }

    /// Reserves room for `frames` more frames in every channel, or reports that the allocator
    /// refused: the way to size a buffer from a caller's duration, where
    /// [`reserve`](Self::reserve) would abort the process.
    ///
    /// # Errors
    ///
    /// [`TryReserveError`] when the room cannot be had.
    pub fn try_reserve(&mut self, frames: Samples) -> Result<(), TryReserveError> {
        self.data
            .try_reserve_exact(self.layout.interleaved_len(frames))
    }
}
