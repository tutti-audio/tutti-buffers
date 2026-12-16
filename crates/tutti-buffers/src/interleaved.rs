//! [`Interleaved`] and [`InterleavedMut`]: views of interleaved audio.

use crate::ChannelCount;
use crate::{BufferError, Sample, bounds};
use core::fmt;
use core::ops::{Range, RangeBounds};
use tutti_units::Samples;

/// A view of interleaved audio: a slice of whole frames, together with the number of channels
/// in each.
///
/// Lengths, ranges and indices on this type count frames, not samples.
/// [`new`](Self::new) checks that the slice is a whole number of frames, and no later call
/// checks again. A view with [`ChannelCount::EMPTY`] has no samples and no frames.
///
/// # Performance
///
/// For a per-sample loop, take the raw slice once with [`samples`](Self::samples) and the
/// channel count with [`channels`](Self::channels)`.count()`, and index them directly. The
/// view's own methods check bounds on each call.
///
/// ```
/// use tutti_buffers::Interleaved;
/// use tutti_units::Samples;
/// use tutti_buffers::ChannelCount;
///
/// let data = [0.1f32, 0.2, 0.3, 0.4, 0.5, 0.6]; // three stereo frames
/// let buf = Interleaved::new(&data, ChannelCount::STEREO)?;
/// assert_eq!(buf.frames(), Samples::new(3));
/// assert_eq!(buf.frame(1), &[0.3, 0.4]);
/// assert_eq!(buf.slice(1..3).samples(), &[0.3, 0.4, 0.5, 0.6]);
/// assert_eq!(buf.iter().len(), 3);
/// assert!(Interleaved::new(&data[..5], ChannelCount::STEREO).is_err());
/// # Ok::<(), tutti_buffers::BufferError>(())
/// ```
#[derive(Clone, Copy, PartialEq)]
pub struct Interleaved<'a, S: Sample = f32> {
    data: &'a [S],
    channels: ChannelCount,
}

impl<'a, S: Sample> Interleaved<'a, S> {
    /// Wraps `data` as one channel: any slice is a valid one-channel view, so this cannot fail.
    ///
    /// ```
    /// use tutti_buffers::Interleaved;
    ///
    /// let view = Interleaved::mono(&[0.1f32, 0.2, 0.3]);
    /// assert_eq!(view.frames().get(), 3);
    /// ```
    #[inline]
    #[must_use]
    pub const fn mono(data: &'a [S]) -> Self {
        Self {
            data,
            channels: ChannelCount::MONO,
        }
    }

    /// Wraps `data` as frames of `channels` channels.
    ///
    /// # Errors
    ///
    /// [`BufferError::PartialFrame`] if `data` ends mid-frame, which is any non-empty `data`
    /// for [`ChannelCount::EMPTY`]. Nothing is truncated.
    ///
    /// ```
    /// use tutti_buffers::{ChannelCount, Interleaved};
    ///
    /// let view = Interleaved::new(&[0.0f32; 6], ChannelCount::from(3))?;
    /// assert_eq!(view.frames().get(), 2);
    /// assert!(Interleaved::new(&[0.0f32; 5], ChannelCount::from(3)).is_err());
    /// # Ok::<(), tutti_buffers::BufferError>(())
    /// ```
    #[inline]
    pub fn new(data: &'a [S], channels: ChannelCount) -> Result<Self, BufferError> {
        bounds::whole_frames(data.len(), channels)?;
        Ok(Self { data, channels })
    }

    /// Returns the width these frames carry.
    #[inline]
    #[must_use]
    pub const fn channels(&self) -> ChannelCount {
        self.channels
    }

    /// Returns the frame count, not the sample count.
    #[inline]
    #[must_use]
    pub const fn frames(&self) -> Samples {
        self.channels.from_interleaved_len(self.data.len())
    }

    /// Returns whether there are no frames.
    #[inline]
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.data.is_empty()
    }

    /// Returns the flat interleaved samples: what encoders, ring buffers and
    /// device callbacks want.
    #[inline]
    #[must_use]
    pub const fn samples(&self) -> &'a [S] {
        self.data
    }

    /// Returns the sub-run covering a frame range; the stride is applied here,
    /// once.
    ///
    /// # Panics
    ///
    /// If the range is out of bounds ([`get_slice`](Self::get_slice) is the
    /// form that returns `None`).
    #[inline]
    #[must_use]
    #[track_caller]
    pub fn slice(&self, frames: impl RangeBounds<usize>) -> Interleaved<'a, S> {
        let r = bounds::slice(frames, self.frames());
        self.run(&r)
    }

    /// Returns the sub-run covering a frame range, or `None` if the range is
    /// out of bounds.
    #[inline]
    #[must_use]
    pub fn get_slice(&self, frames: impl RangeBounds<usize>) -> Option<Interleaved<'a, S>> {
        bounds::get(frames, self.frames()).map(|r| self.run(&r))
    }

    /// The sub-run of an in-bounds frame range.
    fn run(&self, r: &Range<usize>) -> Interleaved<'a, S> {
        let start = r.start * self.channels.count();
        let end = r.end * self.channels.count();
        Interleaved {
            data: &self.data[start..end],
            channels: self.channels,
        }
    }

    /// Splits into the first `at` frames and the rest.
    ///
    /// # Panics
    ///
    /// If `at` is past [`frames`](Self::frames).
    #[inline]
    #[must_use]
    #[track_caller]
    pub fn split_at(&self, at: usize) -> (Interleaved<'a, S>, Interleaved<'a, S>) {
        let at = bounds::split(at, self.frames());
        let (a, b) = self.data.split_at(at * self.channels.count());
        let layout = self.channels;
        (
            Interleaved {
                data: a,
                channels: layout,
            },
            Interleaved {
                data: b,
                channels: layout,
            },
        )
    }

    /// Returns one frame, by frame index.
    ///
    /// # Panics
    ///
    /// If `i` is not below [`frames`](Self::frames).
    #[inline]
    #[must_use]
    #[track_caller]
    pub fn frame(&self, i: usize) -> &'a [S] {
        let i = bounds::index(i, self.frames());
        let start = i * self.channels.count();
        &self.data[start..start + self.channels.count()]
    }

    /// Returns one frame, by frame index, or `None` past the end.
    #[inline]
    #[must_use]
    pub fn get_frame(&self, i: usize) -> Option<&'a [S]> {
        if i >= self.frames().get() {
            return None;
        }
        let start = i * self.channels.count();
        self.data.get(start..start + self.channels.count())
    }

    /// Iterates frame by frame; each item is [`channels`](Self::channels)`.count()`
    /// long.
    #[inline]
    pub fn iter(&self) -> core::slice::ChunksExact<'a, S> {
        // A view of no channels holds no samples, so any chunk width yields no frame.
        self.data.chunks_exact(self.channels.count().max(1))
    }
}

impl<S: Sample> fmt::Debug for Interleaved<'_, S> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Interleaved")
            .field("frames", &self.frames())
            .field("channels", &self.channels)
            .finish()
    }
}

impl<S: Sample> AsRef<[S]> for Interleaved<'_, S> {
    #[inline]
    fn as_ref(&self) -> &[S] {
        self.data
    }
}

impl<'a, S: Sample> From<InterleavedMut<'a, S>> for Interleaved<'a, S> {
    #[inline]
    fn from(view: InterleavedMut<'a, S>) -> Self {
        Self {
            data: view.data,
            channels: view.channels,
        }
    }
}

impl<'a, S: Sample> IntoIterator for Interleaved<'a, S> {
    type Item = &'a [S];
    type IntoIter = core::slice::ChunksExact<'a, S>;

    #[inline]
    fn into_iter(self) -> core::slice::ChunksExact<'a, S> {
        self.iter()
    }
}

/// A mutable view of interleaved audio; see [`Interleaved`].
///
/// It is a separate type because a `&mut` borrow cannot be `Copy`, and the read-only view is
/// passed around freely.
///
/// ```
/// use tutti_buffers::{ChannelCount, InterleavedMut};
///
/// let mut data = [0.0f32; 4];
/// let mut view = InterleavedMut::new(&mut data, ChannelCount::STEREO)?;
/// view.samples_mut().fill(0.5);
/// assert_eq!(data, [0.5; 4]);
/// # Ok::<(), tutti_buffers::BufferError>(())
/// ```
pub struct InterleavedMut<'a, S: Sample = f32> {
    data: &'a mut [S],
    channels: ChannelCount,
}

impl<'a, S: Sample> InterleavedMut<'a, S> {
    /// Wraps `data` as one writable channel: any slice is a valid one-channel view, so this
    /// cannot fail.
    #[inline]
    #[must_use]
    pub const fn mono(data: &'a mut [S]) -> Self {
        Self {
            data,
            channels: ChannelCount::MONO,
        }
    }

    /// Wraps `data` as writable frames of `channels` channels.
    ///
    /// # Errors
    ///
    /// The same as [`Interleaved::new`].
    #[inline]
    pub fn new(data: &'a mut [S], channels: ChannelCount) -> Result<Self, BufferError> {
        bounds::whole_frames(data.len(), channels)?;
        Ok(Self { data, channels })
    }

    /// Returns the width these frames carry.
    #[inline]
    #[must_use]
    pub const fn channels(&self) -> ChannelCount {
        self.channels
    }

    /// Returns the frame count, not the sample count.
    #[inline]
    #[must_use]
    pub const fn frames(&self) -> Samples {
        self.as_interleaved().frames()
    }

    /// Returns whether there are no frames.
    #[inline]
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.as_interleaved().is_empty()
    }

    /// Returns the flat interleaved samples.
    #[inline]
    #[must_use]
    pub const fn samples(&self) -> &[S] {
        self.data
    }

    /// Returns the flat interleaved samples, mutably.
    #[inline]
    #[must_use]
    pub const fn samples_mut(&mut self) -> &mut [S] {
        self.data
    }

    /// Consumes the view into its flat samples, for the view's whole lifetime.
    #[inline]
    #[must_use]
    pub const fn into_samples_mut(self) -> &'a mut [S] {
        self.data
    }

    /// Reborrows as a read-only view.
    #[inline]
    #[must_use]
    pub const fn as_interleaved(&self) -> Interleaved<'_, S> {
        Interleaved {
            data: self.data,
            channels: self.channels,
        }
    }

    /// Reborrows for a shorter lifetime, so the view can be passed on and used
    /// again.
    #[inline]
    #[must_use]
    pub const fn reborrow(&mut self) -> InterleavedMut<'_, S> {
        InterleavedMut {
            data: self.data,
            channels: self.channels,
        }
    }

    /// Returns the sub-run covering a frame range, read-only.
    ///
    /// # Panics
    ///
    /// If the range is out of bounds.
    #[inline]
    #[must_use]
    #[track_caller]
    pub fn slice(&self, frames: impl RangeBounds<usize>) -> Interleaved<'_, S> {
        self.as_interleaved().slice(frames)
    }

    /// Returns the sub-run covering a frame range, read-only, or `None` if the
    /// range is out of bounds.
    #[inline]
    #[must_use]
    pub fn get_slice(&self, frames: impl RangeBounds<usize>) -> Option<Interleaved<'_, S>> {
        self.as_interleaved().get_slice(frames)
    }

    /// Returns the writable sub-run covering a frame range.
    ///
    /// # Panics
    ///
    /// If the range is out of bounds.
    #[inline]
    #[must_use]
    #[track_caller]
    pub fn slice_mut(&mut self, frames: impl RangeBounds<usize>) -> InterleavedMut<'_, S> {
        let r = bounds::slice(frames, self.frames());
        self.run_mut(&r)
    }

    /// Returns the writable sub-run covering a frame range, or `None` if the
    /// range is out of bounds.
    #[inline]
    #[must_use]
    pub fn get_slice_mut(
        &mut self,
        frames: impl RangeBounds<usize>,
    ) -> Option<InterleavedMut<'_, S>> {
        bounds::get(frames, self.frames()).map(|r| self.run_mut(&r))
    }

    /// The writable sub-run of an in-bounds frame range.
    fn run_mut(&mut self, r: &Range<usize>) -> InterleavedMut<'_, S> {
        let start = r.start * self.channels.count();
        let end = r.end * self.channels.count();
        InterleavedMut {
            data: &mut self.data[start..end],
            channels: self.channels,
        }
    }

    /// Splits into the first `at` frames and the rest, two disjoint views.
    ///
    /// # Panics
    ///
    /// If `at` is past [`frames`](Self::frames).
    #[inline]
    #[must_use]
    #[track_caller]
    pub fn split_at_mut(&mut self, at: usize) -> (InterleavedMut<'_, S>, InterleavedMut<'_, S>) {
        let at = bounds::split(at, self.frames());
        let layout = self.channels;
        let (a, b) = self.data.split_at_mut(at * layout.count());
        (
            InterleavedMut {
                data: a,
                channels: layout,
            },
            InterleavedMut {
                data: b,
                channels: layout,
            },
        )
    }

    /// Returns one frame, by frame index.
    ///
    /// # Panics
    ///
    /// If `i` is not below [`frames`](Self::frames).
    #[inline]
    #[must_use]
    #[track_caller]
    pub fn frame(&self, i: usize) -> &[S] {
        self.as_interleaved().frame(i)
    }

    /// Returns one frame, by frame index, or `None` past the end.
    #[inline]
    #[must_use]
    pub fn get_frame(&self, i: usize) -> Option<&[S]> {
        self.as_interleaved().get_frame(i)
    }

    /// Returns one frame mutably, by frame index.
    ///
    /// # Panics
    ///
    /// If `i` is not below [`frames`](Self::frames).
    #[inline]
    #[must_use]
    #[track_caller]
    pub fn frame_mut(&mut self, i: usize) -> &mut [S] {
        let i = bounds::index(i, self.frames());
        let start = i * self.channels.count();
        let channels = self.channels.count();
        &mut self.data[start..start + channels]
    }

    /// Returns one frame mutably, by frame index, or `None` past the end.
    #[inline]
    #[must_use]
    pub fn get_frame_mut(&mut self, i: usize) -> Option<&mut [S]> {
        if i >= self.frames().get() {
            return None;
        }
        let start = i * self.channels.count();
        let end = start + self.channels.count();
        self.data.get_mut(start..end)
    }

    /// Iterates frame by frame; each item is [`channels`](Self::channels)`.count()`
    /// long.
    #[inline]
    pub fn iter(&self) -> core::slice::ChunksExact<'_, S> {
        self.as_interleaved().iter()
    }

    /// Iterates frame by frame, mutably; each item is
    /// [`channels`](Self::channels)`.count()` long.
    #[inline]
    pub fn iter_mut(&mut self) -> core::slice::ChunksExactMut<'_, S> {
        let channels = self.channels.count().max(1);
        self.data.chunks_exact_mut(channels)
    }
}

impl<S: Sample> fmt::Debug for InterleavedMut<'_, S> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("InterleavedMut")
            .field("frames", &self.frames())
            .field("channels", &self.channels)
            .finish()
    }
}

impl<S: Sample> AsRef<[S]> for InterleavedMut<'_, S> {
    #[inline]
    fn as_ref(&self) -> &[S] {
        self.data
    }
}

impl<S: Sample> AsMut<[S]> for InterleavedMut<'_, S> {
    #[inline]
    fn as_mut(&mut self) -> &mut [S] {
        self.data
    }
}
