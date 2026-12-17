//! [`Series`] and [`SeriesMut`]: one value per frame, the shape of a novelty curve, an onset
//! strength, a pitch track or an RMS curve.

use core::ops::{Index, IndexMut};

use crate::{FrameCount, FrameIndex};

/// A read-only view of a series: a borrowed run of one value per frame, in time order.
///
/// A series is one number per frame, where a [`Spectrum`](crate::Spectrum) is one frame of many
/// columns. Its type tells a per-frame feature from a block of audio samples, which are both
/// slices of floats. It does not know the rate of its frames; a function that needs the time
/// between two frames takes it as an argument. There is no owned form: a function that builds a
/// series returns a `Vec<T>`, and a function that fills one takes a [`SeriesMut`].
///
/// ```
/// use tutti_spectrum::{FrameCount, FrameIndex, Series};
///
/// let novelty = [0.0f32, 0.5, 1.0, 0.25];
/// let series = Series::new(&novelty);
/// assert_eq!(series.len(), FrameCount::new(4));
/// assert_eq!(series.get(FrameIndex::new(2)), Some(&1.0));
/// assert_eq!(series.get(FrameIndex::new(4)), None);
/// ```
#[derive(Debug, PartialEq, Eq, Hash)]
pub struct Series<'a, T> {
    data: &'a [T],
}

impl<T> Clone for Series<'_, T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> Copy for Series<'_, T> {}

impl<'a, T> Series<'a, T> {
    /// Wraps `data` as a series, one value per frame. Any length is a series, so this cannot
    /// fail.
    #[inline]
    #[must_use]
    pub const fn new(data: &'a [T]) -> Self {
        Self { data }
    }

    /// Returns the number of frames, as a [`FrameCount`].
    #[inline]
    #[must_use]
    pub fn len(&self) -> FrameCount {
        FrameCount::new(self.data.len())
    }

    /// Whether the series has no frames.
    #[inline]
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.data.is_empty()
    }

    /// The value at `frame`, or `None` past the last.
    #[inline]
    #[must_use]
    pub fn get(&self, frame: FrameIndex) -> Option<&'a T> {
        self.data.get(frame.get())
    }

    /// The values, in time order, as the slice they are: the way out to code that takes one.
    #[inline]
    #[must_use]
    pub fn as_slice(&self) -> &'a [T] {
        self.data
    }

    /// Iterates the values in time order.
    #[inline]
    pub fn iter(&self) -> core::slice::Iter<'a, T> {
        self.data.iter()
    }
}

impl<T> Index<FrameIndex> for Series<'_, T> {
    type Output = T;

    /// # Panics
    ///
    /// If the frame is past the last.
    #[inline]
    fn index(&self, frame: FrameIndex) -> &T {
        &self.data[frame.get()]
    }
}

impl<'a, T> IntoIterator for Series<'a, T> {
    type Item = &'a T;
    type IntoIter = core::slice::Iter<'a, T>;

    fn into_iter(self) -> Self::IntoIter {
        self.data.iter()
    }
}

/// A series, writable: a borrowed run of one value per frame, which a function fills without
/// allocating.
///
/// ```
/// use tutti_spectrum::{FrameIndex, SeriesMut};
///
/// let mut out = [0.0f32; 3];
/// let mut series = SeriesMut::new(&mut out);
/// series[FrameIndex::new(1)] = 2.0;
/// for value in series.iter_mut() {
///     *value += 1.0;
/// }
/// assert_eq!(out, [1.0, 3.0, 1.0]);
/// ```
#[derive(Debug, PartialEq, Eq, Hash)]
pub struct SeriesMut<'a, T> {
    data: &'a mut [T],
}

impl<'a, T> SeriesMut<'a, T> {
    /// Wraps `data` as a writable series, one value per frame. Any length is a series, so this
    /// cannot fail.
    #[inline]
    #[must_use]
    pub const fn new(data: &'a mut [T]) -> Self {
        Self { data }
    }

    /// The series as a read-only one.
    #[inline]
    #[must_use]
    pub fn as_series(&self) -> Series<'_, T> {
        Series::new(self.data)
    }

    /// Reborrows the series with a shorter lifetime, so that this one can be used again
    /// afterwards.
    #[inline]
    #[must_use]
    pub fn reborrow(&mut self) -> SeriesMut<'_, T> {
        SeriesMut::new(self.data)
    }

    /// Returns the number of frames, as a [`FrameCount`].
    #[inline]
    #[must_use]
    pub fn len(&self) -> FrameCount {
        FrameCount::new(self.data.len())
    }

    /// Whether the series has no frames.
    #[inline]
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.data.is_empty()
    }

    /// The value at `frame`, writable, or `None` past the last.
    #[inline]
    #[must_use]
    pub fn get_mut(&mut self, frame: FrameIndex) -> Option<&mut T> {
        self.data.get_mut(frame.get())
    }

    /// The values as the slice they are, writable.
    #[inline]
    #[must_use]
    pub fn as_mut_slice(&mut self) -> &mut [T] {
        self.data
    }

    /// Iterates the values in time order, writable.
    #[inline]
    pub fn iter_mut(&mut self) -> core::slice::IterMut<'_, T> {
        self.data.iter_mut()
    }
}

impl<'a, T> IntoIterator for &'a mut SeriesMut<'_, T> {
    type Item = &'a mut T;
    type IntoIter = core::slice::IterMut<'a, T>;

    fn into_iter(self) -> Self::IntoIter {
        self.data.iter_mut()
    }
}

impl<T> Index<FrameIndex> for SeriesMut<'_, T> {
    type Output = T;

    /// # Panics
    ///
    /// If the frame is past the last.
    #[inline]
    fn index(&self, frame: FrameIndex) -> &T {
        &self.data[frame.get()]
    }
}

impl<T> IndexMut<FrameIndex> for SeriesMut<'_, T> {
    /// # Panics
    ///
    /// If the frame is past the last.
    #[inline]
    fn index_mut(&mut self, frame: FrameIndex) -> &mut T {
        &mut self.data[frame.get()]
    }
}

#[cfg(test)]
mod tests;
