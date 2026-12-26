//! Tables of audio analysis results: which frequencies are in a sound, moment by moment.
//!
//! An analysis cuts sound into short pieces, called *frames*. For each frame it computes a row of
//! values, one per *column*. A column may be a frequency range (a *bin*), a musical note name, or a
//! band of frequencies. The picture of all the rows is a *spectrogram*.
//!
//! This crate holds those tables. It does not compute them.
//!
//! # Quick start
//!
//! A table of 2 frames and 4 bins, all zero, with one value set:
//!
//! ```
//! use tutti_spectrum::{Bin, ColumnCount, ColumnIndex, FrameCount, FrameIndex, Grid};
//!
//! let mut grid = Grid::<f32, Bin>::filled(0.0, FrameCount::new(2), ColumnCount::new(4));
//! grid[(FrameIndex::new(1), ColumnIndex::new(3))] = 1.0;
//! ```
//!
//! Then walk it frame by frame, here to find each frame's largest value:
//!
//! ```
//! # use tutti_spectrum::{Bin, ColumnCount, ColumnIndex, FrameCount, FrameIndex, Grid};
//! # let mut grid = Grid::<f32, Bin>::filled(0.0, FrameCount::new(2), ColumnCount::new(4));
//! # grid[(FrameIndex::new(1), ColumnIndex::new(3))] = 1.0;
//! let peaks: Vec<f32> = grid
//!     .rows()
//!     .map(|row| row.iter().copied().fold(0.0, f32::max))
//!     .collect();
//! assert_eq!(peaks, [0.0, 1.0]);
//! ```
//!
//! # Which type should you use?
//!
//! - [`Spectrum`] is one frame.
//! - [`GridView`] is many frames that you borrow.
//! - [`Grid`] is many frames that you own.
//! - [`Series`] is one value per frame, such as a loudness curve.
//!
//! [`SpectrumMut`], [`GridViewMut`] and [`SeriesMut`] are the writable forms.
//!
//! # Columns have a kind
//!
//! The kind of column is part of the type: [`Bin`], [`PitchClass`], [`Coefficient`] or [`Band`]. So
//! you cannot pass a table of note names where frequencies are expected:
//!
//! ```compile_fail,E0308
//! use tutti_spectrum::{Bin, ColumnCount, Grid, PitchClass};
//!
//! let chroma = Grid::<f32, PitchClass>::new(vec![0.0; 12], ColumnCount::TWELVE).unwrap();
//! let bins: Grid<f32, Bin> = chroma;
//! ```
//!
//! Positions and counts are separate types too, for frames and for columns. You cannot swap them by
//! accident.
//!
//! # Reading a Fourier transform
//!
//! A *Fourier transform* gives a [`Complex`] number for each bin. [`magnitude()`] gives its size
//! and [`phase()`] its angle. [`ColumnCount::of_real_dft`] says how many bins there are.
//!
//! No type here records the sample rate. Keep it beside your data.
//!
//! # Re-exports
//!
//! [`tutti_units`] is re-exported for the units in this crate's signatures, and [`num_complex`] for
//! [`Complex`]. With the `fft` feature, `rustfft` is re-exported too.
//!
//! # Crate features
//!
//! - `serde` (off by default): `Serialize` and `Deserialize` for the counts, positions and column
//!   kinds.
//! - `fft` (off by default): `FftFloat`, for code that runs transforms with `rustfft`. It needs
//!   `std`.
//!
//! Without `fft` the crate is `no_std` (with `alloc`). It has no `unsafe` code.
#![forbid(unsafe_code)]
#![cfg_attr(not(test), no_std)]
#![cfg_attr(docsrs, feature(doc_cfg))]
#![deny(missing_docs)]

extern crate alloc;

mod axis;
mod column;
mod error;
#[cfg(feature = "fft")]
mod fft_float;
mod frame;
mod grid;
mod magnitude;
mod range;
mod series;
mod spectrum;

pub use axis::{Axis, Band, Bin, Coefficient, Dynamic, PitchClass};
pub use column::{ColumnCount, ColumnIndex};
pub use error::GridError;
#[cfg(feature = "fft")]
pub use fft_float::FftFloat;
pub use frame::{FrameCount, FrameIndex};
pub use grid::{Grid, GridView, GridViewMut, Rows, RowsMut};
pub use magnitude::{magnitude, phase};
/// A complex number: the value of one bin of a Fourier transform. It comes from `num-complex`.
///
/// # Examples
///
/// ```
/// use tutti_spectrum::Complex;
///
/// let bin = Complex::new(3.0f32, 4.0); // real and imaginary parts
/// assert_eq!((bin.re, bin.im), (3.0, 4.0));
/// ```
pub use num_complex::Complex;

pub use series::{Series, SeriesMut};
pub use spectrum::{Spectrum, SpectrumMut};

// The crates whose types and traits appear in the signatures above.
/// Where [`Complex`] comes from.
pub use num_complex;
/// The transforms that `FftFloat` is a bound for.
#[cfg(feature = "fft")]
#[cfg_attr(docsrs, doc(cfg(feature = "fft")))]
pub use rustfft;
/// The units in this crate's signatures, such as `Samples` and `Radians`.
pub use tutti_units;

// The README's examples are compiled as tests.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct ReadmeDoctests;
