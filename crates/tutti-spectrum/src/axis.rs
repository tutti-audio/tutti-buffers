//! The column axes: what the columns of a frame stand for.

use core::fmt::Debug;
use core::hash::Hash;

mod sealed {
    pub trait Sealed {}
}

/// What the columns of a frame stand for.
///
/// It is a type parameter of [`Spectrum`](crate::Spectrum) and [`Grid`](crate::Grid). Only [`Bin`],
/// [`PitchClass`], [`Coefficient`] and [`Band`] implement it.
///
/// # Examples
///
/// ```
/// use tutti_spectrum::{Axis, Bin, PitchClass};
///
/// assert_eq!(<PitchClass as Axis>::WIDTH, Some(12));
/// assert_eq!(<Bin as Axis>::WIDTH, None);
/// ```
///
/// # Mistakes the types prevent
///
/// A frame position and a column position are different types, so swapping them does not compile:
///
/// ```compile_fail,E0308
/// use tutti_spectrum::{Bin, ColumnCount, ColumnIndex, FrameIndex, Grid};
///
/// let grid = Grid::<f32, Bin>::new(vec![0.0; 8], ColumnCount::new(4)).unwrap();
/// let _ = grid[(ColumnIndex::new(0), FrameIndex::new(1))];
/// ```
///
/// A table of note names is not a table of bins:
///
/// ```compile_fail,E0308
/// use tutti_spectrum::{Bin, ColumnCount, Grid, PitchClass};
///
/// let chroma = Grid::<f32, PitchClass>::new(vec![0.0; 12], ColumnCount::TWELVE).unwrap();
/// let _: Grid<f32, Bin> = chroma;
/// ```
///
/// And there is no table of eleven note names:
///
/// ```compile_fail,E0599
/// use tutti_spectrum::{ColumnCount, PitchClass};
///
/// let _ = ColumnCount::<PitchClass>::new(11);
/// ```
pub trait Axis: sealed::Sealed + Copy + Eq + Ord + Hash + Debug + Default + 'static {
    /// The name of the axis, as error messages use it.
    const NAME: &'static str;

    /// The number of columns if it is always the same (12 for [`PitchClass`]), and `None` if not.
    const WIDTH: Option<usize>;
}

/// An [`Axis`] with any number of columns: every one except [`PitchClass`].
///
/// Some methods exist only for these, such as [`Spectrum::slice`](crate::Spectrum::slice), since part
/// of a pitch class frame would not have twelve columns.
///
/// # Examples
///
/// ```
/// use tutti_spectrum::{ColumnCount, Dynamic};
///
/// fn empty<C: Dynamic>() -> ColumnCount<C> {
///     ColumnCount::ZERO
/// }
/// assert_eq!(empty::<tutti_spectrum::Band>().get(), 0);
/// ```
pub trait Dynamic: Axis {}

/// Frequency bins: the columns of a Fourier transform of a real signal.
///
/// Bin `k` of a transform of `N` samples is the frequency `k * rate / N`, from 0 up to half the
/// sample rate (the *Nyquist* frequency).
///
/// # Examples
///
/// At 48 kHz with 4800 samples, bins are 10 Hz apart, so concert A (440 Hz) is bin 44:
///
/// ```
/// use tutti_spectrum::{Bin, ColumnIndex};
///
/// let a = ColumnIndex::<Bin>::new(44);
/// assert_eq!(a.get() as f64 * 48_000.0 / 4800.0, 440.0);
/// ```
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Bin;

/// The twelve note names of the octave, C, C#, and so on to B, whatever the octave.
///
/// The columns are those of a *chroma* vector, in twelve-tone equal temperament.
///
/// # Examples
///
/// ```
/// use tutti_spectrum::{ColumnCount, ColumnIndex, PitchClass, Spectrum};
///
/// let mut energy = [0.0f32; 12];
/// energy[9] = 1.0; // C is 0, so A is 9
/// let chroma = Spectrum::of_classes(&energy);
/// assert_eq!(chroma.len(), ColumnCount::TWELVE);
/// assert_eq!(chroma[ColumnIndex::<PitchClass>::new(9)], 1.0);
/// ```
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct PitchClass;

/// Cepstral coefficients, such as the *MFCCs* used to describe timbre.
///
/// A *cepstrum* is a transform of the logarithm of a spectrum.
///
/// # Examples
///
/// ```
/// use tutti_spectrum::{Coefficient, Spectrum};
///
/// let mfcc = [0.0f32; 13];
/// assert_eq!(Spectrum::<f32, Coefficient>::new(&mfcc).len().get(), 13);
/// ```
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Coefficient;

/// Bands of a filterbank, such as mel bands or third-octave bands.
///
/// # Examples
///
/// ```
/// use tutti_spectrum::{Band, Spectrum};
///
/// let mel = [0.0f32; 40];
/// assert_eq!(Spectrum::<f32, Band>::new(&mel).len().get(), 40);
/// ```
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Band;

impl sealed::Sealed for Bin {}

impl Axis for Bin {
    const NAME: &'static str = "bin";
    const WIDTH: Option<usize> = None;
}

impl Dynamic for Bin {}

impl sealed::Sealed for PitchClass {}

impl Axis for PitchClass {
    const NAME: &'static str = "pitch class";
    const WIDTH: Option<usize> = Some(12);
}

impl sealed::Sealed for Coefficient {}

impl Axis for Coefficient {
    const NAME: &'static str = "coefficient";
    const WIDTH: Option<usize> = None;
}

impl Dynamic for Coefficient {}

impl sealed::Sealed for Band {}

impl Axis for Band {
    const NAME: &'static str = "band";
    const WIDTH: Option<usize> = None;
}

impl Dynamic for Band {}
