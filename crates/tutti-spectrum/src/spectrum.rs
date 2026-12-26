//! [`Spectrum`] and [`SpectrumMut`]: one frame of values, one per column.

use core::marker::PhantomData;
use core::ops::{Index, IndexMut, RangeBounds};

use crate::range::resolve;
use crate::{Axis, Bin, ColumnCount, ColumnIndex, Dynamic, GridError, PitchClass};

/// One frame of a spectrogram: a borrowed row of values, one per column.
///
/// `C` is the kind of column, frequency bins unless you say otherwise. `T` is the value: usually a
/// [`Complex`](crate::Complex) from a transform, or a float.
///
/// # Examples
///
/// ```
/// use tutti_spectrum::{Bin, ColumnIndex, Spectrum};
///
/// let frame = Spectrum::<f32, Bin>::new(&[0.0, 0.5, 1.0, 0.25]);
/// assert_eq!(frame.len().get(), 4);
/// assert_eq!(frame.get(ColumnIndex::new(2)), Some(&1.0));
/// assert_eq!(frame.get(ColumnIndex::new(4)), None);
/// ```
///
/// Indexing with `[]` panics where [`get`](Self::get) returns `None`.
#[derive(Debug, PartialEq, Eq, Hash)]
pub struct Spectrum<'a, T, C: Axis = Bin> {
    data: &'a [T],
    axis: PhantomData<fn() -> C>,
}

impl<T, C: Axis> Clone for Spectrum<'_, T, C> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T, C: Axis> Copy for Spectrum<'_, T, C> {}

impl<'a, T, C: Axis> Spectrum<'a, T, C> {
    /// A frame of `data`, which the caller has checked is `C`'s width.
    #[inline]
    pub(crate) const fn of_row(data: &'a [T]) -> Self {
        Self {
            data,
            axis: PhantomData,
        }
    }

    /// Wraps `data` as a frame, checking its length.
    ///
    /// Use it for [`PitchClass`](crate::PitchClass); for other kinds, [`new`](Self::new) cannot
    /// fail.
    ///
    /// # Errors
    ///
    /// Returns [`GridError::Width`] if the kind has a fixed width and `data` has another length.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_spectrum::{PitchClass, Spectrum};
    ///
    /// let chroma = [0.0f32; 12];
    /// assert!(Spectrum::<f32, PitchClass>::try_new(&chroma).is_ok());
    /// assert!(Spectrum::<f32, PitchClass>::try_new(&chroma[..7]).is_err());
    /// ```
    pub fn try_new(data: &'a [T]) -> Result<Self, GridError> {
        ColumnCount::<C>::try_new(data.len())?;
        Ok(Self::of_row(data))
    }

    /// Returns the number of columns.
    #[inline]
    #[must_use]
    pub fn len(&self) -> ColumnCount<C> {
        // The width is the axis's whenever the axis fixes it: the constructors check it.
        ColumnCount::of(self.data.len())
    }

    /// Returns `true` if there are no columns.
    #[inline]
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.data.is_empty()
    }

    /// Returns the value in `column`, or `None` if there is no such column.
    ///
    /// The type's example shows both.
    #[inline]
    #[must_use]
    pub fn get(&self, column: ColumnIndex<C>) -> Option<&'a T> {
        self.data.get(column.get())
    }

    /// Returns the values as a plain slice.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_spectrum::{Bin, Spectrum};
    ///
    /// let frame = Spectrum::<_, Bin>::new(&[1, 4, 2]);
    /// assert_eq!(frame.as_slice().iter().max(), Some(&4));
    /// ```
    #[inline]
    #[must_use]
    pub fn as_slice(&self) -> &'a [T] {
        self.data
    }

    /// Returns an iterator over the values in column order.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_spectrum::{Bin, Spectrum};
    ///
    /// let power: f32 = Spectrum::<_, Bin>::new(&[1.0f32, 2.0]).iter().map(|x| x * x).sum();
    /// assert_eq!(power, 5.0);
    /// ```
    #[inline]
    pub fn iter(&self) -> core::slice::Iter<'a, T> {
        self.data.iter()
    }
}

impl<'a, T, C: Dynamic> Spectrum<'a, T, C> {
    /// Wraps `data` as a frame.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_spectrum::{Band, Spectrum};
    ///
    /// let bands = Spectrum::<f32, Band>::new(&[]);
    /// assert!(bands.is_empty());
    /// ```
    #[inline]
    #[must_use]
    pub const fn new(data: &'a [T]) -> Self {
        Self::of_row(data)
    }

    /// Returns the part of the frame in a range of columns.
    ///
    /// It exists only for [`Dynamic`] kinds.
    ///
    /// # Panics
    ///
    /// Panics if the range is out of bounds.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_spectrum::{Bin, Spectrum};
    ///
    /// let data = [0, 1, 2, 3, 4];
    /// let frame = Spectrum::<_, Bin>::new(&data);
    /// assert_eq!(frame.slice(1..4).as_slice(), &[1, 2, 3]);
    /// ```
    #[must_use]
    #[track_caller]
    pub fn slice(&self, columns: impl RangeBounds<usize>) -> Spectrum<'a, T, C> {
        Spectrum::of_row(&self.data[resolve(&columns, self.data.len())])
    }
}

impl<'a, T> Spectrum<'a, T, PitchClass> {
    /// Wraps twelve values as a pitch class frame. An array of twelve cannot be the wrong length.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_spectrum::Spectrum;
    ///
    /// let chroma = [0u8; 12];
    /// assert_eq!(Spectrum::of_classes(&chroma).len().get(), 12);
    /// ```
    #[inline]
    #[must_use]
    pub const fn of_classes(classes: &'a [T; 12]) -> Self {
        Self::of_row(classes.as_slice())
    }
}

impl<T, C: Axis> Index<ColumnIndex<C>> for Spectrum<'_, T, C> {
    type Output = T;

    /// # Panics
    ///
    /// If the column is past the last.
    #[inline]
    fn index(&self, column: ColumnIndex<C>) -> &T {
        &self.data[column.get()]
    }
}

impl<'a, T, C: Axis> IntoIterator for Spectrum<'a, T, C> {
    type Item = &'a T;
    type IntoIter = core::slice::Iter<'a, T>;

    fn into_iter(self) -> Self::IntoIter {
        self.data.iter()
    }
}

/// One frame of values that you can write.
///
/// # Examples
///
/// ```
/// use tutti_spectrum::{Coefficient, ColumnIndex, SpectrumMut};
///
/// let mut out = [0.0f64; 3];
/// let mut frame = SpectrumMut::<f64, Coefficient>::new(&mut out);
/// frame.fill(1.0);
/// frame[ColumnIndex::new(0)] = 2.0;
/// assert_eq!(out, [2.0, 1.0, 1.0]);
/// ```
#[derive(Debug, PartialEq, Eq, Hash)]
pub struct SpectrumMut<'a, T, C: Axis = Bin> {
    data: &'a mut [T],
    axis: PhantomData<fn() -> C>,
}

impl<'a, T, C: Axis> SpectrumMut<'a, T, C> {
    /// A frame of `data`, which the caller has checked is `C`'s width.
    #[inline]
    pub(crate) const fn of_row(data: &'a mut [T]) -> Self {
        Self {
            data,
            axis: PhantomData,
        }
    }

    /// Wraps `data` as a writable frame, checking its length.
    ///
    /// # Errors
    ///
    /// Returns [`GridError::Width`] if the kind has a fixed width and `data` has another length.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_spectrum::{PitchClass, SpectrumMut};
    ///
    /// assert!(SpectrumMut::<f32, PitchClass>::try_new(&mut [0.0; 11]).is_err());
    /// ```
    pub fn try_new(data: &'a mut [T]) -> Result<Self, GridError> {
        ColumnCount::<C>::try_new(data.len())?;
        Ok(Self::of_row(data))
    }

    /// The value at `column`, borrowed for as long as the frame is.
    #[inline]
    pub(crate) fn into_value(self, column: ColumnIndex<C>) -> Option<&'a mut T> {
        self.data.get_mut(column.get())
    }

    /// Returns the frame as a read-only one.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_spectrum::{Bin, ColumnIndex, SpectrumMut};
    ///
    /// let mut data = [7];
    /// let frame = SpectrumMut::<_, Bin>::new(&mut data);
    /// assert_eq!(frame.as_spectrum().get(ColumnIndex::new(0)), Some(&7));
    /// ```
    #[inline]
    #[must_use]
    pub fn as_spectrum(&self) -> Spectrum<'_, T, C> {
        Spectrum::of_row(self.data)
    }

    /// Returns a shorter-lived view, so that you can pass it on and use this one again.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_spectrum::{Bin, SpectrumMut};
    ///
    /// fn clear(mut frame: SpectrumMut<'_, f32>) {
    ///     frame.fill(0.0);
    /// }
    ///
    /// let mut data = [1.0f32];
    /// let mut frame = SpectrumMut::<f32, Bin>::new(&mut data);
    /// clear(frame.reborrow());
    /// assert_eq!(frame.as_mut_slice(), [0.0]);
    /// ```
    #[inline]
    #[must_use]
    pub fn reborrow(&mut self) -> SpectrumMut<'_, T, C> {
        SpectrumMut::of_row(self.data)
    }

    /// Returns the number of columns.
    #[inline]
    #[must_use]
    pub fn len(&self) -> ColumnCount<C> {
        self.as_spectrum().len()
    }

    /// Returns `true` if there are no columns.
    #[inline]
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.data.is_empty()
    }

    /// Returns the value in `column`, writable, or `None` if there is no such column.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_spectrum::{Bin, ColumnIndex, SpectrumMut};
    ///
    /// let mut data = [0];
    /// let mut frame = SpectrumMut::<_, Bin>::new(&mut data);
    /// assert!(frame.get_mut(ColumnIndex::new(1)).is_none());
    /// *frame.get_mut(ColumnIndex::new(0)).unwrap() = 5;
    /// assert_eq!(data, [5]);
    /// ```
    #[inline]
    #[must_use]
    pub fn get_mut(&mut self, column: ColumnIndex<C>) -> Option<&mut T> {
        self.data.get_mut(column.get())
    }

    /// Returns the values as a writable slice.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_spectrum::{Bin, SpectrumMut};
    ///
    /// let mut data = [2, 1];
    /// SpectrumMut::<_, Bin>::new(&mut data).as_mut_slice().sort();
    /// assert_eq!(data, [1, 2]);
    /// ```
    #[inline]
    #[must_use]
    pub fn as_mut_slice(&mut self) -> &mut [T] {
        self.data
    }

    /// Returns an iterator over the values, writable.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_spectrum::{Bin, SpectrumMut};
    ///
    /// let mut data = [1.0f32, 2.0];
    /// SpectrumMut::<_, Bin>::new(&mut data).iter_mut().for_each(|x| *x *= 0.5);
    /// assert_eq!(data, [0.5, 1.0]);
    /// ```
    #[inline]
    pub fn iter_mut(&mut self) -> core::slice::IterMut<'_, T> {
        self.data.iter_mut()
    }

    /// Sets every column to `value`. The type's example shows it.
    pub fn fill(&mut self, value: T)
    where
        T: Clone,
    {
        self.data.fill(value);
    }

    /// Copies another frame over this one.
    ///
    /// # Errors
    ///
    /// Returns [`GridError::Width`] if the two have different numbers of columns. Nothing is copied
    /// then.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_spectrum::{Bin, Spectrum, SpectrumMut};
    ///
    /// let mut data = [0, 0];
    /// let mut frame = SpectrumMut::<_, Bin>::new(&mut data);
    /// assert!(frame.copy_from(Spectrum::new(&[1])).is_err());
    /// frame.copy_from(Spectrum::new(&[1, 2]))?;
    /// assert_eq!(data, [1, 2]);
    /// # Ok::<(), tutti_spectrum::GridError>(())
    /// ```
    pub fn copy_from(&mut self, from: Spectrum<'_, T, C>) -> Result<(), GridError>
    where
        T: Clone,
    {
        if from.as_slice().len() != self.data.len() {
            return Err(GridError::Width {
                axis: C::NAME,
                expected: self.data.len(),
                found: from.as_slice().len(),
            });
        }
        self.data.clone_from_slice(from.as_slice());
        Ok(())
    }
}

impl<'a, T, C: Dynamic> SpectrumMut<'a, T, C> {
    /// Wraps `data` as a writable frame. It exists only for [`Dynamic`] kinds. The type's example
    /// shows it.
    #[inline]
    #[must_use]
    pub const fn new(data: &'a mut [T]) -> Self {
        Self::of_row(data)
    }
}

impl<'a, T> SpectrumMut<'a, T, PitchClass> {
    /// Wraps twelve values as a writable pitch class frame.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_spectrum::SpectrumMut;
    ///
    /// let mut chroma = [0u8; 12];
    /// SpectrumMut::of_classes(&mut chroma).fill(1);
    /// assert_eq!(chroma, [1; 12]);
    /// ```
    #[inline]
    #[must_use]
    pub const fn of_classes(classes: &'a mut [T; 12]) -> Self {
        Self::of_row(classes.as_mut_slice())
    }
}

impl<'a, T, C: Axis> IntoIterator for &'a mut SpectrumMut<'_, T, C> {
    type Item = &'a mut T;
    type IntoIter = core::slice::IterMut<'a, T>;

    fn into_iter(self) -> Self::IntoIter {
        self.data.iter_mut()
    }
}

impl<T, C: Axis> Index<ColumnIndex<C>> for SpectrumMut<'_, T, C> {
    type Output = T;

    /// # Panics
    ///
    /// If the column is past the last.
    #[inline]
    fn index(&self, column: ColumnIndex<C>) -> &T {
        &self.data[column.get()]
    }
}

impl<T, C: Axis> IndexMut<ColumnIndex<C>> for SpectrumMut<'_, T, C> {
    /// # Panics
    ///
    /// If the column is past the last.
    #[inline]
    fn index_mut(&mut self, column: ColumnIndex<C>) -> &mut T {
        &mut self.data[column.get()]
    }
}

#[cfg(test)]
mod tests;
