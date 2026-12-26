//! [`GridViewMut`], a writable view of a grid, and [`RowsMut`], its frames.

use core::marker::PhantomData;
use core::ops::{Index, IndexMut};

use super::{matches_shape, whole_frames};
use crate::{
    Axis, ColumnCount, ColumnIndex, FrameCount, FrameIndex, GridError, GridView, SpectrumMut,
};

/// A writable view of a table of frames by columns.
///
/// You can change the values, not the shape.
///
/// # Examples
///
/// ```
/// use tutti_spectrum::{Bin, ColumnCount, ColumnIndex, FrameIndex, GridViewMut};
///
/// let mut values = [0; 4];
/// let mut grid = GridViewMut::<_, Bin>::new(&mut values, ColumnCount::new(2))?;
/// grid[(FrameIndex::new(1), ColumnIndex::new(0))] = 5;
/// assert_eq!(values, [0, 0, 5, 0]);
/// # Ok::<(), tutti_spectrum::GridError>(())
/// ```
#[derive(Debug, PartialEq, Eq, Hash)]
pub struct GridViewMut<'a, T, C: Axis = crate::Bin> {
    pub(super) data: &'a mut [T],
    pub(super) frames: FrameCount,
    pub(super) columns: ColumnCount<C>,
}

impl<'a, T, C: Axis> GridViewMut<'a, T, C> {
    /// Views `data` as frames of `columns` values each.
    ///
    /// # Errors
    ///
    /// Returns [`GridError::PartialFrame`] if `data` is not a whole number of frames.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_spectrum::{Bin, ColumnCount, GridViewMut};
    ///
    /// assert!(GridViewMut::<u8, Bin>::new(&mut [0; 3], ColumnCount::new(2)).is_err());
    /// ```
    pub fn new(data: &'a mut [T], columns: ColumnCount<C>) -> Result<Self, GridError> {
        let frames = FrameCount::new(whole_frames(data.len(), columns.get())?);
        Ok(Self {
            data,
            frames,
            columns,
        })
    }

    /// Views `data` as `frames` frames of `columns` values each.
    ///
    /// # Errors
    ///
    /// Returns [`GridError::Shape`] unless `data` holds `frames * columns` values.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_spectrum::{Bin, ColumnCount, FrameCount, GridViewMut};
    ///
    /// let mut data = [0; 4];
    /// let three = FrameCount::new(3);
    /// assert!(GridViewMut::<_, Bin>::with_frames(&mut data, three, ColumnCount::new(2)).is_err());
    /// ```
    pub fn with_frames(
        data: &'a mut [T],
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

    /// Returns a read-only view of the grid.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_spectrum::{Bin, ColumnCount, GridViewMut};
    ///
    /// let mut data = [1, 2];
    /// let grid = GridViewMut::<_, Bin>::new(&mut data, ColumnCount::new(2))?;
    /// assert_eq!(grid.as_view().rows().count(), 1);
    /// # Ok::<(), tutti_spectrum::GridError>(())
    /// ```
    #[inline]
    #[must_use]
    pub fn as_view(&self) -> GridView<'_, T, C> {
        GridView {
            data: self.data,
            frames: self.frames,
            columns: self.columns,
        }
    }

    /// Returns a shorter-lived view, so that you can pass it on and use this one again.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_spectrum::{Bin, ColumnCount, GridViewMut};
    ///
    /// fn clear(mut grid: GridViewMut<'_, u8>) {
    ///     grid.as_mut_slice().fill(0);
    /// }
    ///
    /// let mut data = [1, 2];
    /// let mut grid = GridViewMut::<_, Bin>::new(&mut data, ColumnCount::new(2))?;
    /// clear(grid.reborrow());
    /// assert_eq!(grid.frames().get(), 1);
    /// assert_eq!(data, [0, 0]);
    /// # Ok::<(), tutti_spectrum::GridError>(())
    /// ```
    #[inline]
    #[must_use]
    pub fn reborrow(&mut self) -> GridViewMut<'_, T, C> {
        GridViewMut {
            data: self.data,
            frames: self.frames,
            columns: self.columns,
        }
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

    /// Returns all the values as one writable slice, frame after frame.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_spectrum::{Bin, ColumnCount, GridViewMut};
    ///
    /// let mut data = [1.0f32, 2.0];
    /// let mut grid = GridViewMut::<_, Bin>::new(&mut data, ColumnCount::new(2))?;
    /// grid.as_mut_slice().iter_mut().for_each(|x| *x *= 2.0);
    /// assert_eq!(data, [2.0, 4.0]);
    /// # Ok::<(), tutti_spectrum::GridError>(())
    /// ```
    #[inline]
    #[must_use]
    pub fn as_mut_slice(&mut self) -> &mut [T] {
        self.data
    }

    /// Returns frame `frame`, writable.
    ///
    /// # Panics
    ///
    /// Panics if there is no such frame. [`get_row_mut`](Self::get_row_mut) returns `None` instead.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_spectrum::{Bin, ColumnCount, FrameIndex, GridViewMut};
    ///
    /// let mut data = [0; 4];
    /// let mut grid = GridViewMut::<_, Bin>::new(&mut data, ColumnCount::new(2))?;
    /// assert!(grid.get_row_mut(FrameIndex::new(2)).is_none());
    /// grid.row_mut(FrameIndex::new(1)).fill(7);
    /// assert_eq!(data, [0, 0, 7, 7]);
    /// # Ok::<(), tutti_spectrum::GridError>(())
    /// ```
    #[inline]
    #[must_use]
    #[track_caller]
    pub fn row_mut(&mut self, frame: FrameIndex) -> SpectrumMut<'_, T, C> {
        let frames = self.frames;
        match self.get_row_mut(frame) {
            Some(row) => row,
            None => panic!("frame {frame} is out of bounds for {frames} frames"),
        }
    }

    /// Returns frame `frame`, writable, or `None` if there is no such frame.
    ///
    /// See [`row_mut`](Self::row_mut) for an example.
    #[inline]
    #[must_use]
    pub fn get_row_mut(&mut self, frame: FrameIndex) -> Option<SpectrumMut<'_, T, C>> {
        (frame.get() < self.frames.get()).then(|| {
            let start = frame.get() * self.columns.get();
            SpectrumMut::of_row(&mut self.data[start..start + self.columns.get()])
        })
    }

    /// Returns the value at `(frame, column)`, writable, or `None` if either is out of range.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_spectrum::{Bin, ColumnCount, ColumnIndex, FrameIndex, GridViewMut};
    ///
    /// let mut data = [0; 2];
    /// let mut grid = GridViewMut::<_, Bin>::new(&mut data, ColumnCount::new(2))?;
    /// assert!(grid.get_mut(FrameIndex::new(0), ColumnIndex::new(2)).is_none());
    /// *grid.get_mut(FrameIndex::new(0), ColumnIndex::new(1)).unwrap() = 1;
    /// assert_eq!(data, [0, 1]);
    /// # Ok::<(), tutti_spectrum::GridError>(())
    /// ```
    #[inline]
    #[must_use]
    pub fn get_mut(&mut self, frame: FrameIndex, column: ColumnIndex<C>) -> Option<&mut T> {
        self.get_row_mut(frame)?.into_value(column)
    }

    /// Returns an iterator over the frames, writable.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_spectrum::{Bin, ColumnCount, GridViewMut};
    ///
    /// let mut data = [0; 4];
    /// let mut grid = GridViewMut::<_, Bin>::new(&mut data, ColumnCount::new(2))?;
    /// for (number, mut row) in grid.rows_mut().enumerate() {
    ///     row.fill(number);
    /// }
    /// assert_eq!(data, [0, 0, 1, 1]);
    /// # Ok::<(), tutti_spectrum::GridError>(())
    /// ```
    #[inline]
    #[must_use]
    pub fn rows_mut(&mut self) -> RowsMut<'_, T, C> {
        RowsMut {
            rest: &mut *self.data,
            columns: self.columns.get(),
            frames: self.frames.get(),
            axis: PhantomData,
        }
    }
}

/// An iterator over the frames of a grid, each a writable [`SpectrumMut`].
///
/// # Examples
///
/// ```
/// use tutti_spectrum::{Bin, ColumnCount, GridViewMut, RowsMut};
///
/// let mut data = [0; 2];
/// let mut grid = GridViewMut::<_, Bin>::new(&mut data, ColumnCount::new(1))?;
/// let rows: RowsMut<'_, i32, Bin> = grid.rows_mut();
/// assert_eq!(rows.len(), 2);
/// # Ok::<(), tutti_spectrum::GridError>(())
/// ```
#[derive(Debug)]
pub struct RowsMut<'a, T, C: Axis> {
    pub(super) rest: &'a mut [T],
    pub(super) columns: usize,
    pub(super) frames: usize,
    pub(super) axis: PhantomData<fn() -> C>,
}

impl<'a, T, C: Axis> Iterator for RowsMut<'a, T, C> {
    type Item = SpectrumMut<'a, T, C>;

    #[inline]
    fn next(&mut self) -> Option<Self::Item> {
        self.frames = self.frames.checked_sub(1)?;
        let (row, rest) = core::mem::take(&mut self.rest).split_at_mut(self.columns);
        self.rest = rest;
        Some(SpectrumMut::of_row(row))
    }

    #[inline]
    fn size_hint(&self) -> (usize, Option<usize>) {
        (self.frames, Some(self.frames))
    }
}

impl<T, C: Axis> DoubleEndedIterator for RowsMut<'_, T, C> {
    #[inline]
    fn next_back(&mut self) -> Option<Self::Item> {
        self.frames = self.frames.checked_sub(1)?;
        let at = self.rest.len() - self.columns;
        let (rest, row) = core::mem::take(&mut self.rest).split_at_mut(at);
        self.rest = rest;
        Some(SpectrumMut::of_row(row))
    }
}

impl<T, C: Axis> ExactSizeIterator for RowsMut<'_, T, C> {}

impl<T, C: Axis> Index<(FrameIndex, ColumnIndex<C>)> for GridViewMut<'_, T, C> {
    type Output = T;

    /// The value at `(frame, column)`.
    ///
    /// # Panics
    ///
    /// If either coordinate is out of range.
    #[inline]
    #[track_caller]
    fn index(&self, (frame, column): (FrameIndex, ColumnIndex<C>)) -> &T {
        if frame.get() >= self.frames.get() || column.get() >= self.columns.get() {
            panic!(
                "grid index ({frame}, {column}) is outside {}x{}",
                self.frames, self.columns
            );
        }
        &self.data[frame.get() * self.columns.get() + column.get()]
    }
}

impl<T, C: Axis> IndexMut<(FrameIndex, ColumnIndex<C>)> for GridViewMut<'_, T, C> {
    /// # Panics
    ///
    /// If either coordinate is out of range.
    #[inline]
    #[track_caller]
    fn index_mut(&mut self, (frame, column): (FrameIndex, ColumnIndex<C>)) -> &mut T {
        let (frames, columns) = (self.frames, self.columns);
        match self.get_mut(frame, column) {
            Some(value) => value,
            None => panic!("grid index ({frame}, {column}) is outside {frames}x{columns}"),
        }
    }
}

#[cfg(test)]
mod tests;
