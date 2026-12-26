//! [`ColumnIndex`] and [`ColumnCount`]: which column, and how many.

use core::marker::PhantomData;

use tutti_units::Samples;

use crate::{Axis, Bin, Dynamic, GridError, PitchClass};

/// The position of one column, counted from 0.
///
/// It is not checked against any frame; [`Spectrum::get`](crate::Spectrum::get) checks it there.
///
/// # Examples
///
/// ```
/// use tutti_spectrum::{Bin, ColumnIndex, Spectrum};
///
/// let frame = Spectrum::<f32, Bin>::new(&[0.1, 0.2]);
/// assert_eq!(frame.get(ColumnIndex::new(1)), Some(&0.2));
/// assert_eq!(frame.get(ColumnIndex::new(2)), None);
/// assert_eq!(ColumnIndex::<Bin>::new(1).get(), 1);
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(from = "usize", into = "usize"))]
pub struct ColumnIndex<C: Axis> {
    column: usize,
    axis: PhantomData<fn() -> C>,
}

impl<C: Axis> ColumnIndex<C> {
    /// Creates an index for column number `column`.
    ///
    /// See [`ColumnIndex`](Self#examples) for an example.
    #[inline]
    #[must_use]
    pub const fn new(column: usize) -> Self {
        Self {
            column,
            axis: PhantomData,
        }
    }

    /// Returns the position as a number.
    ///
    /// See [`ColumnIndex`](Self#examples) for an example.
    #[inline]
    #[must_use]
    pub const fn get(self) -> usize {
        self.column
    }
}

impl<C: Axis> From<usize> for ColumnIndex<C> {
    fn from(column: usize) -> Self {
        Self::new(column)
    }
}

impl<C: Axis> From<ColumnIndex<C>> for usize {
    fn from(index: ColumnIndex<C>) -> Self {
        index.column
    }
}

impl<C: Axis> core::fmt::Display for ColumnIndex<C> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        core::fmt::Display::fmt(&self.column, f)
    }
}

/// How many columns a frame has: a count, not a position.
///
/// A [`PitchClass`] count is always twelve. The other kinds take any number.
///
/// # Examples
///
/// ```
/// use tutti_spectrum::{Bin, ColumnCount, PitchClass};
///
/// assert_eq!(ColumnCount::<Bin>::new(513).get(), 513);
/// assert_eq!(ColumnCount::<PitchClass>::TWELVE.get(), 12);
/// assert!(ColumnCount::<PitchClass>::try_new(11).is_err());
/// ```
///
/// With the `serde` feature it is saved as the number. Loading a number that the kind does not
/// allow is an error.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(try_from = "usize", into = "usize"))]
pub struct ColumnCount<C: Axis> {
    columns: usize,
    axis: PhantomData<fn() -> C>,
}

impl<C: Axis> ColumnCount<C> {
    /// `columns` columns, which the caller has checked is the axis's width.
    pub(crate) const fn of(columns: usize) -> Self {
        Self {
            columns,
            axis: PhantomData,
        }
    }

    /// Creates a count, checking that the kind of column allows it.
    ///
    /// # Errors
    ///
    /// Returns [`GridError::Width`] if the kind has a fixed width and `columns` differs.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_spectrum::{ColumnCount, GridError, PitchClass};
    ///
    /// assert!(ColumnCount::<PitchClass>::try_new(12).is_ok());
    /// assert!(matches!(
    ///     ColumnCount::<PitchClass>::try_new(24),
    ///     Err(GridError::Width { expected: 12, found: 24, .. })
    /// ));
    /// ```
    pub const fn try_new(columns: usize) -> Result<Self, GridError> {
        match C::WIDTH {
            Some(expected) if expected != columns => Err(GridError::Width {
                axis: C::NAME,
                expected,
                found: columns,
            }),
            _ => Ok(Self::of(columns)),
        }
    }

    /// Returns the count as a number.
    ///
    /// See [`ColumnCount`](Self#examples) for an example.
    #[inline]
    #[must_use]
    pub const fn get(self) -> usize {
        self.columns
    }

    /// Returns an iterator over every column position, from 0 up.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_spectrum::{Bin, ColumnCount, ColumnIndex};
    ///
    /// let all: Vec<_> = ColumnCount::<Bin>::new(2).indices().collect();
    /// assert_eq!(all, [ColumnIndex::new(0), ColumnIndex::new(1)]);
    /// ```
    #[inline]
    pub fn indices(self) -> impl DoubleEndedIterator<Item = ColumnIndex<C>> + ExactSizeIterator {
        (0..self.columns).map(ColumnIndex::new)
    }
}

impl<C: Dynamic> ColumnCount<C> {
    /// No columns.
    pub const ZERO: Self = Self::of(0);

    /// Creates a count. It exists only for [`Dynamic`] kinds; use [`try_new`](Self::try_new) for
    /// the others.
    ///
    /// See [`ColumnCount`](Self#examples) for an example.
    #[inline]
    #[must_use]
    pub const fn new(columns: usize) -> Self {
        Self::of(columns)
    }
}

impl ColumnCount<PitchClass> {
    /// The twelve pitch classes.
    pub const TWELVE: Self = Self::of(12);
}

impl ColumnCount<Bin> {
    /// Returns the number of bins in a Fourier transform of `size` real samples: `size / 2 + 1`.
    ///
    /// The bins run from 0 up to half the sample rate. The rest of the transform mirrors them, so
    /// it is left out. A `size` of 0 gives 0 bins.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_spectrum::ColumnCount;
    /// use tutti_units::Samples;
    ///
    /// assert_eq!(ColumnCount::of_real_dft(Samples::new(2048)).get(), 1025);
    /// assert_eq!(ColumnCount::of_real_dft(Samples::new(7)).get(), 4);
    /// assert_eq!(ColumnCount::of_real_dft(Samples::new(0)).get(), 0);
    /// ```
    #[inline]
    #[must_use]
    pub const fn of_real_dft(size: Samples) -> Self {
        match size.get() {
            0 => Self::of(0),
            n => Self::of(n / 2 + 1),
        }
    }
}

impl<C: Axis> TryFrom<usize> for ColumnCount<C> {
    type Error = GridError;

    fn try_from(columns: usize) -> Result<Self, GridError> {
        Self::try_new(columns)
    }
}

impl<C: Axis> From<ColumnCount<C>> for usize {
    fn from(count: ColumnCount<C>) -> Self {
        count.columns
    }
}

impl<C: Axis> core::fmt::Display for ColumnCount<C> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        core::fmt::Display::fmt(&self.columns, f)
    }
}

impl<C: Dynamic> Default for ColumnCount<C> {
    /// Returns [`ZERO`](Self::ZERO).
    fn default() -> Self {
        Self::ZERO
    }
}

#[cfg(test)]
mod tests;
