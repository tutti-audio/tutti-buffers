//! [`Interleaved`] and [`InterleavedMut`]: views of interleaved audio.

use crate::ChannelCount;
use crate::{BufferError, Sample, bounds};
use core::fmt;
use core::ops::{Range, RangeBounds};
use tutti_units::Samples;

/// A view of interleaved audio: one slice that holds frame after frame.
///
/// A stereo slice reads left, right, left, right. Sound devices and most audio files use this order.
/// To process one channel at a time, use [`Planes`](crate::Planes) instead.
///
/// # Examples
///
/// Three stereo frames:
///
/// ```
/// use tutti_buffers::{ChannelCount, Interleaved};
/// use tutti_units::Samples;
///
/// let data = [0.1f32, 0.2, 0.3, 0.4, 0.5, 0.6];
/// let view = Interleaved::new(&data, ChannelCount::STEREO)?;
/// assert_eq!(view.frames(), Samples::new(3));
/// assert_eq!(view.frame(1), &[0.3, 0.4]);
/// # Ok::<(), tutti_buffers::BufferError>(())
/// ```
///
/// Positions and ranges count frames, not samples:
///
/// ```
/// # use tutti_buffers::{ChannelCount, Interleaved};
/// # let data = [0.1f32, 0.2, 0.3, 0.4, 0.5, 0.6];
/// # let view = Interleaved::new(&data, ChannelCount::STEREO)?;
/// assert_eq!(view.slice(1..3).samples(), &[0.3, 0.4, 0.5, 0.6]);
/// assert_eq!(view.iter().len(), 3);
/// # Ok::<(), tutti_buffers::BufferError>(())
/// ```
///
/// # Performance
///
/// [`new`](Self::new) checks the slice once, but methods such as [`frame`](Self::frame) check their
/// index on each call. In a loop over every sample, take [`samples`](Self::samples) once and index it
/// yourself.
#[derive(Clone, Copy, PartialEq)]
pub struct Interleaved<'a, S: Sample = f32> {
    data: &'a [S],
    channels: ChannelCount,
}

impl<'a, S: Sample> Interleaved<'a, S> {
    /// Creates a one-channel view of `data`.
    ///
    /// Any slice is valid for one channel, so this cannot fail.
    ///
    /// # Examples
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

    /// Creates a view of `data` as frames of `channels` channels.
    ///
    /// # Errors
    ///
    /// Returns [`BufferError::PartialFrame`] if `data` ends in the middle of a frame. With
    /// [`ChannelCount::EMPTY`], any `data` that is not empty does.
    ///
    /// # Examples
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

    /// Returns the number of channels in each frame.
    #[inline]
    #[must_use]
    pub const fn channels(&self) -> ChannelCount {
        self.channels
    }

    /// Returns the number of frames, not samples.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_buffers::{ChannelCount, Interleaved};
    ///
    /// let view = Interleaved::new(&[0i16; 8], ChannelCount::STEREO)?;
    /// assert_eq!(view.frames().get(), 4);
    /// # Ok::<(), tutti_buffers::BufferError>(())
    /// ```
    #[inline]
    #[must_use]
    pub const fn frames(&self) -> Samples {
        self.channels.from_interleaved_len(self.data.len())
    }

    /// Returns `true` if the view has no frames.
    #[inline]
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.data.is_empty()
    }

    /// Returns the whole slice of samples, still interleaved.
    ///
    /// This is what encoders and device callbacks take.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_buffers::{ChannelCount, Interleaved};
    ///
    /// let view = Interleaved::new(&[1i16, 2, 3, 4], ChannelCount::STEREO)?;
    /// assert_eq!(view.frames().get(), 2); // two frames...
    /// assert_eq!(view.samples().len(), 4); // ...of two samples each
    /// # Ok::<(), tutti_buffers::BufferError>(())
    /// ```
    #[inline]
    #[must_use]
    pub const fn samples(&self) -> &'a [S] {
        self.data
    }

    /// Returns a view of a range of frames.
    ///
    /// # Panics
    ///
    /// Panics if the range is out of bounds. [`get_slice`](Self::get_slice) returns `None` instead.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_buffers::Interleaved;
    ///
    /// let view = Interleaved::mono(&[1i16, 2, 3, 4]);
    /// assert_eq!(view.slice(2..).samples(), &[3, 4]);
    /// ```
    #[inline]
    #[must_use]
    #[track_caller]
    pub fn slice(&self, frames: impl RangeBounds<usize>) -> Interleaved<'a, S> {
        let r = bounds::slice(frames, self.frames());
        self.run(&r)
    }

    /// Returns a view of a range of frames, or `None` if the range is out of bounds.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_buffers::Interleaved;
    ///
    /// let view = Interleaved::mono(&[1i16, 2, 3, 4]);
    /// assert!(view.get_slice(2..5).is_none());
    /// ```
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

    /// Splits the view in two at frame `at`.
    ///
    /// The first part holds frames `0..at`, and the second holds the rest.
    ///
    /// # Panics
    ///
    /// Panics if `at` is greater than [`frames`](Self::frames).
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_buffers::Interleaved;
    ///
    /// let (head, tail) = Interleaved::mono(&[1i16, 2, 3]).split_at(1);
    /// assert_eq!((head.samples(), tail.samples()), (&[1i16][..], &[2i16, 3][..]));
    /// ```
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

    /// Returns frame `i`, one sample per channel.
    ///
    /// # Panics
    ///
    /// Panics if `i` is not less than [`frames`](Self::frames).
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_buffers::{ChannelCount, Interleaved};
    ///
    /// let view = Interleaved::new(&[1i16, -1, 2, -2], ChannelCount::STEREO)?;
    /// assert_eq!(view.frame(1), &[2, -2]);
    /// # Ok::<(), tutti_buffers::BufferError>(())
    /// ```
    #[inline]
    #[must_use]
    #[track_caller]
    pub fn frame(&self, i: usize) -> &'a [S] {
        let i = bounds::index(i, self.frames());
        let start = i * self.channels.count();
        &self.data[start..start + self.channels.count()]
    }

    /// Returns frame `i`, or `None` if there is no such frame.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_buffers::Interleaved;
    ///
    /// let view = Interleaved::mono(&[1i16, 2]);
    /// assert_eq!(view.get_frame(1), Some(&[2i16][..]));
    /// assert_eq!(view.get_frame(2), None); // one past the end
    /// ```
    #[inline]
    #[must_use]
    pub fn get_frame(&self, i: usize) -> Option<&'a [S]> {
        if i >= self.frames().get() {
            return None;
        }
        let start = i * self.channels.count();
        self.data.get(start..start + self.channels.count())
    }

    /// Returns an iterator over the frames.
    ///
    /// Each item is a slice with one sample per channel, as from [`chunks_exact`].
    ///
    /// [`chunks_exact`]: slice::chunks_exact
    ///
    /// # Examples
    ///
    /// The loudest left and right samples:
    ///
    /// ```
    /// use tutti_buffers::{ChannelCount, Interleaved};
    ///
    /// let view = Interleaved::new(&[0.5f32, 0.25, -0.75, 1.0], ChannelCount::STEREO)?;
    /// let mut peak = [0.0f32; 2];
    /// for frame in view.iter() {
    ///     peak = [peak[0].max(frame[0].abs()), peak[1].max(frame[1].abs())];
    /// }
    /// assert_eq!(peak, [0.75, 1.0]);
    /// # Ok::<(), tutti_buffers::BufferError>(())
    /// ```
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

/// A writable view of interleaved audio.
///
/// It works like [`Interleaved`]. It is a separate type because a `&mut` borrow cannot be copied, as
/// the read-only view can.
///
/// # Examples
///
/// Fill every sample:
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
    /// Creates a writable one-channel view of `data`. This cannot fail.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_buffers::InterleavedMut;
    ///
    /// let mut data = [0i16; 3];
    /// InterleavedMut::mono(&mut data).frame_mut(2)[0] = 9;
    /// assert_eq!(data, [0, 0, 9]);
    /// ```
    #[inline]
    #[must_use]
    pub const fn mono(data: &'a mut [S]) -> Self {
        Self {
            data,
            channels: ChannelCount::MONO,
        }
    }

    /// Creates a writable view of `data` as frames of `channels` channels.
    ///
    /// # Errors
    ///
    /// The same as [`Interleaved::new`].
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_buffers::{ChannelCount, InterleavedMut};
    ///
    /// let mut data = [0i16; 3];
    /// assert!(InterleavedMut::new(&mut data, ChannelCount::STEREO).is_err()); // a frame and a half
    /// ```
    #[inline]
    pub fn new(data: &'a mut [S], channels: ChannelCount) -> Result<Self, BufferError> {
        bounds::whole_frames(data.len(), channels)?;
        Ok(Self { data, channels })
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
    pub const fn frames(&self) -> Samples {
        self.as_interleaved().frames()
    }

    /// Returns `true` if the view has no frames.
    #[inline]
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.as_interleaved().is_empty()
    }

    /// Returns the whole slice of samples, still interleaved.
    #[inline]
    #[must_use]
    pub const fn samples(&self) -> &[S] {
        self.data
    }

    /// Returns the whole slice of samples, writable.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_buffers::InterleavedMut;
    ///
    /// let mut data = [1.0f32, -1.0];
    /// let mut view = InterleavedMut::mono(&mut data);
    /// view.samples_mut().iter_mut().for_each(|x| *x *= 0.5);
    /// assert_eq!(view.samples(), &[0.5, -0.5]);
    /// ```
    #[inline]
    #[must_use]
    pub const fn samples_mut(&mut self) -> &mut [S] {
        self.data
    }

    /// Turns the view back into its slice, keeping the original lifetime.
    ///
    /// # Examples
    ///
    /// The slice can be returned from a function after the view is gone:
    ///
    /// ```
    /// use tutti_buffers::InterleavedMut;
    ///
    /// fn raw(data: &mut [i16]) -> &mut [i16] {
    ///     InterleavedMut::mono(data).into_samples_mut()
    /// }
    ///
    /// let mut data = [0i16];
    /// raw(&mut data)[0] = 1;
    /// assert_eq!(data, [1]);
    /// ```
    #[inline]
    #[must_use]
    pub const fn into_samples_mut(self) -> &'a mut [S] {
        self.data
    }

    /// Returns a read-only view of the same audio.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_buffers::InterleavedMut;
    ///
    /// let mut data = [1i16, 2];
    /// let view = InterleavedMut::mono(&mut data);
    /// let read_only = view.as_interleaved();
    /// let copy = read_only; // the read-only view is `Copy`
    /// assert_eq!(copy.samples(), read_only.samples());
    /// ```
    #[inline]
    #[must_use]
    pub const fn as_interleaved(&self) -> Interleaved<'_, S> {
        Interleaved {
            data: self.data,
            channels: self.channels,
        }
    }

    /// Returns a shorter-lived writable view, so that you can pass it on and use this one again.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_buffers::InterleavedMut;
    ///
    /// fn silence(mut view: InterleavedMut<'_>) {
    ///     view.samples_mut().fill(0.0);
    /// }
    ///
    /// let mut data = [1.0f32; 4];
    /// let mut view = InterleavedMut::mono(&mut data);
    /// silence(view.reborrow());
    /// assert_eq!(view.samples(), &[0.0; 4]);
    /// ```
    #[inline]
    #[must_use]
    pub const fn reborrow(&mut self) -> InterleavedMut<'_, S> {
        InterleavedMut {
            data: self.data,
            channels: self.channels,
        }
    }

    /// Returns a read-only view of a range of frames.
    ///
    /// # Panics
    ///
    /// Panics if the range is out of bounds.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_buffers::InterleavedMut;
    ///
    /// let mut data = [1i16, 2, 3];
    /// let view = InterleavedMut::mono(&mut data);
    /// assert_eq!(view.slice(..2).samples(), &[1, 2]);
    /// assert!(view.get_slice(..4).is_none()); // there are three frames
    /// ```
    #[inline]
    #[must_use]
    #[track_caller]
    pub fn slice(&self, frames: impl RangeBounds<usize>) -> Interleaved<'_, S> {
        self.as_interleaved().slice(frames)
    }

    /// Returns a read-only view of a range of frames, or `None` if the range is out of bounds.
    ///
    /// [`slice`](Self::slice) has an example of both.
    #[inline]
    #[must_use]
    pub fn get_slice(&self, frames: impl RangeBounds<usize>) -> Option<Interleaved<'_, S>> {
        self.as_interleaved().get_slice(frames)
    }

    /// Returns a writable view of a range of frames.
    ///
    /// # Panics
    ///
    /// Panics if the range is out of bounds.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_buffers::InterleavedMut;
    ///
    /// let mut data = [1i16; 4];
    /// InterleavedMut::mono(&mut data).slice_mut(2..).samples_mut().fill(0);
    /// assert_eq!(data, [1, 1, 0, 0]);
    /// ```
    #[inline]
    #[must_use]
    #[track_caller]
    pub fn slice_mut(&mut self, frames: impl RangeBounds<usize>) -> InterleavedMut<'_, S> {
        let r = bounds::slice(frames, self.frames());
        self.run_mut(&r)
    }

    /// Returns a writable view of a range of frames, or `None` if the range is out of bounds.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_buffers::InterleavedMut;
    ///
    /// let mut data = [1i16, 2];
    /// let mut view = InterleavedMut::mono(&mut data);
    /// assert!(view.get_slice_mut(1..3).is_none());
    /// view.get_slice_mut(1..).unwrap().samples_mut()[0] = 0;
    /// assert_eq!(data, [1, 0]);
    /// ```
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

    /// Splits the view into two writable parts at frame `at`.
    ///
    /// # Panics
    ///
    /// Panics if `at` is greater than [`frames`](Self::frames).
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_buffers::InterleavedMut;
    ///
    /// let mut data = [0i16; 4];
    /// let mut view = InterleavedMut::mono(&mut data);
    /// let (mut head, mut tail) = view.split_at_mut(1);
    /// head.samples_mut().fill(1);
    /// tail.samples_mut().fill(2);
    /// assert_eq!(data, [1, 2, 2, 2]);
    /// ```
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

    /// Returns frame `i`, one sample per channel.
    ///
    /// # Panics
    ///
    /// Panics if `i` is not less than [`frames`](Self::frames).
    ///
    /// # Examples
    ///
    /// The second frame of a stereo view, and one past the end:
    ///
    /// ```
    /// use tutti_buffers::{ChannelCount, InterleavedMut};
    ///
    /// let mut data = [1i16, -1, 2, -2];
    /// let view = InterleavedMut::new(&mut data, ChannelCount::STEREO)?;
    /// assert_eq!(view.frame(1), &[2, -2]);
    /// assert_eq!(view.get_frame(2), None);
    /// # Ok::<(), tutti_buffers::BufferError>(())
    /// ```
    #[inline]
    #[must_use]
    #[track_caller]
    pub fn frame(&self, i: usize) -> &[S] {
        self.as_interleaved().frame(i)
    }

    /// Returns frame `i`, or `None` if there is no such frame.
    ///
    /// It behaves as [`Interleaved::get_frame`] does.
    ///
    /// See [`frame`](Self::frame) for an example.
    #[inline]
    #[must_use]
    pub fn get_frame(&self, i: usize) -> Option<&[S]> {
        self.as_interleaved().get_frame(i)
    }

    /// Returns frame `i`, writable.
    ///
    /// # Panics
    ///
    /// Panics if `i` is not less than [`frames`](Self::frames).
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_buffers::{ChannelCount, InterleavedMut};
    ///
    /// let mut data = [0i16; 4];
    /// InterleavedMut::new(&mut data, ChannelCount::STEREO)?.frame_mut(1).copy_from_slice(&[5, 6]);
    /// assert_eq!(data, [0, 0, 5, 6]);
    /// # Ok::<(), tutti_buffers::BufferError>(())
    /// ```
    #[inline]
    #[must_use]
    #[track_caller]
    pub fn frame_mut(&mut self, i: usize) -> &mut [S] {
        let i = bounds::index(i, self.frames());
        let start = i * self.channels.count();
        let channels = self.channels.count();
        &mut self.data[start..start + channels]
    }

    /// Returns frame `i`, writable, or `None` if there is no such frame.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_buffers::InterleavedMut;
    ///
    /// let mut data = [1i16, 2];
    /// let mut view = InterleavedMut::mono(&mut data);
    /// assert!(view.get_frame_mut(2).is_none());
    /// view.get_frame_mut(0).unwrap()[0] = 7;
    /// assert_eq!(data, [7, 2]);
    /// ```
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

    /// Returns an iterator over the frames.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_buffers::{ChannelCount, InterleavedMut};
    ///
    /// let mut data = [1i16, 2, 3, 4];
    /// let view = InterleavedMut::new(&mut data, ChannelCount::STEREO)?;
    /// assert_eq!(view.iter().last(), Some(&[3i16, 4][..]));
    /// # Ok::<(), tutti_buffers::BufferError>(())
    /// ```
    #[inline]
    pub fn iter(&self) -> core::slice::ChunksExact<'_, S> {
        self.as_interleaved().iter()
    }

    /// Returns an iterator over the frames, writable.
    ///
    /// # Examples
    ///
    /// Swap left and right:
    ///
    /// ```
    /// use tutti_buffers::{ChannelCount, InterleavedMut};
    ///
    /// let mut data = [1i16, 2, 3, 4];
    /// let mut view = InterleavedMut::new(&mut data, ChannelCount::STEREO)?;
    /// view.iter_mut().for_each(|frame| frame.swap(0, 1));
    /// assert_eq!(data, [2, 1, 4, 3]);
    /// # Ok::<(), tutti_buffers::BufferError>(())
    /// ```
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
