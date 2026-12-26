//! [`Grid`], a grid that owns its values.

use alloc::vec::Vec;
use core::marker::PhantomData;
use core::ops::{Index, IndexMut};

use super::{matches_shape, whole_frames};
use crate::{
    Axis, ColumnCount, ColumnIndex, FrameCount, FrameIndex, GridError, GridView, GridViewMut, Rows,
    RowsMut, Spectrum, SpectrumMut,
};

/// A table of frames by columns that owns its values, such as a spectrogram you are building.
///
/// The values are kept frame after frame in a `Vec`. To pass it to code that takes a
/// [`GridView`], use [`as_view`](Self::as_view).
///
/// # Examples
///
/// Three frames of 40 mel bands:
///
/// ```
/// use tutti_spectrum::{Band, ColumnCount, ColumnIndex, FrameCount, FrameIndex, Grid};
///
/// let mut mel = Grid::<f64, Band>::filled(0.0, FrameCount::new(3), ColumnCount::new(40));
/// mel[(FrameIndex::new(1), ColumnIndex::new(7))] = 0.5;
/// assert_eq!(mel[(FrameIndex::new(1), ColumnIndex::new(7))], 0.5);
/// assert_eq!(mel.as_slice().len(), 120);
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Grid<T, C: Axis = crate::Bin> {
    data: Vec<T>,
    frames: FrameCount,
    columns: ColumnCount<C>,
}

impl<T, C: Axis> Grid<T, C> {
    /// Creates a grid from values, as frames of `columns` each.
    ///
    /// # Errors
    ///
    /// Returns [`GridError::PartialFrame`] if `data` is not a whole number of frames. With zero
    /// columns, any values at all are not.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_spectrum::{Bin, ColumnCount, Grid};
    ///
    /// let grid = Grid::<_, Bin>::new(vec![0; 6], ColumnCount::new(3))?;
    /// assert_eq!(grid.frames().get(), 2);
    /// assert!(Grid::<_, Bin>::new(vec![0; 5], ColumnCount::new(3)).is_err());
    /// # Ok::<(), tutti_spectrum::GridError>(())
    /// ```
    pub fn new(data: Vec<T>, columns: ColumnCount<C>) -> Result<Self, GridError> {
        let frames = FrameCount::new(whole_frames(data.len(), columns.get())?);
        Ok(Self {
            data,
            frames,
            columns,
        })
    }

    /// Creates a grid of `frames` frames from values. Use it for frames with no columns.
    ///
    /// # Errors
    ///
    /// Returns [`GridError::Shape`] unless `data` holds `frames * columns` values.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_spectrum::{Bin, ColumnCount, FrameCount, Grid};
    ///
    /// let none = ColumnCount::<Bin>::ZERO;
    /// let grid = Grid::<u8, Bin>::with_frames(vec![], FrameCount::new(4), none)?;
    /// assert_eq!((grid.frames().get(), grid.is_empty()), (4, true));
    /// # Ok::<(), tutti_spectrum::GridError>(())
    /// ```
    pub fn with_frames(
        data: Vec<T>,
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

    /// Creates a grid with every value a copy of `value`.
    ///
    /// # Panics
    ///
    /// Panics if `frames * columns` does not fit in a `usize`, or if the memory needed is more than
    /// `isize::MAX` bytes. The type's example shows it.
    #[must_use]
    #[track_caller]
    pub fn filled(value: T, frames: FrameCount, columns: ColumnCount<C>) -> Self
    where
        T: Clone,
    {
        let len = frames
            .get()
            .checked_mul(columns.get())
            .expect("frames * columns fits in a usize");
        Self {
            data: alloc::vec![value; len],
            frames,
            columns,
        }
    }

    /// Returns a read-only view of the grid.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_spectrum::{Bin, ColumnCount, Grid};
    ///
    /// let grid = Grid::<_, Bin>::new(vec![1, 2], ColumnCount::new(1))?;
    /// assert_eq!(grid.as_view().slice(1..).as_slice(), [2]);
    /// # Ok::<(), tutti_spectrum::GridError>(())
    /// ```
    #[inline]
    #[must_use]
    pub fn as_view(&self) -> GridView<'_, T, C> {
        GridView {
            data: &self.data,
            frames: self.frames,
            columns: self.columns,
        }
    }

    /// Returns a writable view of the grid.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_spectrum::{Bin, ColumnCount, Grid};
    ///
    /// let mut grid = Grid::<_, Bin>::new(vec![1, 2], ColumnCount::new(1))?;
    /// grid.as_view_mut().as_mut_slice().reverse();
    /// assert_eq!(grid.as_slice(), [2, 1]);
    /// # Ok::<(), tutti_spectrum::GridError>(())
    /// ```
    #[inline]
    #[must_use]
    pub fn as_view_mut(&mut self) -> GridViewMut<'_, T, C> {
        GridViewMut {
            data: &mut self.data,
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

    /// Returns `true` if the grid holds no values.
    #[inline]
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.data.is_empty()
    }

    /// Returns all the values as one slice, frame after frame.
    #[inline]
    #[must_use]
    pub fn as_slice(&self) -> &[T] {
        &self.data
    }

    /// Returns all the values as one writable slice. The shape stays the same.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_spectrum::{Bin, ColumnCount, Grid};
    ///
    /// let mut grid = Grid::<_, Bin>::new(vec![3, 1], ColumnCount::new(2))?;
    /// grid.as_mut_slice().sort();
    /// assert_eq!(grid.as_slice(), [1, 3]);
    /// # Ok::<(), tutti_spectrum::GridError>(())
    /// ```
    #[inline]
    #[must_use]
    pub fn as_mut_slice(&mut self) -> &mut [T] {
        &mut self.data
    }

    /// Returns frame `frame`.
    ///
    /// # Panics
    ///
    /// Panics if there is no such frame.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_spectrum::{Bin, ColumnCount, FrameIndex, Grid};
    ///
    /// let grid = Grid::<_, Bin>::new(vec![1, 2], ColumnCount::new(1))?;
    /// assert_eq!(grid.row(FrameIndex::new(1)).as_slice(), [2]);
    /// # Ok::<(), tutti_spectrum::GridError>(())
    /// ```
    #[inline]
    #[must_use]
    #[track_caller]
    pub fn row(&self, frame: FrameIndex) -> Spectrum<'_, T, C> {
        self.as_view().row(frame)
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
    /// use tutti_spectrum::{Bin, ColumnCount, FrameIndex, Grid};
    ///
    /// let mut grid = Grid::<_, Bin>::new(vec![0; 2], ColumnCount::new(1))?;
    /// assert!(grid.get_row_mut(FrameIndex::new(2)).is_none());
    /// grid.row_mut(FrameIndex::new(1)).fill(4);
    /// assert_eq!(grid.as_slice(), [0, 4]);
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
        let frames = self.frames;
        let columns = self.columns.get();
        (frame.get() < frames.get()).then(move || {
            let start = frame.get() * columns;
            SpectrumMut::of_row(&mut self.data[start..start + columns])
        })
    }

    /// Returns the value at `(frame, column)`, or `None` if either is out of range.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_spectrum::{Bin, ColumnCount, ColumnIndex, FrameIndex, Grid};
    ///
    /// let mut grid = Grid::<_, Bin>::new(vec![1, 2], ColumnCount::new(2))?;
    /// let (first, second) = (FrameIndex::new(0), ColumnIndex::new(1));
    /// assert_eq!(grid.get(first, second), Some(&2));
    /// assert_eq!(grid.get(FrameIndex::new(1), second), None);
    /// *grid.get_mut(first, second).unwrap() = 9;
    /// assert_eq!(grid.as_slice(), [1, 9]);
    /// # Ok::<(), tutti_spectrum::GridError>(())
    /// ```
    #[inline]
    #[must_use]
    pub fn get(&self, frame: FrameIndex, column: ColumnIndex<C>) -> Option<&T> {
        self.as_view().get(frame, column)
    }

    /// Returns the value at `(frame, column)`, writable, or `None` if either is out of range.
    ///
    /// See [`get`](Self::get) for an example.
    #[inline]
    #[must_use]
    pub fn get_mut(&mut self, frame: FrameIndex, column: ColumnIndex<C>) -> Option<&mut T> {
        self.get_row_mut(frame)?.into_value(column)
    }

    /// Returns an iterator over the frames, in order.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_spectrum::{Bin, ColumnCount, Grid};
    ///
    /// let grid = Grid::<_, Bin>::new(vec![1, 2, 3, 4], ColumnCount::new(2))?;
    /// assert_eq!(grid.rows().map(|row| row.as_slice()[0]).collect::<Vec<_>>(), [1, 3]);
    /// # Ok::<(), tutti_spectrum::GridError>(())
    /// ```
    #[inline]
    #[must_use]
    pub fn rows(&self) -> Rows<'_, T, C> {
        self.as_view().rows()
    }

    /// Returns an iterator over the frames, writable.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_spectrum::{Bin, ColumnCount, Grid};
    ///
    /// let mut grid = Grid::<_, Bin>::new(vec![1, 2, 3, 4], ColumnCount::new(2))?;
    /// grid.rows_mut().for_each(|mut row| row.as_mut_slice().reverse());
    /// assert_eq!(grid.as_slice(), [2, 1, 4, 3]);
    /// # Ok::<(), tutti_spectrum::GridError>(())
    /// ```
    #[inline]
    #[must_use]
    pub fn rows_mut(&mut self) -> RowsMut<'_, T, C> {
        RowsMut {
            rest: &mut self.data[..],
            columns: self.columns.get(),
            frames: self.frames.get(),
            axis: PhantomData,
        }
    }

    /// Returns a grid of the same shape with `f` applied to each value.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_spectrum::{Bin, ColumnCount, Complex, Grid, magnitude};
    ///
    /// let spectra = Grid::<_, Bin>::new(vec![Complex::new(3.0f32, 4.0)], ColumnCount::new(1))?;
    /// let strengths = spectra.map(|&bin| magnitude(bin));
    /// assert_eq!(strengths.as_slice(), [5.0]);
    /// # Ok::<(), tutti_spectrum::GridError>(())
    /// ```
    #[must_use]
    pub fn map<U>(&self, f: impl FnMut(&T) -> U) -> Grid<U, C> {
        Grid {
            data: self.data.iter().map(f).collect(),
            frames: self.frames,
            columns: self.columns,
        }
    }

    /// Adds one frame at the end. It may allocate.
    ///
    /// # Errors
    ///
    /// Returns [`GridError::Width`] if `row` has a different number of columns. Nothing is added
    /// then.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_spectrum::{Bin, ColumnCount, FrameCount, Grid, Spectrum};
    ///
    /// let mut grid = Grid::<i32, Bin>::filled(0, FrameCount::new(0), ColumnCount::new(2));
    /// grid.push_row(Spectrum::new(&[1, 2]))?;
    /// assert!(grid.push_row(Spectrum::new(&[3])).is_err());
    /// assert_eq!(grid.as_slice(), &[1, 2]);
    /// # Ok::<(), tutti_spectrum::GridError>(())
    /// ```
    pub fn push_row(&mut self, row: Spectrum<'_, T, C>) -> Result<(), GridError>
    where
        T: Clone,
    {
        if row.as_slice().len() != self.columns.get() {
            return Err(GridError::Width {
                axis: C::NAME,
                expected: self.columns.get(),
                found: row.as_slice().len(),
            });
        }
        self.data.extend_from_slice(row.as_slice());
        self.frames = FrameCount::new(self.frames.get() + 1);
        Ok(())
    }

    /// Returns the values as a `Vec`, frame after frame, dropping the shape.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_spectrum::{Bin, ColumnCount, Grid};
    ///
    /// let grid = Grid::<_, Bin>::new(vec![1, 2], ColumnCount::new(2))?;
    /// assert_eq!(grid.into_vec(), [1, 2]);
    /// # Ok::<(), tutti_spectrum::GridError>(())
    /// ```
    #[inline]
    #[must_use]
    pub fn into_vec(self) -> Vec<T> {
        self.data
    }

    /// Returns `true` if the other grid has as many frames and as many columns.
    ///
    /// # Examples
    ///
    /// The same values in another shape:
    ///
    /// ```
    /// use tutti_spectrum::{Bin, ColumnCount, Grid};
    ///
    /// let wide = Grid::<_, Bin>::new(vec![1, 2], ColumnCount::new(2))?;
    /// let tall = Grid::<_, Bin>::new(vec![1, 2], ColumnCount::new(1))?;
    /// assert!(!wide.has_same_shape(&tall));
    /// # Ok::<(), tutti_spectrum::GridError>(())
    /// ```
    #[inline]
    #[must_use]
    pub fn has_same_shape<U>(&self, other: &Grid<U, C>) -> bool {
        self.frames == other.frames && self.columns == other.columns
    }
}

impl<T, C: Axis> Index<(FrameIndex, ColumnIndex<C>)> for Grid<T, C> {
    type Output = T;

    /// Returns the value at `(frame, column)`.
    ///
    /// # Panics
    ///
    /// Panics if either is out of range. [`get`](Grid::get) returns `None` instead.
    #[inline]
    #[track_caller]
    fn index(&self, (frame, column): (FrameIndex, ColumnIndex<C>)) -> &T {
        match self.get(frame, column) {
            Some(value) => value,
            None => panic!(
                "grid index ({frame}, {column}) is outside {}x{}",
                self.frames, self.columns
            ),
        }
    }
}

impl<T, C: Axis> IndexMut<(FrameIndex, ColumnIndex<C>)> for Grid<T, C> {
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

impl<'a, T, C: Axis> IntoIterator for &'a Grid<T, C> {
    type Item = Spectrum<'a, T, C>;
    type IntoIter = Rows<'a, T, C>;

    fn into_iter(self) -> Rows<'a, T, C> {
        self.rows()
    }
}

impl<'a, T, C: Axis> IntoIterator for &'a mut Grid<T, C> {
    type Item = SpectrumMut<'a, T, C>;
    type IntoIter = RowsMut<'a, T, C>;

    fn into_iter(self) -> RowsMut<'a, T, C> {
        self.rows_mut()
    }
}

#[cfg(test)]
mod tests;
