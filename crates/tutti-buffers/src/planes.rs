//! [`Planes`] and [`PlanesMut`]: one equal-length run per channel in one block of memory.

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

/// A view of planar audio: one run of frames per channel (a *plane*), all in one slice.
///
/// Plane `c` starts `c * stride` frames after the first plane and is `frames` frames long. With
/// a stride equal to the frame count, the planes follow each other directly. A larger stride
/// leaves padding between them, as some ring buffers and audio arenas do. A
/// [`slice`](Self::slice) of frames keeps the stride. The view covers exactly the samples the
/// planes span: the last plane ends the view.
///
/// Construction checks once that the block holds the planes; nothing after it re-checks. A view
/// of [`ChannelCount::EMPTY`] has no planes and no frames, and [`default`](Default::default) is
/// that view, to stand where a view is wanted and none is.
///
/// Two views are equal when they have the same width and every plane holds the same samples
/// over the frames the view covers.
///
/// ```
/// use tutti_buffers::{ChannelCount, Planes};
/// use tutti_units::Samples;
///
/// let block = [1.0f32, 2.0, 3.0, 4.0, 5.0, 6.0]; // two planes of three frames
/// let planes = Planes::new(&block, ChannelCount::STEREO)?;
/// assert_eq!(planes.frames(), Samples::new(3));
/// assert_eq!(planes.plane(1), &[4.0, 5.0, 6.0]);
/// assert_eq!(planes.iter().len(), 2);
/// assert!(Planes::new(&block[..5], ChannelCount::STEREO).is_err());
/// # Ok::<(), tutti_buffers::BufferError>(())
/// ```
#[derive(Clone, Copy)]
pub struct Planes<'a, S: Sample = f32> {
    data: &'a [S],
    stride: usize,
    channels: ChannelCount,
    frames: Samples,
}

impl<'a, S: Sample> Planes<'a, S> {
    /// Wraps `data` as one channel: any slice is a valid one-channel view, so this cannot fail.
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

    /// Wraps `data` as `channels` planes one after another (stride equal to the frame count): the
    /// frame count is `data.len()` over the width.
    ///
    /// # Errors
    ///
    /// [`BufferError::PartialFrame`] if `data` is not a whole number of samples per plane, which
    /// is any non-empty `data` for [`ChannelCount::EMPTY`]. Nothing is truncated.
    pub fn new(data: &'a [S], channels: ChannelCount) -> Result<Self, BufferError> {
        let frames = bounds::whole_frames(data.len(), channels)?;
        Ok(Self::flat(data, channels, frames))
    }

    /// Wraps `data` as `channels` planes of `frames` frames, `stride` frames apart, the last plane
    /// ending where the view does. Samples of `data` past that are not part of the view.
    ///
    /// # Errors
    ///
    /// [`BufferError::Stride`] if `stride` is below `frames` and [`BufferError::PlanesLen`] if
    /// `data` is shorter than the planes span. A width of no channels takes only empty `data`
    /// ([`BufferError::PartialFrame`] otherwise) and has no frames.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_buffers::{ChannelCount, Planes};
    /// use tutti_units::Samples;
    ///
    /// // Two planes of 3 frames, 4 frames apart.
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

    /// Returns the width: the number of planes.
    #[inline]
    #[must_use]
    pub const fn channels(&self) -> ChannelCount {
        self.channels
    }

    /// Returns the frame count of every plane.
    #[inline]
    #[must_use]
    pub const fn frames(&self) -> Samples {
        self.frames
    }

    /// Returns the number of frames from the start of one plane to the start of the next, at
    /// least [`frames`](Self::frames).
    #[inline]
    #[must_use]
    pub const fn stride(&self) -> Samples {
        Samples::new(self.stride)
    }

    /// Returns whether there are no frames.
    #[inline]
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.frames.is_zero()
    }

    /// Returns channel `c`.
    ///
    /// # Panics
    ///
    /// If `c` is not below the width ([`get_plane`](Self::get_plane) is the
    /// form that returns `None`).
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

    /// Returns channel `c`, or `None` past the last.
    #[inline]
    #[must_use]
    pub fn get_plane(&self, c: usize) -> Option<&'a [S]> {
        (c < self.channels.count()).then(|| {
            let start = c * self.stride;
            &self.data[start..start + self.frames.get()]
        })
    }

    /// Iterates the channels in order.
    #[inline]
    #[must_use]
    pub fn iter(&self) -> PlaneIter<'a, S> {
        PlaneIter {
            planes: *self,
            channels: 0..self.channels.count(),
        }
    }

    /// Returns the sub-run of every plane covering a frame range.
    ///
    /// # Panics
    ///
    /// If the range is out of bounds ([`get_slice`](Self::get_slice) is the
    /// form that returns `None`).
    #[inline]
    #[must_use]
    #[track_caller]
    pub fn slice(&self, frames: impl RangeBounds<usize>) -> Planes<'a, S> {
        self.run(&bounds::slice(frames, self.frames))
    }

    /// Returns the sub-run of every plane covering a frame range, or `None` if
    /// the range is out of bounds.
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

    /// Returns the planes of a channel range, over every frame: a bus within a block that
    /// holds several.
    ///
    /// # Panics
    ///
    /// If the range is out of bounds ([`get_slice_channels`](Self::get_slice_channels) is the
    /// form that returns `None`).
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

    /// Returns the planes of a channel range, or `None` if the range is out of bounds. An empty
    /// range is the empty view.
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

    /// Splits every plane into the first `at` frames and the rest.
    ///
    /// # Panics
    ///
    /// If `at` is past [`frames`](Self::frames).
    #[inline]
    #[must_use]
    #[track_caller]
    pub fn split_at(&self, at: usize) -> (Planes<'a, S>, Planes<'a, S>) {
        let at = bounds::split(at, self.frames);
        (self.run(&(0..at)), self.run(&(at..self.frames.get())))
    }

    /// Writes these planes into `dst` as interleaved frames, converting each value to `dst`'s
    /// format: frame `i`, channel `c` of `dst` is `self.plane(c)[i]`. Returns the number of
    /// values that did not fit the target format and were clipped.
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
    ///
    /// # Errors
    ///
    /// [`BufferError::LengthMismatch`] unless `dst` holds exactly one sample per channel per
    /// frame, counted in samples. Nothing is written then.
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

/// The channels of a [`Planes`], in order: each item is one channel's
/// slice over the frames the view covers.
///
/// A named type so a struct can hold one; it knows its remaining length and
/// runs from either end.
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

/// A mutable view of planar audio; see [`Planes`].
///
/// [`iter_mut`](Self::iter_mut) gives one `&mut [S]` per channel; the planes never overlap.
/// [`slice_mut`](Self::slice_mut) narrows every plane to a range of frames, and
/// [`as_planes`](Self::as_planes) gives a read-only view of the current contents.
/// [`Default`] is a view with no channels and no frames.
///
/// ```
/// use tutti_buffers::{ChannelCount, PlanesMut};
/// use tutti_units::Samples;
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
    /// Wraps `data` as one writable channel: any slice is a valid one-channel view, so this
    /// cannot fail.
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

    /// Wraps `data` as `channels` writable planes one after another.
    ///
    /// # Errors
    ///
    /// The same as [`Planes::new`].
    pub fn new(data: &'a mut [S], channels: ChannelCount) -> Result<Self, BufferError> {
        let frames = bounds::whole_frames(data.len(), channels)?;
        Ok(Self::flat(data, channels, frames))
    }

    /// Wraps `data` as `channels` writable planes of `frames` frames, `stride` frames apart.
    ///
    /// # Errors
    ///
    /// The same as [`Planes::with_stride`].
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

    /// Returns the width: the number of planes.
    #[inline]
    #[must_use]
    pub const fn channels(&self) -> ChannelCount {
        self.channels
    }

    /// Returns the frame count of every plane.
    #[inline]
    #[must_use]
    pub const fn frames(&self) -> Samples {
        self.frames
    }

    /// Returns the number of frames from the start of one plane to the start of the next, at
    /// least [`frames`](Self::frames).
    #[inline]
    #[must_use]
    pub const fn stride(&self) -> Samples {
        Samples::new(self.stride)
    }

    /// Returns whether there are no frames.
    #[inline]
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.frames.is_zero()
    }

    /// Reads every channel as it is now.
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

    /// Reborrows for a shorter lifetime, so the view can be passed on and used
    /// again.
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

    /// Returns channel `c` read-only.
    ///
    /// # Panics
    ///
    /// If `c` is not below the width.
    #[inline]
    #[must_use]
    #[track_caller]
    pub fn plane(&self, c: usize) -> &[S] {
        self.as_planes().plane(c)
    }

    /// Returns channel `c` read-only, or `None` past the last.
    #[inline]
    #[must_use]
    pub fn get_plane(&self, c: usize) -> Option<&[S]> {
        self.as_planes().get_plane(c)
    }

    /// Returns channel `c` writable.
    ///
    /// # Panics
    ///
    /// If `c` is not below the width.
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

    /// Returns channel `c` writable, or `None` past the last.
    #[inline]
    #[must_use]
    pub fn get_plane_mut(&mut self, c: usize) -> Option<&mut [S]> {
        (c < self.channels.count()).then(|| {
            let start = c * self.stride;
            &mut self.data[start..start + self.frames.get()]
        })
    }

    /// Iterates the channels in order, read-only.
    #[inline]
    #[must_use]
    pub fn iter(&self) -> PlaneIter<'_, S> {
        self.as_planes().iter()
    }

    /// Iterates the channels in order, each a writable view disjoint from the
    /// others.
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

    /// Writes silence ([`Sample::SILENCE`]) over every frame of every plane.
    #[inline]
    pub fn silence(&mut self) {
        for plane in self.iter_mut() {
            plane.fill(S::SILENCE);
        }
    }

    /// Returns every plane narrowed to a frame range, read-only.
    ///
    /// # Panics
    ///
    /// If the range is out of bounds.
    #[inline]
    #[must_use]
    #[track_caller]
    pub fn slice(&self, frames: impl RangeBounds<usize>) -> Planes<'_, S> {
        self.as_planes().slice(frames)
    }

    /// Returns every plane narrowed to a frame range, read-only, or `None` if
    /// the range is out of bounds.
    #[inline]
    #[must_use]
    pub fn get_slice(&self, frames: impl RangeBounds<usize>) -> Option<Planes<'_, S>> {
        self.as_planes().get_slice(frames)
    }

    /// Returns every plane narrowed to a frame range.
    ///
    /// # Panics
    ///
    /// If the range is out of bounds.
    #[inline]
    #[must_use]
    #[track_caller]
    pub fn slice_mut(&mut self, frames: impl RangeBounds<usize>) -> PlanesMut<'_, S> {
        let r = bounds::slice(frames, self.frames);
        self.run_mut(&r)
    }

    /// Returns every plane narrowed to a frame range, or `None` if the range is
    /// out of bounds.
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

    /// Returns the planes of a channel range, writable.
    ///
    /// # Panics
    ///
    /// If the range is out of bounds.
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

    /// Splits the planes into the first `at` channels and the rest: two buses of one block,
    /// writable at once.
    ///
    /// # Panics
    ///
    /// If `at` is past the width.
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

/// The channels of a [`PlanesMut`], in order: each item is one channel's
/// `&mut [S]`, disjoint from the others.
///
/// A named type so a struct can hold one; it knows its remaining length and
/// runs from either end.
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
    /// Multiplies every sample by `gain`.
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
    /// Writes the interleaved frames of `src` into this view's planes, converting each value to
    /// the view's format: `plane(c)[i]` is frame `i`, channel `c` of `src`. Returns the number of
    /// values that did not fit the target format and were clipped.
    ///
    /// The planes give the width and the frame count `src` must hold.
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
    ///
    /// # Errors
    ///
    /// [`BufferError::LengthMismatch`] unless `src` holds exactly one sample per channel per
    /// frame, counted in samples. Nothing is written then.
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
