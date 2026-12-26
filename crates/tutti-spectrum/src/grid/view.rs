//! [`GridView`], a read-only view of a grid, and [`Rows`], its frames.

use core::marker::PhantomData;
use core::ops::{Index, RangeBounds};

use super::{matches_shape, whole_frames};
use crate::range::resolve;
use crate::{Axis, ColumnCount, ColumnIndex, Dynamic, FrameCount, FrameIndex, GridError, Spectrum};

/// A read-only view of a table of frames by columns, such as a spectrogram.
///
/// The slice holds the first frame's columns, then the next frame's. You index it with a frame and
/// then a column, and swapping them does not compile.
///
/// # Examples
///
/// ```
/// use tutti_spectrum::{Bin, ColumnCount, ColumnIndex, FrameIndex, GridView};
///
/// let values = [0, 1, 2, 3, 10, 11, 12, 13]; // two frames of four bins
/// let grid = GridView::<i32, Bin>::new(&values, ColumnCount::new(4))?;
/// assert_eq!(grid.frames().get(), 2);
/// assert_eq!(grid[(FrameIndex::new(1), ColumnIndex::new(2))], 12);
/// assert_eq!(grid.row(FrameIndex::new(0)).as_slice(), &[0, 1, 2, 3]);
/// # Ok::<(), tutti_spectrum::GridError>(())
/// ```
#[derive(Debug, PartialEq, Eq, Hash)]
pub struct GridView<'a, T, C: Axis = crate::Bin> {
    pub(super) data: &'a [T],
    pub(super) frames: FrameCount,
    pub(super) columns: ColumnCount<C>,
}

impl<T, C: Axis> Clone for GridView<'_, T, C> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T, C: Axis> Copy for GridView<'_, T, C> {}

impl<'a, T, C: Axis> GridView<'a, T, C> {
    /// Views `data` as frames of `columns` values each.
    ///
    /// # Errors
    ///
    /// Returns [`GridError::PartialFrame`] if `data` is not a whole number of frames. With zero columns,
    /// any values at all are not.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_spectrum::{Bin, ColumnCount, GridView};
    ///
    /// assert!(GridView::<u8, Bin>::new(&[0; 5], ColumnCount::new(4)).is_err());
    /// ```
    pub fn new(data: &'a [T], columns: ColumnCount<C>) -> Result<Self, GridError> {
        let frames = FrameCount::new(whole_frames(data.len(), columns.get())?);
        Ok(Self {
            data,
            frames,
            columns,
        })
    }

    /// Views `data` as `frames` frames of `columns` values each.
    ///
    /// Use it for a grid with frames but no columns, which [`new`](Self::new) cannot express.
    ///
    /// # Errors
    ///
    /// Returns [`GridError::Shape`] unless `data` holds `frames * columns` values.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_spectrum::{Bin, ColumnCount, FrameCount, GridView};
    ///
    /// let grid = GridView::<f32, Bin>::with_frames(&[], FrameCount::new(5), ColumnCount::new(0))?;
    /// assert_eq!(grid.rows().count(), 5);
    /// assert!(grid.is_empty()); // five frames, but no values
    /// # Ok::<(), tutti_spectrum::GridError>(())
    /// ```
    pub fn with_frames(
        data: &'a [T],
        frames: FrameCount,
        columns: ColumnCount<C>,
    ) -> Result<Self, GridError> {
        matches_shape(data.len(), frames.get(), columns.get())?;
        Ok(Self {
            data,
            frames,
            columns,
        })
    }

    /// Returns the number of frames.
    #[inline]
    #[must_use]
    pub fn frames(&self) -> FrameCount {
        self.frames
    }

    /// Returns the number of columns in each frame.
    #[inline]
    #[must_use]
    pub fn columns(&self) -> ColumnCount<C> {
        self.columns
    }

    /// Returns `true` if the grid holds no values. [`with_frames`](Self::with_frames) shows a case with
    /// frames.
    #[inline]
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.data.is_empty()
    }

    /// Returns all the values as one slice, frame after frame.
    ///
    /// The value at `(frame, column)` is at `frame * columns + column`.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_spectrum::{Bin, ColumnCount, GridView};
    ///
    /// let grid = GridView::<_, Bin>::new(&[1, 2, 3, 4], ColumnCount::new(2))?;
    /// assert_eq!(grid.as_slice(), [1, 2, 3, 4]);
    /// # Ok::<(), tutti_spectrum::GridError>(())
    /// ```
    #[inline]
    #[must_use]
    pub fn as_slice(&self) -> &'a [T] {
        self.data
    }

    /// Returns frame `frame` as a [`Spectrum`].
    ///
    /// # Panics
    ///
    /// Panics if there is no such frame. [`get_row`](Self::get_row) returns `None` instead.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_spectrum::{Bin, ColumnCount, FrameIndex, GridView};
    ///
    /// let grid = GridView::<_, Bin>::new(&[1, 2, 3, 4], ColumnCount::new(2))?;
    /// assert_eq!(grid.row(FrameIndex::new(1)).as_slice(), [3, 4]);
    /// assert!(grid.get_row(FrameIndex::new(2)).is_none());
    /// # Ok::<(), tutti_spectrum::GridError>(())
    /// ```
    #[inline]
    #[must_use]
    #[track_caller]
    pub fn row(&self, frame: FrameIndex) -> Spectrum<'a, T, C> {
        match self.get_row(frame) {
            Some(row) => row,
            None => panic!("frame {frame} is out of bounds for {} frames", self.frames),
        }
    }

    /// Returns frame `frame`, or `None` if there is no such frame.
    ///
    /// See [`row`](Self::row) for an example.
    #[inline]
    #[must_use]
    pub fn get_row(&self, frame: FrameIndex) -> Option<Spectrum<'a, T, C>> {
        (frame.get() < self.frames.get()).then(|| {
            let start = frame.get() * self.columns.get();
            Spectrum::of_row(&self.data[start..start + self.columns.get()])
        })
    }

    /// Returns the value at `(frame, column)`.
    ///
    /// The column is checked against the width, so a large column does not read the next frame.
    ///
    /// # Panics
    ///
    /// Panics if either is out of range. [`get`](Self::get) returns `None` instead.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_spectrum::{Bin, ColumnCount, ColumnIndex, FrameIndex, GridView};
    ///
    /// let grid = GridView::<_, Bin>::new(&[1, 2, 3, 4], ColumnCount::new(2))?;
    /// assert_eq!(*grid.at(FrameIndex::new(1), ColumnIndex::new(0)), 3);
    /// assert_eq!(grid.get(FrameIndex::new(0), ColumnIndex::new(2)), None);
    /// # Ok::<(), tutti_spectrum::GridError>(())
    /// ```
    #[inline]
    #[must_use]
    #[track_caller]
    pub fn at(&self, frame: FrameIndex, column: ColumnIndex<C>) -> &'a T {
        match self.get(frame, column) {
            Some(value) => value,
            None => panic!(
                "grid index ({frame}, {column}) is outside {}x{}",
                self.frames, self.columns
            ),
        }
    }

    /// Returns the value at `(frame, column)`, or `None` if either is out of range.
    ///
    /// See [`at`](Self::at) for an example.
    #[inline]
    #[must_use]
    pub fn get(&self, frame: FrameIndex, column: ColumnIndex<C>) -> Option<&'a T> {
        self.get_row(frame)?.get(column)
    }

    /// Returns an iterator over the frames, in order.
    ///
    /// It yields [`frames`](Self::frames) rows, even if there are no columns.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_spectrum::{Bin, ColumnCount, GridView};
    ///
    /// let grid = GridView::<i32, Bin>::new(&[1, 2, 3, 4], ColumnCount::new(2))?;
    /// let sums: Vec<i32> = grid.rows().map(|row| row.iter().sum()).collect();
    /// assert_eq!(sums, [3, 7]);
    /// # Ok::<(), tutti_spectrum::GridError>(())
    /// ```
    #[inline]
    #[must_use]
    pub fn rows(&self) -> Rows<'a, T, C> {
        Rows {
            data: self.data,
            columns: self.columns.get(),
            front: 0,
            back: self.frames.get(),
            axis: PhantomData,
        }
    }

    /// Returns `true` if the other grid has as many frames and as many columns.
    ///
    /// Check it before combining two grids value by value.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_spectrum::{Bin, ColumnCount, GridView};
    ///
    /// let wide = GridView::<_, Bin>::new(&[1, 2], ColumnCount::new(2))?;
    /// let tall = GridView::<_, Bin>::new(&[1, 2], ColumnCount::new(1))?;
    /// assert!(!wide.has_same_shape(tall)); // the same values, another shape
    /// # Ok::<(), tutti_spectrum::GridError>(())
    /// ```
    #[inline]
    #[must_use]
    pub fn has_same_shape<U>(&self, other: GridView<'_, U, C>) -> bool {
        self.frames == other.frames && self.columns == other.columns
    }
}

impl<'a, T, C: Dynamic> GridView<'a, T, C> {
    /// Returns a view of a range of frames, with the same columns.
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
    /// use tutti_spectrum::{Bin, ColumnCount, GridView};
    ///
    /// let grid = GridView::<_, Bin>::new(&[1, 2, 3], ColumnCount::new(1))?;
    /// assert_eq!(grid.slice(1..).as_slice(), [2, 3]);
    /// # Ok::<(), tutti_spectrum::GridError>(())
    /// ```
    #[must_use]
    #[track_caller]
    pub fn slice(&self, frames: impl RangeBounds<usize>) -> GridView<'a, T, C> {
        let range = resolve(&frames, self.frames.get());
        let columns = self.columns.get();
        GridView {
            data: &self.data[range.start * columns..range.end * columns],
            frames: FrameCount::new(range.len()),
            columns: self.columns,
        }
    }
}

impl<T, C: Axis> Index<(FrameIndex, ColumnIndex<C>)> for GridView<'_, T, C> {
    type Output = T;

    /// The value at `(frame, column)`.
    ///
    /// # Panics
    ///
    /// If either coordinate is out of range.
    #[inline]
    #[track_caller]
    fn index(&self, (frame, column): (FrameIndex, ColumnIndex<C>)) -> &T {
        self.at(frame, column)
    }
}

impl<'a, T, C: Axis> IntoIterator for &GridView<'a, T, C> {
    type Item = Spectrum<'a, T, C>;
    type IntoIter = Rows<'a, T, C>;

    fn into_iter(self) -> Rows<'a, T, C> {
        self.rows()
    }
}

/// An iterator over the frames of a grid, each a [`Spectrum`].
///
/// # Examples
///
/// ```
/// use tutti_spectrum::{Bin, ColumnCount, GridView, Rows};
///
/// let grid = GridView::<_, Bin>::new(&[1, 2], ColumnCount::new(1))?;
/// let mut rows: Rows<'_, i32, Bin> = grid.rows();
/// assert_eq!(rows.next_back().map(|row| row.as_slice()), Some(&[2][..]));
/// assert_eq!(rows.len(), 1);
/// # Ok::<(), tutti_spectrum::GridError>(())
/// ```
#[derive(Debug)]
pub struct Rows<'a, T, C: Axis> {
    data: &'a [T],
    columns: usize,
    front: usize,
    back: usize,
    axis: PhantomData<fn() -> C>,
}

impl<T, C: Axis> Clone for Rows<'_, T, C> {
    fn clone(&self) -> Self {
        Self {
            data: self.data,
            columns: self.columns,
            front: self.front,
            back: self.back,
            axis: PhantomData,
        }
    }
}

impl<'a, T, C: Axis> Rows<'a, T, C> {
    fn row(&self, frame: usize) -> Spectrum<'a, T, C> {
        let start = frame * self.columns;
        Spectrum::of_row(&self.data[start..start + self.columns])
    }
}

impl<'a, T, C: Axis> Iterator for Rows<'a, T, C> {
    type Item = Spectrum<'a, T, C>;

    #[inline]
    fn next(&mut self) -> Option<Self::Item> {
        (self.front < self.back).then(|| {
            let row = self.row(self.front);
            self.front += 1;
            row
        })
    }

    #[inline]
    fn size_hint(&self) -> (usize, Option<usize>) {
        let left = self.back - self.front;
        (left, Some(left))
    }
}

impl<T, C: Axis> DoubleEndedIterator for Rows<'_, T, C> {
    #[inline]
    fn next_back(&mut self) -> Option<Self::Item> {
        (self.front < self.back).then(|| {
            self.back -= 1;
            self.row(self.back)
        })
    }
}

impl<T, C: Axis> ExactSizeIterator for Rows<'_, T, C> {}

#[cfg(test)]
mod tests;
