//! [`Float`], the two number types audio is computed in, with [`FloatWidth`] and [`IntoFloat`].

use crate::{Block, BlockByWidth, I24, Sample, SampleFormat};
use core::fmt::Debug;
use tutti_units::Real;

/// `f32` or `f64`, as a value you can check at run time.
///
/// Use it where integers are not allowed, such as a plugin interface that takes either float.
/// [`SampleFormat`] also covers the integer types. With the `serde` feature it is saved as the
/// variant's name.
///
/// # Examples
///
/// ```
/// use tutti_buffers::{FloatWidth, SampleFormat};
///
/// assert_eq!(SampleFormat::from(FloatWidth::F64), SampleFormat::F64);
/// assert_eq!(FloatWidth::try_from(SampleFormat::F32), Ok(FloatWidth::F32));
/// assert!(FloatWidth::try_from(SampleFormat::I16).is_err());
/// assert_eq!(FloatWidth::F64.bytes(), 8);
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum FloatWidth {
    /// 32-bit float.
    F32,
    /// 64-bit float.
    F64,
}

impl From<FloatWidth> for SampleFormat {
    fn from(width: FloatWidth) -> Self {
        match width {
            FloatWidth::F32 => Self::F32,
            FloatWidth::F64 => Self::F64,
        }
    }
}

impl FloatWidth {
    /// Returns the size of one value in bytes: 4 or 8.
    ///
    /// See [`FloatWidth`](Self#examples) for an example.
    #[must_use]
    pub const fn bytes(self) -> usize {
        match self {
            Self::F32 => size_of::<f32>(),
            Self::F64 => size_of::<f64>(),
        }
    }
}

/// The error from asking for the [`FloatWidth`] of an integer [`SampleFormat`].
///
/// It holds the refused format.
///
/// # Examples
///
/// ```
/// use tutti_buffers::{FloatWidth, SampleFormat, TryFromFloatWidthError};
///
/// let error = FloatWidth::try_from(SampleFormat::U8).unwrap_err();
/// assert_eq!(error, TryFromFloatWidthError(SampleFormat::U8));
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
#[error("{0:?} is not a float width")]
pub struct TryFromFloatWidthError(pub SampleFormat);

impl TryFrom<SampleFormat> for FloatWidth {
    type Error = TryFromFloatWidthError;

    fn try_from(format: SampleFormat) -> Result<Self, TryFromFloatWidthError> {
        match format {
            SampleFormat::F32 => Ok(Self::F32),
            SampleFormat::F64 => Ok(Self::F64),
            integer => Err(TryFromFloatWidthError(integer)),
        }
    }
}

/// The number type that audio is computed in: `f32` or `f64`.
///
/// Bound your processing code on it to write it once for both. Audio can be stored as any
/// [`Sample`], and [`convert`](crate::convert) turns it into floats.
///
/// # Examples
///
/// A function that works at either size:
///
/// ```
/// use tutti_buffers::{Float, PlanesMut};
///
/// fn halve<F: Float>(mut audio: PlanesMut<'_, F>) {
///     for plane in audio.iter_mut() {
///         plane.iter_mut().for_each(|x| *x *= F::from_f32(0.5));
///     }
/// }
///
/// let mut samples = [1.0f64];
/// halve(PlanesMut::mono(&mut samples));
/// assert_eq!(samples, [0.5]);
/// ```
///
/// # What it includes
///
/// - The math of [`Real`], such as `sqrt` and conversions from unit types.
/// - [`Pod`](bytemuck::Pod), so that bytes of the right length and alignment can be read as floats.
/// - Widening to `f64` with `From`/`Into`, and narrowing with `as`.
///
/// It does not include sharing between threads. For that, also require
/// [`AtomicSample`](crate::AtomicSample): `F: Float + AtomicSample`. `f64` has it only on targets
/// with 64-bit atomics.
pub trait Float: Real + Sample + Default + bytemuck::Pod {
    /// This type as a [`FloatWidth`] value.
    const WIDTH: FloatWidth;

    /// Creates a value from an `f32`. This is exact for both types.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_buffers::Float;
    ///
    /// assert_eq!(<f64 as Float>::from_f32(0.5), 0.5);
    /// ```
    #[must_use]
    fn from_f32(x: f32) -> Self;
    /// Returns the value as an `f32`. An `f64` is rounded to nearest even.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_buffers::Float;
    ///
    /// assert_eq!(Float::to_f32(0.1f64), 0.1f32);
    /// ```
    #[must_use]
    fn to_f32(self) -> f32;

    /// The method behind [`Block::by_width`], which is the one to call.
    #[must_use]
    fn block_by_width<'x, 'data>(block: &'x mut Block<'data, Self>) -> BlockByWidth<'x, 'data>;
}

impl Float for f32 {
    const WIDTH: FloatWidth = FloatWidth::F32;
    #[inline]
    fn from_f32(x: f32) -> Self {
        x
    }
    #[inline]
    fn to_f32(self) -> f32 {
        self
    }
    #[inline]
    fn block_by_width<'x, 'data>(block: &'x mut Block<'data, Self>) -> BlockByWidth<'x, 'data> {
        BlockByWidth::F32(block)
    }
}

impl Float for f64 {
    const WIDTH: FloatWidth = FloatWidth::F64;
    #[inline]
    fn from_f32(x: f32) -> Self {
        f64::from(x)
    }
    #[inline]
    fn to_f32(self) -> f32 {
        self as f32
    }
    #[inline]
    fn block_by_width<'x, 'data>(block: &'x mut Block<'data, Self>) -> BlockByWidth<'x, 'data> {
        BlockByWidth::F64(block)
    }
}

/// A sample type that can be read as the float `F`, one value at a time.
///
/// Use it to compute on audio while it stays stored as integers, without copying the whole buffer to
/// floats first. It is implemented for `F` itself and for `i16`, [`I24`] and `i32`.
///
/// # Examples
///
/// ```
/// use tutti_buffers::{I24, IntoFloat};
///
/// assert_eq!(IntoFloat::<f32>::into_float(16384i16), 0.5);
/// assert_eq!(IntoFloat::<f64>::into_float(I24::new(-(1 << 23)).unwrap()), -1.0);
/// assert_eq!(IntoFloat::<f64>::into_float(0.25f64), 0.25);
/// ```
///
/// # What is left out
///
/// `i8` and the unsigned types do not implement it. Neither does the float of the other size; change
/// that with [`AudioBuf::map`](crate::AudioBuf::map):
///
/// ```compile_fail
/// use tutti_buffers::IntoFloat;
///
/// fn reads<S: IntoFloat<f32>>(_: S) {}
/// reads(0.5f64);
/// ```
///
/// # Exactness
///
/// The result is exact for `i16` and [`I24`], and for `i32` read as `f64`. An `i32` read as `f32` is
/// rounded to nearest even, because `f32` has 24 bits of precision.
pub trait IntoFloat<F: Float>: Sample {
    /// Returns the sample's full-scale value as an `F`.
    #[must_use]
    fn into_float(self) -> F;
}

impl<F: Float> IntoFloat<F> for F {
    #[inline]
    fn into_float(self) -> F {
        self
    }
}

macro_rules! int_reads_as {
    ($($t:ty),*) => {$(
        impl<F: Float> IntoFloat<F> for $t {
            #[inline]
            fn into_float(self) -> F {
                self.convert_to::<F>()
            }
        }
    )*};
}

int_reads_as!(i16, I24, i32);
