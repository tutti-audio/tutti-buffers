//! [`InterleavedBuf`], the owned form of [`Interleaved`].

use crate::{BufferError, ChannelCount, Interleaved, InterleavedMut, Sample};
use alloc::collections::TryReserveError;
use alloc::vec;
use alloc::vec::Vec;
use tutti_units::Samples;

/// Owned interleaved audio: whole frames in one `Vec`, with the channel count that gives them
/// their stride.
///
/// The owner of what [`Interleaved`] borrows, as `PathBuf` is of `Path`: the samples and their
/// [`ChannelCount`] travel together, so they cannot be read at the wrong stride.
/// [`as_interleaved`](Self::as_interleaved) and
/// [`as_interleaved_mut`](Self::as_interleaved_mut) give the views.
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
    layout: ChannelCount,
}

impl<S: Sample> InterleavedBuf<S> {
    /// An empty buffer of frames `layout` wide.
    #[must_use]
    pub fn new(layout: ChannelCount) -> Self {
        Self::with_capacity(layout, Samples::ZERO)
    }

    /// An empty buffer with room for `capacity` frames.
    #[must_use]
    pub fn with_capacity(layout: ChannelCount, capacity: Samples) -> Self {
        Self {
            data: Vec::with_capacity(layout.interleaved_len(capacity)),
            layout,
        }
    }

    /// A buffer of `frames` frames of silence ([`Sample::SILENCE`]).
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
        }
    }

    /// Takes `data` as frames `layout` wide.
    ///
    /// # Errors
    ///
    /// [`BufferError::PartialFrame`] if `data` ends mid-frame, which is any non-empty `data` for
    /// [`ChannelCount::EMPTY`].
    pub fn from_vec(data: Vec<S>, layout: ChannelCount) -> Result<Self, BufferError> {
        // The one check of a view, run once for the owner.
        Interleaved::new(&data, layout)?;
        Ok(Self { data, layout })
    }

    /// The samples back as a `Vec`.
    #[must_use]
    pub fn into_vec(self) -> Vec<S> {
        self.data
    }

    /// The channel count: the stride.
    #[inline]
    #[must_use]
    pub const fn channels(&self) -> ChannelCount {
        self.layout
    }

    /// The frame count, not the sample count.
    #[inline]
    #[must_use]
    pub fn frames(&self) -> Samples {
        self.layout.from_interleaved_len(self.data.len())
    }

    /// Whether there are no frames.
    #[inline]
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.data.is_empty()
    }

    /// The frames as a view.
    #[inline]
    #[must_use]
    pub fn as_interleaved(&self) -> Interleaved<'_, S> {
        match Interleaved::new(&self.data, self.layout) {
            Ok(view) => view,
            Err(_) => unreachable!("an InterleavedBuf holds whole frames"),
        }
    }

    /// The frames as a writable view. The length cannot change through it.
    #[inline]
    #[must_use]
    pub fn as_interleaved_mut(&mut self) -> InterleavedMut<'_, S> {
        match InterleavedMut::new(&mut self.data, self.layout) {
            Ok(view) => view,
            Err(_) => unreachable!("an InterleavedBuf holds whole frames"),
        }
    }

    /// Appends the frames of `block`.
    ///
    /// # Errors
    ///
    /// [`BufferError::WidthMismatch`] if `block` is not [`channels`](Self::channels) wide. Nothing is
    /// appended then.
    pub fn append(&mut self, block: Interleaved<'_, S>) -> Result<(), BufferError> {
        crate::bounds::same_layout(block.channels(), self.layout)?;
        self.data.extend_from_slice(block.samples());
        Ok(())
    }

    /// Removes every frame, keeping the room.
    pub fn clear(&mut self) {
        self.data.clear();
    }

    /// Reserves room for `frames` more frames.
    pub fn reserve(&mut self, frames: Samples) {
        self.data.reserve_exact(self.layout.interleaved_len(frames));
    }

    /// Reserves room for `frames` more frames, or reports that the allocator refused.
    ///
    /// # Errors
    ///
    /// [`TryReserveError`] when the room cannot be had.
    pub fn try_reserve(&mut self, frames: Samples) -> Result<(), TryReserveError> {
        self.data
            .try_reserve_exact(self.layout.interleaved_len(frames))
    }
}
