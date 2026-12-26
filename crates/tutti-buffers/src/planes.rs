//! [`Planes`] and [`PlanesMut`]: views of planar audio.

use crate::{BufferError, ChannelCount, Sample, bounds, sample};
use core::fmt;
use core::iter::FusedIterator;
use core::ops::{Range, RangeBounds};
use tutti_units::{Db, Samples};

/// The samples `channels` planes of `frames` frames, `stride` frames apart, span: the last plane
/// ends at `frames`, with no padding after it. No channels span nothing.
///
/// # Errors
///
/// [`BufferError::Stride`] for a stride below the frame count, where planes would overlap.
fn span(channels: ChannelCount, frames: Samples, stride: Samples) -> Result<usize, BufferError> {
    if channels == ChannelCount::EMPTY {
        return Ok(0);
    }
    if stride < frames {
        return Err(BufferError::Stride { stride, frames });
    }
    Ok((channels.count() - 1)
        .saturating_mul(stride.get())
        .saturating_add(frames.get()))
}

/// Checks that `len` samples are at least the `needed` ones.
fn check_len(len: usize, needed: usize) -> Result<(), BufferError> {
    if len >= needed {
        Ok(())
    } else {
        Err(BufferError::PlanesLen { len, needed })
    }
}

/// The samples a view over a frame range of planes spans: its first plane starts `start`
/// frames in and every plane covers `frames`.
fn sub_span(channels: ChannelCount, stride: usize, r: &Range<usize>) -> Range<usize> {
    let frames = r.end.saturating_sub(r.start);
    let start = r.start;
    let planes_before_last = channels.count().saturating_sub(1);
    if channels == ChannelCount::EMPTY {
        0..0
    } else {
        start..start + planes_before_last * stride + frames
    }
}

/// The samples of a block that the planes in a channel range span, or `None` past the last
/// channel.
fn channel_span(
    layout: ChannelCount,
    stride: usize,
    frames: Samples,
    channels: &Range<usize>,
) -> Option<Range<usize>> {
    if channels.start > channels.end || channels.end > layout.count() {
        return None;
    }
    Some(if channels.is_empty() {
        0..0
    } else {
        let start = channels.start * stride;
        start..start + (channels.len() - 1) * stride + frames.get()
    })
}

/// A view of planar audio: all of one channel, then all of the next, in one slice.
///
/// Each channel's run is called a *plane*, and it is an ordinary slice. Use this view to process
/// audio. For the frame-by-frame order that sound devices use, see
/// [`Interleaved`](crate::Interleaved).
///
/// # Examples
///
/// Two channels of three frames:
///
/// ```
/// use tutti_buffers::{ChannelCount, Planes};
/// use tutti_units::Samples;
///
/// let block = [1.0f32, 2.0, 3.0, 4.0, 5.0, 6.0];
/// let planes = Planes::new(&block, ChannelCount::STEREO)?;
/// assert_eq!(planes.frames(), Samples::new(3));
/// assert_eq!(planes.plane(1), &[4.0, 5.0, 6.0]);
/// assert_eq!(planes.iter().len(), 2);
/// # Ok::<(), tutti_buffers::BufferError>(())
/// ```
///
/// The slice must divide evenly between the channels:
///
/// ```
/// # use tutti_buffers::{ChannelCount, Planes};
/// assert!(Planes::new(&[0.0f32; 5], ChannelCount::STEREO).is_err());
/// ```
///
/// # Stride
///
/// The *stride* is the distance from the start of one plane to the start of the next. It equals the
/// frame count when the planes touch.
///
/// A larger stride leaves unused samples between them, as some ring buffers do. See
/// [`with_stride`](Self::with_stride). Slicing by frames keeps the stride.
///
/// # Empty views
///
/// [`default`](Default::default) returns a view with no channels and no frames. Use it where a view
/// is required and there is no audio.
///
/// Two views are equal if they have the same channels and each plane holds the same samples. Unused
/// samples between planes are not compared.
#[derive(Clone, Copy)]
pub struct Planes<'a, S: Sample = f32> {
    data: &'a [S],
    stride: usize,
    channels: ChannelCount,
    frames: Samples,
}

impl<'a, S: Sample> Planes<'a, S> {
    /// Creates a one-channel view of `data`. This cannot fail.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_buffers::Planes;
    ///
    /// assert_eq!(Planes::mono(&[1i16, 2, 3]).plane(0), &[1, 2, 3]);
    /// ```
    #[inline]
    #[must_use]
    pub const fn mono(data: &'a [S]) -> Self {
        Self {
            stride: data.len(),
            frames: Samples::new(data.len()),
            channels: ChannelCount::MONO,
            data,
        }
    }

    /// Creates a view of `data` as `channels` planes, one directly after another.
    ///
    /// The frame count is `data.len()` divided by the number of channels.
    ///
    /// # Errors
    ///
    /// Returns [`BufferError::PartialFrame`] if `data` does not divide evenly. With
    /// [`ChannelCount::EMPTY`], any `data` that is not empty does not.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_buffers::{ChannelCount, Planes};
    ///
    /// let planes = Planes::new(&[1i16, 2, 3, 4], ChannelCount::STEREO)?;
    /// assert_eq!(planes.plane(0), &[1, 2]);
    /// # Ok::<(), tutti_buffers::BufferError>(())
    /// ```
    pub fn new(data: &'a [S], channels: ChannelCount) -> Result<Self, BufferError> {
        let frames = bounds::whole_frames(data.len(), channels)?;
        Ok(Self::flat(data, channels, frames))
    }

    /// Creates a view of planes that start `stride` frames apart.
    ///
    /// Each plane is `frames` long. The view ends where the last plane ends, and any later samples of
    /// `data` are left out.
    ///
    /// # Errors
    ///
    /// - [`BufferError::Stride`] if `stride` is less than `frames`, so that planes would overlap.
    /// - [`BufferError::PlanesLen`] if `data` is too short.
    /// - [`BufferError::PartialFrame`] if `channels` is empty and `data` is not.
    ///
    /// # Examples
    ///
    /// Two planes of three frames, four apart:
    ///
    /// ```
    /// use tutti_buffers::{ChannelCount, Planes};
    /// use tutti_units::Samples;
    ///
    /// let block = [1.0f32, 2.0, 3.0, 0.0, 4.0, 5.0, 6.0];
    /// let planes = Planes::with_stride(&block, ChannelCount::STEREO, Samples::new(3), Samples::new(4))?;
    /// assert_eq!(planes.plane(1), &[4.0, 5.0, 6.0]);
    /// # Ok::<(), tutti_buffers::BufferError>(())
    /// ```
    pub fn with_stride(
        data: &'a [S],
        channels: ChannelCount,
        frames: Samples,
        stride: Samples,
    ) -> Result<Self, BufferError> {
        if channels == ChannelCount::EMPTY {
            bounds::whole_frames(data.len(), channels)?;
            return Ok(Self::default());
        }
        let needed = span(channels, frames, stride)?;
        check_len(data.len(), needed)?;
        Ok(Self {
            data: &data[..needed],
            stride: stride.get(),
            channels,
            frames,
        })
    }

    /// The view of `channels` planes of `frames` frames laid one after another in `data`, which
    /// holds exactly their samples. The caller holds that invariant.
    pub(crate) fn flat(data: &'a [S], channels: ChannelCount, frames: Samples) -> Self {
        Self {
            data,
            stride: frames.get(),
            channels,
            frames,
        }
    }

    /// The view of `channels` planes of `frames` frames, `stride` samples apart, at the start of
    /// `data`, which holds them. The caller holds that invariant.
    pub(crate) fn spaced(
        data: &'a [S],
        channels: ChannelCount,
        frames: Samples,
        stride: usize,
    ) -> Self {
        let span = sub_span(channels, stride, &(0..frames.get()));
        Self {
            data: &data[span],
            stride,
            channels,
            frames,
        }
    }

    /// Returns the number of channels, which is the number of planes.
    #[inline]
    #[must_use]
    pub const fn channels(&self) -> ChannelCount {
        self.channels
    }

    /// Returns the number of frames in every plane.
    #[inline]
    #[must_use]
    pub const fn frames(&self) -> Samples {
        self.frames
    }

    /// Returns the distance in frames from the start of one plane to the start of the next.
    ///
    /// It is never less than [`frames`](Self::frames).
    #[inline]
    #[must_use]
    pub const fn stride(&self) -> Samples {
        Samples::new(self.stride)
    }

    /// Returns `true` if the view has no frames.
    #[inline]
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.frames.is_zero()
    }

    /// Returns channel `c`.
    ///
    /// # Panics
    ///
    /// Panics if there is no channel `c`. [`get_plane`](Self::get_plane) returns `None` instead.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_buffers::{ChannelCount, Planes};
    ///
    /// let planes = Planes::new(&[1i16, 2, 3, 4], ChannelCount::STEREO)?;
    /// assert_eq!(planes.plane(1), &[3, 4]);
    /// # Ok::<(), tutti_buffers::BufferError>(())
    /// ```
    #[inline]
    #[must_use]
    #[track_caller]
    pub fn plane(&self, c: usize) -> &'a [S] {
        match self.get_plane(c) {
            Some(plane) => plane,
            None => panic!(
                "channel {c} is out of bounds for {} channels",
                self.channels.count()
            ),
        }
    }

    /// Returns channel `c`, or `None` if there is no such channel.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_buffers::Planes;
    ///
    /// assert_eq!(Planes::mono(&[0.0f32; 2]).get_plane(1), None);
    /// ```
    #[inline]
    #[must_use]
    pub fn get_plane(&self, c: usize) -> Option<&'a [S]> {
        (c < self.channels.count()).then(|| {
            let start = c * self.stride;
            &self.data[start..start + self.frames.get()]
        })
    }

    /// Returns an iterator over the channels, in order.
    ///
    /// # Examples
    ///
    /// The peak of each channel:
    ///
    /// ```
    /// use tutti_buffers::{ChannelCount, Planes};
    ///
    /// let planes = Planes::new(&[0.5f32, -0.75, 0.25, 0.125], ChannelCount::STEREO)?;
    /// let peaks: Vec<f32> = planes
    ///     .iter()
    ///     .map(|plane| plane.iter().fold(0.0, |peak, x| x.abs().max(peak)))
    ///     .collect();
    /// assert_eq!(peaks, [0.75, 0.25]);
    /// # Ok::<(), tutti_buffers::BufferError>(())
    /// ```
    #[inline]
    #[must_use]
    pub fn iter(&self) -> PlaneIter<'a, S> {
        PlaneIter {
            planes: *self,
            channels: 0..self.channels.count(),
        }
    }

    /// Returns a view of a range of frames, in every channel.
    ///
    /// # Panics
    ///
    /// Panics if the range is out of bounds. [`get_slice`](Self::get_slice) returns `None` instead.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_buffers::{ChannelCount, Planes};
    ///
    /// let planes = Planes::new(&[1i16, 2, 3, 4, 5, 6], ChannelCount::STEREO)?;
    /// let later = planes.slice(1..);
    /// assert_eq!((later.plane(0), later.plane(1)), (&[2i16, 3][..], &[5i16, 6][..]));
    /// # Ok::<(), tutti_buffers::BufferError>(())
    /// ```
    #[inline]
    #[must_use]
    #[track_caller]
    pub fn slice(&self, frames: impl RangeBounds<usize>) -> Planes<'a, S> {
        self.run(&bounds::slice(frames, self.frames))
    }

    /// Returns a view of a range of frames, or `None` if the range is out of bounds.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_buffers::Planes;
    ///
    /// let planes = Planes::mono(&[1i16, 2, 3]);
    /// assert_eq!(planes.get_slice(1..).map(|p| p.frames().get()), Some(2));
    /// assert!(planes.get_slice(1..4).is_none());
    /// ```
    #[inline]
    #[must_use]
    pub fn get_slice(&self, frames: impl RangeBounds<usize>) -> Option<Planes<'a, S>> {
        bounds::get(frames, self.frames).map(|r| self.run(&r))
    }

    /// The sub-run of an in-bounds frame range.
    #[inline]
    fn run(&self, r: &Range<usize>) -> Planes<'a, S> {
        Planes {
            data: &self.data[sub_span(self.channels, self.stride, r)],
            frames: Samples::new(r.end.saturating_sub(r.start)),
            ..*self
        }
    }

    /// Returns a view of a range of channels, over every frame.
    ///
    /// Use it to pick one group of channels out of a block that holds several.
    ///
    /// # Panics
    ///
    /// Panics if the range is out of bounds. [`get_slice_channels`](Self::get_slice_channels) returns
    /// `None` instead.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_buffers::{ChannelCount, Planes};
    ///
    /// let planes = Planes::new(&[1i16, 2, 3], ChannelCount::from(3))?;
    /// assert_eq!(planes.slice_channels(1..3).plane(0), &[2]);
    /// # Ok::<(), tutti_buffers::BufferError>(())
    /// ```
    #[inline]
    #[must_use]
    #[track_caller]
    pub fn slice_channels(&self, channels: Range<usize>) -> Planes<'a, S> {
        match self.get_slice_channels(channels.clone()) {
            Some(planes) => planes,
            None => panic!(
                "channels {channels:?} are out of bounds for {} channels",
                self.channels.count()
            ),
        }
    }

    /// Returns a view of a range of channels, or `None` if the range is out of bounds.
    ///
    /// An empty range gives the empty view.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_buffers::{ChannelCount, Planes};
    ///
    /// let planes = Planes::mono(&[1i16]);
    /// assert_eq!(planes.get_slice_channels(0..0).map(|p| p.channels()), Some(ChannelCount::EMPTY));
    /// assert!(planes.get_slice_channels(0..2).is_none());
    /// ```
    #[must_use]
    pub fn get_slice_channels(&self, channels: Range<usize>) -> Option<Planes<'a, S>> {
        let span = channel_span(self.channels, self.stride, self.frames, &channels)?;
        let layout = ChannelCount::try_from(channels.len()).ok()?;
        Some(if layout == ChannelCount::EMPTY {
            Self::default()
        } else {
            Planes {
                data: &self.data[span],
                channels: layout,
                ..*self
            }
        })
    }

    /// Splits every plane at frame `at`.
    ///
    /// The first view holds frames `0..at`, and the second holds the rest.
    ///
    /// # Panics
    ///
    /// Panics if `at` is greater than [`frames`](Self::frames).
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_buffers::Planes;
    ///
    /// let (head, tail) = Planes::mono(&[1i16, 2, 3]).split_at(2);
    /// assert_eq!((head.plane(0), tail.plane(0)), (&[1i16, 2][..], &[3i16][..]));
    /// ```
    #[inline]
    #[must_use]
    #[track_caller]
    pub fn split_at(&self, at: usize) -> (Planes<'a, S>, Planes<'a, S>) {
        let at = bounds::split(at, self.frames);
        (self.run(&(0..at)), self.run(&(at..self.frames.get())))
    }

    /// Copies the planes into `dst` in interleaved order, converting to its number type.
    ///
    /// Frame `i`, channel `c` of `dst` receives `self.plane(c)[i]`. Returns how many values were
    /// *clipped*, that is, too large for the new type and limited to its range.
    ///
    /// # Errors
    ///
    /// Returns [`BufferError::LengthMismatch`], counted in samples, unless `dst` holds one sample for
    /// each channel of each frame. Nothing is written then.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_buffers::{ChannelCount, Planes};
    ///
    /// let block = [0.5f32, 0.25, -0.5, 0.0]; // two planes of two frames
    /// let mut audio = [0i16; 4];
    /// Planes::new(&block, ChannelCount::STEREO)?.interleave_into(&mut audio)?;
    /// assert_eq!(audio, [16384, -16384, 8192, 0]);
    /// # Ok::<(), tutti_buffers::BufferError>(())
    /// ```
    pub fn interleave_into<B: Sample>(&self, dst: &mut [B]) -> Result<u64, BufferError> {
        bounds::same_len(self.channels.interleaved_len(self.frames), dst.len())?;
        let stride = self.channels.count();
        let mut clips = 0;
        for (c, plane) in self.iter().enumerate() {
            let out = dst.iter_mut().skip(c).step_by(stride);
            clips += sample::convert_run(plane, out);
        }
        Ok(clips)
    }
}

impl<S: Sample> Default for Planes<'_, S> {
    /// No planes, no frames: the empty view. It has no channel, so
    /// [`plane(0)`](Planes::plane) panics on it; [`get_plane`](Planes::get_plane)
    /// is the checked form.
    fn default() -> Self {
        Self {
            data: &[],
            stride: 0,
            channels: ChannelCount::EMPTY,
            frames: Samples::new(0),
        }
    }
}

impl<S: Sample> PartialEq for Planes<'_, S> {
    fn eq(&self, other: &Self) -> bool {
        self.channels == other.channels
            && self.frames == other.frames
            && self.iter().zip(other.iter()).all(|(a, b)| a == b)
    }
}

impl<S: Sample> fmt::Debug for Planes<'_, S> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Planes")
            .field("frames", &self.frames)
            .field("channels", &self.channels)
            .field("stride", &self.stride())
            .finish()
    }
}

impl<'a, S: Sample> IntoIterator for Planes<'a, S> {
    type Item = &'a [S];
    type IntoIter = PlaneIter<'a, S>;

    #[inline]
    fn into_iter(self) -> PlaneIter<'a, S> {
        self.iter()
    }
}

/// An iterator over the channels of a view, each one a slice.
///
/// It is returned by [`Planes::iter`].
///
/// # Examples
///
/// ```
/// use tutti_buffers::{ChannelCount, PlaneIter, Planes};
///
/// let mut channels: PlaneIter<'_, i16> = Planes::new(&[1, 2], ChannelCount::STEREO)?.iter();
/// assert_eq!(channels.next_back(), Some(&[2i16][..]));
/// assert_eq!(channels.len(), 1);
/// # Ok::<(), tutti_buffers::BufferError>(())
/// ```
#[derive(Clone)]
pub struct PlaneIter<'a, S: Sample = f32> {
    planes: Planes<'a, S>,
    channels: Range<usize>,
}

impl<S: Sample> fmt::Debug for PlaneIter<'_, S> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PlaneIter")
            .field("remaining", &self.channels.len())
            .finish()
    }
}

impl<'a, S: Sample> Iterator for PlaneIter<'a, S> {
    type Item = &'a [S];

    #[inline]
    fn next(&mut self) -> Option<&'a [S]> {
        let c = self.channels.next()?;
        self.planes.get_plane(c)
    }

    #[inline]
    fn size_hint(&self) -> (usize, Option<usize>) {
        self.channels.size_hint()
    }

    #[inline]
    fn nth(&mut self, n: usize) -> Option<&'a [S]> {
        let c = self.channels.nth(n)?;
        self.planes.get_plane(c)
    }
}

impl<S: Sample> DoubleEndedIterator for PlaneIter<'_, S> {
    #[inline]
    fn next_back(&mut self) -> Option<Self::Item> {
        let c = self.channels.next_back()?;
        self.planes.get_plane(c)
    }
}

impl<S: Sample> ExactSizeIterator for PlaneIter<'_, S> {}

impl<S: Sample> FusedIterator for PlaneIter<'_, S> {}

/// A writable view of planar audio.
///
/// It works like [`Planes`]. The planes never overlap, so [`iter_mut`](Self::iter_mut) can hand out
/// all of them at once.
///
/// # Examples
///
/// Write the last two frames of each channel:
///
/// ```
/// use tutti_buffers::{ChannelCount, PlanesMut};
///
/// let mut block = [0.0f32; 8]; // two planes of four frames
/// let mut out = PlanesMut::new(&mut block, ChannelCount::STEREO)?;
/// for (c, plane) in out.slice_mut(2..4).iter_mut().enumerate() {
///     plane.fill(c as f32 + 1.0);
/// }
/// assert_eq!(out.as_planes().plane(1), &[0.0, 0.0, 2.0, 2.0]);
/// assert_eq!(block, [0.0, 0.0, 1.0, 1.0, 0.0, 0.0, 2.0, 2.0]);
/// # Ok::<(), tutti_buffers::BufferError>(())
/// ```
pub struct PlanesMut<'a, S: Sample = f32> {
    data: &'a mut [S],
    stride: usize,
    channels: ChannelCount,
    frames: Samples,
}

impl<'a, S: Sample> PlanesMut<'a, S> {
    /// Creates a writable one-channel view of `data`. This cannot fail.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_buffers::PlanesMut;
    ///
    /// let mut data = [0i16; 2];
    /// PlanesMut::mono(&mut data).plane_mut(0)[1] = 5;
    /// assert_eq!(data, [0, 5]);
    /// ```
    #[inline]
    #[must_use]
    pub const fn mono(data: &'a mut [S]) -> Self {
        Self {
            stride: data.len(),
            frames: Samples::new(data.len()),
            channels: ChannelCount::MONO,
            data,
        }
    }

    /// Creates a writable view of `data` as `channels` planes, one directly after another.
    ///
    /// # Errors
    ///
    /// The same as [`Planes::new`].
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_buffers::{ChannelCount, PlanesMut};
    ///
    /// let mut data = [0i16; 5];
    /// assert!(PlanesMut::new(&mut data, ChannelCount::STEREO).is_err()); // 5 does not divide by 2
    /// ```
    pub fn new(data: &'a mut [S], channels: ChannelCount) -> Result<Self, BufferError> {
        let frames = bounds::whole_frames(data.len(), channels)?;
        Ok(Self::flat(data, channels, frames))
    }

    /// Creates a writable view of planes that start `stride` frames apart.
    ///
    /// # Errors
    ///
    /// The same as [`Planes::with_stride`].
    ///
    /// # Examples
    ///
    /// The stride is the step between planes; the frame count is how much of each step is used:
    ///
    /// ```
    /// use tutti_buffers::{ChannelCount, PlanesMut};
    /// use tutti_units::Samples;
    ///
    /// let mut data = [0i16; 6];
    /// let (two, four) = (Samples::new(2), Samples::new(4));
    /// let mut planes = PlanesMut::with_stride(&mut data, ChannelCount::STEREO, two, four)?;
    /// assert_eq!((planes.frames(), planes.stride()), (two, four));
    /// planes.plane_mut(1).fill(1);
    /// assert_eq!(data, [0, 0, 0, 0, 1, 1]);
    /// # Ok::<(), tutti_buffers::BufferError>(())
    /// ```
    pub fn with_stride(
        data: &'a mut [S],
        channels: ChannelCount,
        frames: Samples,
        stride: Samples,
    ) -> Result<Self, BufferError> {
        if channels == ChannelCount::EMPTY {
            bounds::whole_frames(data.len(), channels)?;
            return Ok(Self::default());
        }
        let needed = span(channels, frames, stride)?;
        check_len(data.len(), needed)?;
        Ok(Self {
            data: &mut data[..needed],
            stride: stride.get(),
            channels,
            frames,
        })
    }

    /// The view of `channels` planes of `frames` frames laid one after another in `data`, which
    /// holds exactly their samples. The caller holds that invariant.
    pub(crate) fn flat(data: &'a mut [S], channels: ChannelCount, frames: Samples) -> Self {
        Self {
            data,
            stride: frames.get(),
            channels,
            frames,
        }
    }

    /// The view of `channels` planes of `frames` frames, `stride` samples apart, at the start of
    /// `data`, which holds them. The caller holds that invariant.
    pub(crate) fn spaced(
        data: &'a mut [S],
        channels: ChannelCount,
        frames: Samples,
        stride: usize,
    ) -> Self {
        let span = sub_span(channels, stride, &(0..frames.get()));
        Self {
            data: &mut data[span],
            stride,
            channels,
            frames,
        }
    }

    /// Returns the number of channels.
    #[inline]
    #[must_use]
    pub const fn channels(&self) -> ChannelCount {
        self.channels
    }

    /// Returns the number of frames in every plane.
    #[inline]
    #[must_use]
    pub const fn frames(&self) -> Samples {
        self.frames
    }

    /// Returns the distance in frames from the start of one plane to the start of the next.
    #[inline]
    #[must_use]
    pub const fn stride(&self) -> Samples {
        Samples::new(self.stride)
    }

    /// Returns `true` if the view has no frames.
    #[inline]
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.frames.is_zero()
    }

    /// Returns a read-only view of the same audio.
    #[inline]
    #[must_use]
    pub fn as_planes(&self) -> Planes<'_, S> {
        Planes {
            data: self.data,
            stride: self.stride,
            channels: self.channels,
            frames: self.frames,
        }
    }

    /// Returns a shorter-lived writable view, so that you can pass it on and use this one again.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_buffers::PlanesMut;
    ///
    /// fn mute(mut audio: PlanesMut<'_>) {
    ///     audio.silence();
    /// }
    ///
    /// let mut data = [1.0f32];
    /// let mut planes = PlanesMut::mono(&mut data);
    /// mute(planes.reborrow());
    /// assert_eq!(planes.plane(0), [0.0]); // still usable
    /// ```
    #[inline]
    #[must_use]
    pub fn reborrow(&mut self) -> PlanesMut<'_, S> {
        PlanesMut {
            data: self.data,
            stride: self.stride,
            channels: self.channels,
            frames: self.frames,
        }
    }

    /// Returns channel `c`, read-only.
    ///
    /// # Panics
    ///
    /// Panics if there is no channel `c`.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_buffers::PlanesMut;
    ///
    /// let mut data = [1i16, 2];
    /// let planes = PlanesMut::mono(&mut data);
    /// assert_eq!(planes.plane(0), [1, 2]);
    /// assert_eq!(planes.get_plane(1), None); // `plane(1)` would panic
    /// ```
    #[inline]
    #[must_use]
    #[track_caller]
    pub fn plane(&self, c: usize) -> &[S] {
        self.as_planes().plane(c)
    }

    /// Returns channel `c` read-only, or `None` if there is no such channel.
    ///
    /// [`plane`](Self::plane) has an example of both.
    #[inline]
    #[must_use]
    pub fn get_plane(&self, c: usize) -> Option<&[S]> {
        self.as_planes().get_plane(c)
    }

    /// Returns channel `c`, writable.
    ///
    /// # Panics
    ///
    /// Panics if there is no channel `c`.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_buffers::{ChannelCount, PlanesMut};
    ///
    /// let mut block = [0i16; 4];
    /// PlanesMut::new(&mut block, ChannelCount::STEREO)?.plane_mut(1).fill(7);
    /// assert_eq!(block, [0, 0, 7, 7]);
    /// # Ok::<(), tutti_buffers::BufferError>(())
    /// ```
    #[inline]
    #[must_use]
    #[track_caller]
    pub fn plane_mut(&mut self, c: usize) -> &mut [S] {
        let channels = self.channels.count();
        match self.get_plane_mut(c) {
            Some(plane) => plane,
            None => panic!("channel {c} is out of bounds for {channels} channels"),
        }
    }

    /// Returns channel `c` writable, or `None` if there is no such channel.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_buffers::PlanesMut;
    ///
    /// let mut data = [1i16];
    /// let mut planes = PlanesMut::mono(&mut data);
    /// assert!(planes.get_plane_mut(1).is_none());
    /// planes.get_plane_mut(0).unwrap()[0] = 2;
    /// assert_eq!(data, [2]);
    /// ```
    #[inline]
    #[must_use]
    pub fn get_plane_mut(&mut self, c: usize) -> Option<&mut [S]> {
        (c < self.channels.count()).then(|| {
            let start = c * self.stride;
            &mut self.data[start..start + self.frames.get()]
        })
    }

    /// Returns an iterator over the channels, read-only.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_buffers::{ChannelCount, PlanesMut};
    ///
    /// let mut data = [1i16, 2];
    /// let planes = PlanesMut::new(&mut data, ChannelCount::STEREO)?;
    /// assert_eq!(planes.iter().map(|p| p[0]).sum::<i16>(), 3);
    /// # Ok::<(), tutti_buffers::BufferError>(())
    /// ```
    #[inline]
    #[must_use]
    pub fn iter(&self) -> PlaneIter<'_, S> {
        self.as_planes().iter()
    }

    /// Returns an iterator over the channels, writable.
    ///
    /// # Examples
    ///
    /// Halve every channel:
    ///
    /// ```
    /// use tutti_buffers::{ChannelCount, PlanesMut};
    ///
    /// let mut block = [1.0f32, 0.5];
    /// let mut view = PlanesMut::new(&mut block, ChannelCount::STEREO)?;
    /// for plane in view.iter_mut() {
    ///     plane.iter_mut().for_each(|x| *x *= 0.5);
    /// }
    /// assert_eq!(block, [0.5, 0.25]);
    /// # Ok::<(), tutti_buffers::BufferError>(())
    /// ```
    #[inline]
    #[must_use]
    pub fn iter_mut(&mut self) -> PlaneIterMut<'_, S> {
        PlaneIterMut {
            rest: &mut *self.data,
            stride: self.stride,
            frames: self.frames.get(),
            channels: self.channels.count(),
        }
    }

    /// Fills every channel with silence ([`Sample::SILENCE`]).
    ///
    /// # Examples
    ///
    /// For unsigned samples, silence is the middle value and not 0:
    ///
    /// ```
    /// use tutti_buffers::PlanesMut;
    ///
    /// let mut block = [0u8; 2];
    /// PlanesMut::mono(&mut block).silence();
    /// assert_eq!(block, [128, 128]);
    /// ```
    #[inline]
    pub fn silence(&mut self) {
        for plane in self.iter_mut() {
            plane.fill(S::SILENCE);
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
    /// use tutti_buffers::PlanesMut;
    ///
    /// let mut data = [1i16, 2, 3];
    /// let planes = PlanesMut::mono(&mut data);
    /// assert_eq!(planes.slice(1..).plane(0), [2, 3]);
    /// assert!(planes.get_slice(..4).is_none());
    /// ```
    #[inline]
    #[must_use]
    #[track_caller]
    pub fn slice(&self, frames: impl RangeBounds<usize>) -> Planes<'_, S> {
        self.as_planes().slice(frames)
    }

    /// Returns a read-only view of a range of frames, or `None` if the range is out of bounds.
    ///
    /// [`slice`](Self::slice) has an example of both.
    #[inline]
    #[must_use]
    pub fn get_slice(&self, frames: impl RangeBounds<usize>) -> Option<Planes<'_, S>> {
        self.as_planes().get_slice(frames)
    }

    /// Returns a writable view of a range of frames, in every channel.
    ///
    /// # Panics
    ///
    /// Panics if the range is out of bounds.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_buffers::PlanesMut;
    ///
    /// let mut block = [1i16; 3];
    /// PlanesMut::mono(&mut block).slice_mut(1..).silence();
    /// assert_eq!(block, [1, 0, 0]);
    /// ```
    #[inline]
    #[must_use]
    #[track_caller]
    pub fn slice_mut(&mut self, frames: impl RangeBounds<usize>) -> PlanesMut<'_, S> {
        let r = bounds::slice(frames, self.frames);
        self.run_mut(&r)
    }

    /// Returns a writable view of a range of frames, or `None` if the range is out of bounds.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_buffers::PlanesMut;
    ///
    /// let mut data = [1i16, 2];
    /// let mut planes = PlanesMut::mono(&mut data);
    /// assert!(planes.get_slice_mut(..3).is_none());
    /// planes.get_slice_mut(..1).unwrap().silence();
    /// assert_eq!(data, [0, 2]);
    /// ```
    #[inline]
    #[must_use]
    pub fn get_slice_mut(&mut self, frames: impl RangeBounds<usize>) -> Option<PlanesMut<'_, S>> {
        bounds::get(frames, self.frames).map(|r| self.run_mut(&r))
    }

    /// `channels` planes over `data`, which spans them: the empty view for none.
    fn of_channels<'b>(
        data: &'b mut [S],
        channels: usize,
        stride: usize,
        frames: Samples,
    ) -> PlanesMut<'b, S> {
        match ChannelCount::try_from(channels) {
            Ok(layout) if layout != ChannelCount::EMPTY => PlanesMut {
                data,
                stride,
                channels: layout,
                frames,
            },
            _ => PlanesMut::default(),
        }
    }

    /// Returns a writable view of a range of channels.
    ///
    /// # Panics
    ///
    /// Panics if the range is out of bounds.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_buffers::{ChannelCount, PlanesMut};
    ///
    /// let mut block = [1i16; 3];
    /// PlanesMut::new(&mut block, ChannelCount::from(3))?.slice_channels_mut(1..2).silence();
    /// assert_eq!(block, [1, 0, 1]);
    /// # Ok::<(), tutti_buffers::BufferError>(())
    /// ```
    #[inline]
    #[must_use]
    #[track_caller]
    pub fn slice_channels_mut(&mut self, channels: Range<usize>) -> PlanesMut<'_, S> {
        let count = self.channels.count();
        let (layout, span) = match channel_span(self.channels, self.stride, self.frames, &channels)
            .zip(ChannelCount::try_from(channels.len()).ok())
        {
            Some((span, layout)) => (layout, span),
            None => panic!("channels {channels:?} are out of bounds for {count} channels"),
        };
        PlanesMut {
            data: &mut self.data[span],
            stride: self.stride,
            channels: layout,
            frames: if layout == ChannelCount::EMPTY {
                Samples::ZERO
            } else {
                self.frames
            },
        }
    }

    /// Splits the view between channels, giving two groups that you can write at the same time.
    ///
    /// The first view holds channels `0..at`, and the second holds the rest.
    ///
    /// # Panics
    ///
    /// Panics if `at` is greater than the number of channels.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_buffers::{ChannelCount, PlanesMut};
    ///
    /// let mut block = [0i16; 3];
    /// let mut view = PlanesMut::new(&mut block, ChannelCount::from(3))?;
    /// let (mut main, mut side) = view.split_channels_mut(2);
    /// main.plane_mut(0).fill(1);
    /// side.plane_mut(0).fill(2);
    /// assert_eq!(block, [1, 0, 2]);
    /// # Ok::<(), tutti_buffers::BufferError>(())
    /// ```
    #[must_use]
    #[track_caller]
    pub fn split_channels_mut(&mut self, at: usize) -> (PlanesMut<'_, S>, PlanesMut<'_, S>) {
        let count = self.channels.count();
        assert!(
            at <= count,
            "channel {at} is out of bounds for {count} channels"
        );
        let (stride, frames) = (self.stride, self.frames);
        let cut = (at * stride).min(self.data.len());
        let (head, tail) = self.data.split_at_mut(cut);
        let head_len = if at == 0 {
            0
        } else {
            (at - 1) * stride + frames.get()
        };
        (
            PlanesMut::of_channels(&mut head[..head_len], at, stride, frames),
            PlanesMut::of_channels(tail, count - at, stride, frames),
        )
    }

    /// The sub-view of an in-bounds frame range.
    #[inline]
    fn run_mut(&mut self, r: &Range<usize>) -> PlanesMut<'_, S> {
        PlanesMut {
            data: &mut self.data[sub_span(self.channels, self.stride, r)],
            stride: self.stride,
            channels: self.channels,
            frames: Samples::new(r.end.saturating_sub(r.start)),
        }
    }
}

impl<'a, S: Sample> From<PlanesMut<'a, S>> for Planes<'a, S> {
    /// The read view of the whole borrow: [`as_planes`](PlanesMut::as_planes) for a view that
    /// outlives the `PlanesMut`.
    #[inline]
    fn from(view: PlanesMut<'a, S>) -> Self {
        Self {
            data: view.data,
            stride: view.stride,
            channels: view.channels,
            frames: view.frames,
        }
    }
}

impl<S: Sample> Default for PlanesMut<'_, S> {
    /// No planes, no frames: the empty view, the write side of [`Planes::default`].
    fn default() -> Self {
        Self {
            data: &mut [],
            stride: 0,
            channels: ChannelCount::EMPTY,
            frames: Samples::new(0),
        }
    }
}

impl<S: Sample> fmt::Debug for PlanesMut<'_, S> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PlanesMut")
            .field("frames", &self.frames)
            .field("channels", &self.channels)
            .field("stride", &self.stride())
            .finish()
    }
}

/// An iterator over the channels of a view, each one a writable slice.
///
/// It is returned by [`PlanesMut::iter_mut`].
///
/// # Examples
///
/// ```
/// use tutti_buffers::{PlaneIterMut, PlanesMut};
///
/// let mut block = [0i16; 2];
/// let mut view = PlanesMut::mono(&mut block);
/// let channels: PlaneIterMut<'_, i16> = view.iter_mut();
/// assert_eq!(channels.len(), 1);
/// ```
pub struct PlaneIterMut<'a, S: Sample = f32> {
    /// The block from the first plane still to hand out to the end of the last.
    rest: &'a mut [S],
    stride: usize,
    frames: usize,
    channels: usize,
}

impl<S: Sample> fmt::Debug for PlaneIterMut<'_, S> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PlaneIterMut")
            .field("remaining", &self.channels)
            .finish()
    }
}

impl<'a, S: Sample> Iterator for PlaneIterMut<'a, S> {
    type Item = &'a mut [S];

    #[inline]
    fn next(&mut self) -> Option<&'a mut [S]> {
        self.channels = self.channels.checked_sub(1)?;
        // Every plane but the last has `stride` samples to the next; the last has what is left.
        let take = self.stride.min(self.rest.len());
        let (plane, tail) = core::mem::take(&mut self.rest).split_at_mut(take);
        self.rest = tail;
        Some(plane.split_at_mut(self.frames).0)
    }

    #[inline]
    fn size_hint(&self) -> (usize, Option<usize>) {
        (self.channels, Some(self.channels))
    }
}

impl<S: Sample> DoubleEndedIterator for PlaneIterMut<'_, S> {
    #[inline]
    fn next_back(&mut self) -> Option<Self::Item> {
        self.channels = self.channels.checked_sub(1)?;
        let (head, plane) =
            core::mem::take(&mut self.rest).split_at_mut(self.channels * self.stride);
        self.rest = head;
        Some(plane.split_at_mut(self.frames).0)
    }
}

impl<S: Sample> ExactSizeIterator for PlaneIterMut<'_, S> {}

impl<S: Sample> FusedIterator for PlaneIterMut<'_, S> {}

impl<S: crate::Float> PlanesMut<'_, S> {
    /// Changes the volume by `gain` decibels: multiplies every sample by the matching factor.
    ///
    /// # Examples
    ///
    /// Turning down by about 6 dB halves every sample:
    ///
    /// ```
    /// use tutti_buffers::{ChannelCount, PlanesMut};
    /// use tutti_units::Db;
    ///
    /// let mut block = [0.5f32; 2];
    /// PlanesMut::new(&mut block, ChannelCount::STEREO)?.apply_gain(Db::new(-6.0206));
    /// assert!((block[0] - 0.25).abs() < 1e-4);
    /// # Ok::<(), tutti_buffers::BufferError>(())
    /// ```
    pub fn apply_gain(&mut self, gain: Db) {
        let scale = S::from_unit(gain.to_amplitude());
        for plane in self.iter_mut() {
            for sample in plane {
                *sample *= scale;
            }
        }
    }
}

/// Conversions into a planar view.
impl<S: Sample> PlanesMut<'_, S> {
    /// Copies interleaved audio into the planes, converting to their number type.
    ///
    /// `plane(c)[i]` receives frame `i`, channel `c` of `src`. Returns how many values were *clipped*,
    /// that is, too large for the new type and limited to its range.
    ///
    /// # Errors
    ///
    /// Returns [`BufferError::LengthMismatch`], counted in samples, unless `src` holds one sample for
    /// each channel of each frame of this view. Nothing is written then.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_buffers::{ChannelCount, PlanesMut};
    ///
    /// let audio = [0.5f32, -0.5, 0.25, 0.0]; // two stereo frames
    /// let mut block = [0.0f32; 4];
    /// PlanesMut::new(&mut block, ChannelCount::STEREO)?.deinterleave_from(&audio)?;
    /// assert_eq!(block, [0.5, 0.25, -0.5, 0.0]);
    /// # Ok::<(), tutti_buffers::BufferError>(())
    /// ```
    pub fn deinterleave_from<A: Sample>(&mut self, src: &[A]) -> Result<u64, BufferError> {
        bounds::same_len(src.len(), self.channels.interleaved_len(self.frames))?;
        let stride = self.channels.count();
        let mut clips = 0;
        for (c, plane) in self.iter_mut().enumerate() {
            let from = src.iter().skip(c).step_by(stride);
            clips += sample::convert_run(from, plane);
        }
        Ok(clips)
    }
}
