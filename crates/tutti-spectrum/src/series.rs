//! [`Series`] and [`SeriesMut`]: one value per frame, such as a loudness curve or a pitch track.

use core::ops::{Index, IndexMut};

use crate::{FrameCount, FrameIndex};

/// One value for each frame, in time order, such as a loudness curve or a pitch track.
///
/// A [`Spectrum`](crate::Spectrum) is many values for one frame; a series is one value for many
/// frames. The type keeps such a curve apart from a slice of audio samples.
///
/// # Examples
///
/// ```
/// use tutti_spectrum::{FrameCount, FrameIndex, Series};
///
/// let onsets = [0.0f32, 0.5, 1.0, 0.25];
/// let series = Series::new(&onsets);
/// assert_eq!(series.len(), FrameCount::new(4));
/// assert_eq!(series.get(FrameIndex::new(2)), Some(&1.0));
/// assert_eq!(series.get(FrameIndex::new(4)), None);
/// ```
///
/// It does not know the time between frames; keep that beside it. There is no owned form: code that
/// makes a series returns a `Vec`, and code that fills one takes a [`SeriesMut`].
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
    /// Wraps `data` as a series. Any length is allowed, so this cannot fail.
    ///
    /// See [`Series`](Self#examples) for an example.
    #[inline]
    #[must_use]
    pub const fn new(data: &'a [T]) -> Self {
        Self { data }
    }

    /// Returns the number of frames.
    #[inline]
    #[must_use]
    pub fn len(&self) -> FrameCount {
        FrameCount::new(self.data.len())
    }

    /// Returns `true` if there are no frames.
    #[inline]
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.data.is_empty()
    }

    /// Returns the value at `frame`, or `None` past the last. The type's example shows both.
    #[inline]
    #[must_use]
    pub fn get(&self, frame: FrameIndex) -> Option<&'a T> {
        self.data.get(frame.get())
    }

    /// Returns the values as a plain slice.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_spectrum::Series;
    ///
    /// assert_eq!(Series::new(&[1, 2]).as_slice(), [1, 2]);
    /// ```
    #[inline]
    #[must_use]
    pub fn as_slice(&self) -> &'a [T] {
        self.data
    }

    /// Returns an iterator over the values in time order.
    ///
    /// # Examples
    ///
    /// Finding the loudest frame:
    ///
    /// ```
    /// use tutti_spectrum::Series;
    ///
    /// let loudness = [0.2f32, 0.8, 0.4];
    /// let loudest = Series::new(&loudness).iter().copied().fold(0.0, f32::max);
    /// assert_eq!(loudest, 0.8);
    /// ```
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

/// A series that you can write, for a function that fills one without allocating.
///
/// # Examples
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
    /// Wraps `data` as a writable series. Any length is allowed.
    ///
    /// See [`SeriesMut`](Self#examples) for an example.
    #[inline]
    #[must_use]
    pub const fn new(data: &'a mut [T]) -> Self {
        Self { data }
    }

    /// Returns the series as a read-only one.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_spectrum::SeriesMut;
    ///
    /// let mut data = [1];
    /// assert_eq!(SeriesMut::new(&mut data).as_series().as_slice(), [1]);
    /// ```
    #[inline]
    #[must_use]
    pub fn as_series(&self) -> Series<'_, T> {
        Series::new(self.data)
    }

    /// Returns a shorter-lived view, so that you can pass it on and use this one again.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_spectrum::SeriesMut;
    ///
    /// fn count_up(mut out: SeriesMut<'_, usize>) {
    ///     out.iter_mut().enumerate().for_each(|(i, x)| *x = i);
    /// }
    ///
    /// let mut data = [0; 3];
    /// let mut series = SeriesMut::new(&mut data);
    /// count_up(series.reborrow());
    /// assert_eq!(series.as_mut_slice(), [0, 1, 2]);
    /// ```
    #[inline]
    #[must_use]
    pub fn reborrow(&mut self) -> SeriesMut<'_, T> {
        SeriesMut::new(self.data)
    }

    /// Returns the number of frames.
    #[inline]
    #[must_use]
    pub fn len(&self) -> FrameCount {
        FrameCount::new(self.data.len())
    }

    /// Returns `true` if there are no frames.
    #[inline]
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.data.is_empty()
    }

    /// Returns the value at `frame`, writable, or `None` past the last.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_spectrum::{FrameIndex, SeriesMut};
    ///
    /// let mut data = [0];
    /// let mut series = SeriesMut::new(&mut data);
    /// assert!(series.get_mut(FrameIndex::new(1)).is_none());
    /// *series.get_mut(FrameIndex::new(0)).unwrap() = 3;
    /// assert_eq!(data, [3]);
    /// ```
    #[inline]
    #[must_use]
    pub fn get_mut(&mut self, frame: FrameIndex) -> Option<&mut T> {
        self.data.get_mut(frame.get())
    }

    /// Returns the values as a writable slice.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_spectrum::SeriesMut;
    ///
    /// let mut data = [1.0f32; 2];
    /// SeriesMut::new(&mut data).as_mut_slice().fill(0.0);
    /// assert_eq!(data, [0.0; 2]);
    /// ```
    #[inline]
    #[must_use]
    pub fn as_mut_slice(&mut self) -> &mut [T] {
        self.data
    }

    /// Returns an iterator over the values, writable. The type's example shows it.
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
