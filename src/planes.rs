//! [`Planes`] and [`PlanesMut`]: one equal-length run per channel in one block of memory, and
//! [`StereoPlanes`], the two-channel case.

use crate::{BufferError, ChannelCount, ChannelIndex, Interleaved, Sample, bounds, sample};
use core::fmt;
use core::iter::FusedIterator;
use core::ops::Range;
use tutti_units::{ClippedSamples, Db, Samples};

/// The right channel of a stereo pair.
const RIGHT: ChannelIndex = match ChannelIndex::new(1) {
    Some(index) => index,
    None => panic!("1 is below u16::MAX"),
};

/// The samples `layout` planes of `frames` frames, `stride` frames apart, span: the last plane
/// ends at `frames`, with no padding after it.
///
/// # Errors
///
/// [`BufferError::ZeroWidth`] for no channels and [`BufferError::Stride`] for a stride below the
/// frame count, where planes would overlap.
fn span(layout: ChannelCount, frames: Samples, stride: Samples) -> Result<usize, BufferError> {
    if layout == ChannelCount::EMPTY {
        return Err(BufferError::ZeroWidth);
    }
    if stride < frames {
        return Err(BufferError::Stride { stride, frames });
    }
    Ok((layout.count() - 1)
        .saturating_mul(stride.get())
        .saturating_add(frames.get()))
}

/// Checks that `len` samples are the `needed` ones, or at least them when `padded`.
fn check_len(len: usize, needed: usize, padded: bool) -> Result<(), BufferError> {
    if len == needed || (padded && len > needed) {
        Ok(())
    } else {
        Err(BufferError::PlanesLen { len, needed })
    }
}

/// The samples a view over a frame range of planes spans: its first plane starts `start`
/// frames in and every plane covers `frames`.
fn sub_span(layout: ChannelCount, stride: usize, r: &Range<Samples>) -> Range<usize> {
    let frames = r.end.saturating_sub(r.start).get();
    let start = r.start.get();
    let planes_before_last = layout.count().saturating_sub(1);
    if layout == ChannelCount::EMPTY {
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

/// Borrowed planar audio: one equal-length run per channel, in one block of memory.
///
/// Plane `c` is `frames` samples starting `c * stride` samples into the block, so the planes
/// lie one after another (stride equal to the frame count), or apart with padding between
/// them (a stride past it), as a ring or an arena allocates them. One representation covers
/// both, and a [`slice`](Self::slice) of frames keeps the stride. The block holds exactly the
/// samples the planes span: the last plane ends the block.
///
/// Construction checks once that there is at least one plane and that the block holds the
/// planes; nothing after it re-checks.
///
/// [`default`](Default::default) is the view of no channels and no frames: the one `Planes`
/// that [`new`](Self::new) would refuse, there to stand where a view is wanted and none is.
///
/// Two views are equal when they have the same width and every plane holds the same samples
/// over the frames the view covers.
///
/// ```
/// use tutti_buffers::{ChannelCount, Planes};
/// use tutti_units::Samples;
///
/// let block = [1.0f32, 2.0, 3.0, 4.0, 5.0, 6.0]; // two planes of three frames
/// let planes = Planes::new(&block, ChannelCount::STEREO, Samples::new(3))?;
/// assert_eq!(planes.frames(), Samples::new(3));
/// assert_eq!(planes.plane(1), &[4.0, 5.0, 6.0]);
/// assert_eq!(planes.iter().len(), 2);
/// assert!(Planes::new(&block[..5], ChannelCount::STEREO, Samples::new(3)).is_err());
/// # Ok::<(), tutti_buffers::BufferError>(())
/// ```
#[derive(Clone, Copy)]
pub struct Planes<'a, S: Sample = f32> {
    data: &'a [S],
    stride: usize,
    layout: ChannelCount,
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
            layout: ChannelCount::MONO,
            data,
        }
    }

    /// Wraps `data` as `layout` planes of `frames` frames, one after another (stride `frames`).
    ///
    /// # Errors
    ///
    /// [`BufferError::ZeroWidth`] for no channels and [`BufferError::PlanesLen`] if `data` is
    /// not exactly `layout` times `frames` samples. Nothing is truncated.
    pub fn new(data: &'a [S], layout: ChannelCount, frames: Samples) -> Result<Self, BufferError> {
        let needed = span(layout, frames, frames)?;
        check_len(data.len(), needed, false)?;
        Ok(Self::flat(data, layout, frames))
    }

    /// Wraps `data` as `layout` planes of `frames` frames, `stride` frames apart, the last plane
    /// ending where the view does. Samples of `data` past that are not part of the view.
    ///
    /// # Errors
    ///
    /// [`BufferError::ZeroWidth`] for no channels, [`BufferError::Stride`] if `stride` is below
    /// `frames`, and [`BufferError::PlanesLen`] if `data` is shorter than the planes span.
    pub fn with_stride(
        data: &'a [S],
        layout: ChannelCount,
        frames: Samples,
        stride: Samples,
    ) -> Result<Self, BufferError> {
        let needed = span(layout, frames, stride)?;
        check_len(data.len(), needed, true)?;
        Ok(Self {
            data: &data[..needed],
            stride: stride.get(),
            layout,
            frames,
        })
    }

    /// The view of `layout` planes of `frames` frames laid one after another in `data`, which
    /// holds exactly their samples. The caller holds that invariant.
    pub(crate) fn flat(data: &'a [S], layout: ChannelCount, frames: Samples) -> Self {
        Self {
            data,
            stride: frames.get(),
            layout,
            frames,
        }
    }

    /// Returns the width: the number of planes.
    #[inline]
    #[must_use]
    pub const fn channels(&self) -> ChannelCount {
        self.layout
    }

    /// Returns the frame count of every plane.
    #[inline]
    #[must_use]
    pub const fn frames(&self) -> Samples {
        self.frames
    }

    /// Returns the frames from the start of one plane to the start of the next.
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
                self.layout.count()
            ),
        }
    }

    /// Returns channel `c`, or `None` past the last.
    #[inline]
    #[must_use]
    pub fn get_plane(&self, c: usize) -> Option<&'a [S]> {
        (c < self.layout.count()).then(|| {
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
            channels: 0..self.layout.count(),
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
    pub fn slice(&self, frames: Range<Samples>) -> Planes<'a, S> {
        self.run(&bounds::slice(&frames, self.frames))
    }

    /// Returns the sub-run of every plane covering a frame range, or `None` if
    /// the range is out of bounds.
    #[inline]
    #[must_use]
    pub fn get_slice(&self, frames: Range<Samples>) -> Option<Planes<'a, S>> {
        bounds::get(&frames, self.frames).map(|r| self.run(&r))
    }

    /// The sub-run of an in-bounds frame range.
    #[inline]
    fn run(&self, r: &Range<Samples>) -> Planes<'a, S> {
        Planes {
            data: &self.data[sub_span(self.layout, self.stride, r)],
            frames: r.end.saturating_sub(r.start),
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
                self.layout.count()
            ),
        }
    }

    /// Returns the planes of a channel range, or `None` if the range is out of bounds. An empty
    /// range is the empty view.
    #[must_use]
    pub fn get_slice_channels(&self, channels: Range<usize>) -> Option<Planes<'a, S>> {
        let span = channel_span(self.layout, self.stride, self.frames, &channels)?;
        let layout = ChannelCount::try_from(channels.len()).ok()?;
        Some(if layout == ChannelCount::EMPTY {
            Self::default()
        } else {
            Planes {
                data: &self.data[span],
                layout,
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
    pub fn split_at(&self, at: Samples) -> (Planes<'a, S>, Planes<'a, S>) {
        let at = bounds::split(at, self.frames);
        (
            self.run(&(Samples::new(0)..at)),
            self.run(&(at..self.frames)),
        )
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
            layout: ChannelCount::EMPTY,
            frames: Samples::new(0),
        }
    }
}

impl<S: Sample> PartialEq for Planes<'_, S> {
    fn eq(&self, other: &Self) -> bool {
        self.layout == other.layout
            && self.frames == other.frames
            && self.iter().zip(other.iter()).all(|(a, b)| a == b)
    }
}

impl<S: Sample> fmt::Debug for Planes<'_, S> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Planes")
            .field("frames", &self.frames)
            .field("layout", &self.layout)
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

/// The write side of [`Planes`], over one `&mut` block.
///
/// [`iter_mut`](Self::iter_mut) yields one `&mut [S]` per channel, disjoint by splitting the
/// block at the stride. [`slice_mut`](Self::slice_mut) narrows every plane to a frame range,
/// and [`as_planes`](Self::as_planes) reads the current contents of every channel, for a kernel
/// that writes in place.
///
/// `default` is the view of no channels and no frames.
///
/// ```
/// use tutti_buffers::{ChannelCount, PlanesMut};
/// use tutti_units::Samples;
///
/// let mut block = [0.0f32; 8]; // two planes of four frames
/// let mut out = PlanesMut::new(&mut block, ChannelCount::STEREO, Samples::new(4))?;
/// for (c, plane) in out.slice_mut(Samples::new(2)..Samples::new(4)).iter_mut().enumerate() {
///     plane.fill(c as f32 + 1.0);
/// }
/// assert_eq!(out.as_planes().plane(1), &[0.0, 0.0, 2.0, 2.0]);
/// assert_eq!(block, [0.0, 0.0, 1.0, 1.0, 0.0, 0.0, 2.0, 2.0]);
/// # Ok::<(), tutti_buffers::BufferError>(())
/// ```
pub struct PlanesMut<'a, S: Sample = f32> {
    data: &'a mut [S],
    stride: usize,
    layout: ChannelCount,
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
            layout: ChannelCount::MONO,
            data,
        }
    }

    /// Wraps `data` as `layout` writable planes of `frames` frames, one after another.
    ///
    /// # Errors
    ///
    /// The same as [`Planes::new`].
    pub fn new(
        data: &'a mut [S],
        layout: ChannelCount,
        frames: Samples,
    ) -> Result<Self, BufferError> {
        let needed = span(layout, frames, frames)?;
        check_len(data.len(), needed, false)?;
        Ok(Self::flat(data, layout, frames))
    }

    /// Wraps `data` as `layout` writable planes of `frames` frames, `stride` frames apart.
    ///
    /// # Errors
    ///
    /// The same as [`Planes::with_stride`].
    pub fn with_stride(
        data: &'a mut [S],
        layout: ChannelCount,
        frames: Samples,
        stride: Samples,
    ) -> Result<Self, BufferError> {
        let needed = span(layout, frames, stride)?;
        check_len(data.len(), needed, true)?;
        Ok(Self {
            data: &mut data[..needed],
            stride: stride.get(),
            layout,
            frames,
        })
    }

    /// The view of `layout` planes of `frames` frames laid one after another in `data`, which
    /// holds exactly their samples. The caller holds that invariant.
    pub(crate) fn flat(data: &'a mut [S], layout: ChannelCount, frames: Samples) -> Self {
        Self {
            data,
            stride: frames.get(),
            layout,
            frames,
        }
    }

    /// Returns the width: the number of planes.
    #[inline]
    #[must_use]
    pub const fn channels(&self) -> ChannelCount {
        self.layout
    }

    /// Returns the frame count of every plane.
    #[inline]
    #[must_use]
    pub const fn frames(&self) -> Samples {
        self.frames
    }

    /// Returns the frames from the start of one plane to the start of the next.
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
            layout: self.layout,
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
            layout: self.layout,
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
        let channels = self.layout.count();
        match self.get_plane_mut(c) {
            Some(plane) => plane,
            None => panic!("channel {c} is out of bounds for {channels} channels"),
        }
    }

    /// Returns channel `c` writable, or `None` past the last.
    #[inline]
    #[must_use]
    pub fn get_plane_mut(&mut self, c: usize) -> Option<&mut [S]> {
        (c < self.layout.count()).then(|| {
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
            channels: self.layout.count(),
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
    pub fn slice(&self, frames: Range<Samples>) -> Planes<'_, S> {
        self.as_planes().slice(frames)
    }

    /// Returns every plane narrowed to a frame range, read-only, or `None` if
    /// the range is out of bounds.
    #[inline]
    #[must_use]
    pub fn get_slice(&self, frames: Range<Samples>) -> Option<Planes<'_, S>> {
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
    pub fn slice_mut(&mut self, frames: Range<Samples>) -> PlanesMut<'_, S> {
        let r = bounds::slice(&frames, self.frames);
        self.run_mut(&r)
    }

    /// Returns every plane narrowed to a frame range, or `None` if the range is
    /// out of bounds.
    #[inline]
    #[must_use]
    pub fn get_slice_mut(&mut self, frames: Range<Samples>) -> Option<PlanesMut<'_, S>> {
        bounds::get(&frames, self.frames).map(|r| self.run_mut(&r))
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
                layout,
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
        let count = self.layout.count();
        let (layout, span) = match channel_span(self.layout, self.stride, self.frames, &channels)
            .zip(ChannelCount::try_from(channels.len()).ok())
        {
            Some((span, layout)) => (layout, span),
            None => panic!("channels {channels:?} are out of bounds for {count} channels"),
        };
        PlanesMut {
            data: &mut self.data[span],
            stride: self.stride,
            layout,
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
        let count = self.layout.count();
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
    fn run_mut(&mut self, r: &Range<Samples>) -> PlanesMut<'_, S> {
        PlanesMut {
            data: &mut self.data[sub_span(self.layout, self.stride, r)],
            stride: self.stride,
            layout: self.layout,
            frames: r.end.saturating_sub(r.start),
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
            layout: view.layout,
            frames: view.frames,
        }
    }
}

impl<S: Sample> Default for PlanesMut<'_, S> {
    /// No planes, no frames: the empty view, the write side of
    /// [`Planes::default`]. [`new`](PlanesMut::new) would refuse it.
    fn default() -> Self {
        Self {
            data: &mut [],
            stride: 0,
            layout: ChannelCount::EMPTY,
            frames: Samples::new(0),
        }
    }
}

impl<S: Sample> fmt::Debug for PlanesMut<'_, S> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PlanesMut")
            .field("frames", &self.frames)
            .field("layout", &self.layout)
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
    /// Multiplies every sample of every plane by `gain`: the apply half of a
    /// measure-then-apply normalization.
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
    /// Deinterleaves `src` into this view's planes, converting to its format:
    /// `plane(c)[i]` is frame `i`, channel `c` of `src`. Returns how many values clipped.
    ///
    /// ```
    /// use tutti_buffers::{ChannelCount, Interleaved, PlanesMut};
    /// use tutti_units::Samples;
    ///
    /// let audio = [0.5f32, -0.5, 0.25, 0.0]; // two stereo frames
    /// let mut block = [0.0f32; 4];
    /// PlanesMut::new(&mut block, ChannelCount::STEREO, Samples::new(2))?
    ///     .deinterleave_from(Interleaved::new(&audio, ChannelCount::STEREO)?)?;
    /// assert_eq!(block, [0.5, 0.25, -0.5, 0.0]);
    /// # Ok::<(), tutti_buffers::BufferError>(())
    /// ```
    ///
    /// # Errors
    ///
    /// [`BufferError::WidthMismatch`] if the two widths differ and
    /// [`BufferError::LengthMismatch`] if the frame counts differ. Nothing is written then.
    pub fn deinterleave_from<A: Sample>(
        &mut self,
        src: Interleaved<'_, A>,
    ) -> Result<ClippedSamples, BufferError> {
        bounds::same_shape(src.channels(), self.channels(), src.frames(), self.frames())?;
        let stride = src.channels().count();
        let mut clips = ClippedSamples::ZERO;
        for (c, plane) in self.iter_mut().enumerate() {
            let from = src.samples().iter().skip(c).step_by(stride);
            clips += sample::convert_run(from, plane);
        }
        Ok(clips)
    }
}

/// Two equal-length channel planes: the deinterleaved stereo pair that
/// correlation and amplitude metering consume.
///
/// Mid/side and L/R correlation are defined at exactly two channels, so the
/// arity is in the type rather than a [`Planes`](crate::Planes) of any width.
/// Construction checks that the lengths agree, so a measurement never divides
/// by the wrong count. The pair is read-only: nothing writes a stereo pair as
/// one value.
///
/// ```
/// use tutti_buffers::StereoPlanes;
/// use tutti_units::Samples;
///
/// let (l, r) = ([1.0f32, 2.0], [3.0, 4.0]);
/// let pair = StereoPlanes::new(&l, &r)?;
/// assert_eq!(pair.frames(), Samples::new(2));
/// assert!(StereoPlanes::new(&l, &r[..1]).is_err());
/// # Ok::<(), tutti_buffers::BufferError>(())
/// ```
#[derive(Clone, Copy, Default, PartialEq)]
pub struct StereoPlanes<'a, S: Sample = f32> {
    left: &'a [S],
    right: &'a [S],
}

impl<'a, S: Sample> StereoPlanes<'a, S> {
    /// Pairs two planes.
    ///
    /// # Errors
    ///
    /// [`BufferError::RaggedPlane`] if the right plane's length differs from
    /// the left's.
    #[inline]
    pub const fn new(left: &'a [S], right: &'a [S]) -> Result<Self, BufferError> {
        if left.len() == right.len() {
            Ok(Self { left, right })
        } else {
            Err(BufferError::RaggedPlane {
                plane: RIGHT,
                expected: Samples::new(left.len()),
                found: Samples::new(right.len()),
            })
        }
    }

    /// Returns the frames in each plane.
    #[inline]
    #[must_use]
    pub const fn frames(&self) -> Samples {
        Samples::new(self.left.len())
    }

    /// Returns the width, always [`ChannelCount::STEREO`].
    #[inline]
    #[must_use]
    pub const fn channels(&self) -> ChannelCount {
        ChannelCount::STEREO
    }

    /// Returns whether the planes are empty.
    #[inline]
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.left.is_empty()
    }

    /// Returns the left plane.
    #[inline]
    #[must_use]
    pub const fn left(&self) -> &'a [S] {
        self.left
    }

    /// Returns the right plane.
    #[inline]
    #[must_use]
    pub const fn right(&self) -> &'a [S] {
        self.right
    }

    /// Returns channel `c`: 0 is the left plane, 1 the right.
    ///
    /// # Panics
    ///
    /// If `c` is not 0 or 1.
    #[inline]
    #[must_use]
    #[track_caller]
    pub fn plane(&self, c: usize) -> &'a [S] {
        match self.get_plane(c) {
            Some(plane) => plane,
            None => panic!("channel {c} is out of bounds for 2 channels"),
        }
    }

    /// Returns channel `c`, or `None` past the right plane.
    #[inline]
    #[must_use]
    pub const fn get_plane(&self, c: usize) -> Option<&'a [S]> {
        match c {
            0 => Some(self.left),
            1 => Some(self.right),
            _ => None,
        }
    }

    /// Returns the sub-run of both planes covering a frame range.
    ///
    /// # Panics
    ///
    /// If the range is out of bounds.
    #[inline]
    #[must_use]
    #[track_caller]
    pub fn slice(&self, frames: Range<Samples>) -> StereoPlanes<'a, S> {
        let r = bounds::indices(bounds::slice(&frames, self.frames()));
        StereoPlanes {
            left: &self.left[r.clone()],
            right: &self.right[r],
        }
    }

    /// Returns the sub-run of both planes covering a frame range, or `None` if
    /// the range is out of bounds.
    #[inline]
    #[must_use]
    pub fn get_slice(&self, frames: Range<Samples>) -> Option<StereoPlanes<'a, S>> {
        bounds::get(&frames, self.frames()).map(|r| {
            let r = bounds::indices(r);
            StereoPlanes {
                left: &self.left[r.clone()],
                right: &self.right[r],
            }
        })
    }

    /// Splits into the first `at` frames and the rest.
    ///
    /// # Panics
    ///
    /// If `at` is past [`frames`](Self::frames).
    #[inline]
    #[must_use]
    #[track_caller]
    pub fn split_at(&self, at: Samples) -> (StereoPlanes<'a, S>, StereoPlanes<'a, S>) {
        let at = bounds::split(at, self.frames()).get();
        let ((l0, l1), (r0, r1)) = (self.left.split_at(at), self.right.split_at(at));
        (
            StereoPlanes {
                left: l0,
                right: r0,
            },
            StereoPlanes {
                left: l1,
                right: r1,
            },
        )
    }
}

impl<S: Sample> fmt::Debug for StereoPlanes<'_, S> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("StereoPlanes")
            .field("frames", &self.frames())
            .finish()
    }
}
