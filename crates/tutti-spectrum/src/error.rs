//! Errors from building a grid or a frame.

/// The error from making a grid or a frame whose shape does not fit.
///
/// Nothing is cut or padded to make it fit.
///
/// # Examples
///
/// Five values cannot be rows of four:
///
/// ```
/// use tutti_spectrum::{Bin, ColumnCount, GridError, GridView};
///
/// let error = GridView::<f32, Bin>::new(&[0.0; 5], ColumnCount::new(4)).unwrap_err();
/// assert_eq!(error, GridError::PartialFrame { len: 5, columns: 4 });
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, thiserror::Error)]
#[non_exhaustive]
pub enum GridError {
    /// The number of values is not `frames * columns`.
    #[error("{len} values do not make a grid of {frames} frames by {columns} columns")]
    Shape {
        /// The number of values given.
        len: usize,
        /// The frames asked for.
        frames: usize,
        /// The columns asked for.
        columns: usize,
    },
    /// The values do not divide into whole frames. With zero columns, any values at all do not.
    #[error("{len} values are not whole frames of {columns} columns")]
    PartialFrame {
        /// The number of values given.
        len: usize,
        /// The columns in a frame.
        columns: usize,
    },
    /// A frame has the wrong number of columns: for its kind (12 for
    /// [`PitchClass`](crate::PitchClass)), or for the frame or grid it is copied into.
    #[error("a {axis} frame has {found} columns; {expected} are needed")]
    Width {
        /// The name of the column kind.
        axis: &'static str,
        /// The columns needed.
        expected: usize,
        /// The columns given.
        found: usize,
    },
}
