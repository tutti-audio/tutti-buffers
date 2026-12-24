//! [`Float`]: the two arithmetic types, their width as a value ([`FloatWidth`]) and the formats
//! a float reads ([`IntoFloat`]).

use crate::{Block, BlockByWidth, I24, Sample, SampleFormat};
use core::fmt::Debug;
use tutti_units::Real;

/// Whether a float sample is 32 or 64 bits wide, as a value you can store and compare.
///
/// Use it where only a float is allowed, such as a plugin interface that exchanges `f32` or
/// `f64` audio; [`SampleFormat`] also covers the integer formats.
///
/// [`Float::WIDTH`] gives an implementor's variant. It converts to the
/// [`SampleFormat`] of the same width, and a [`SampleFormat`] converts back only
/// when it is a float. With the `serde` feature it is the variant's name on a
/// wire.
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
    /// The bytes one value occupies: 4 or 8.
    #[must_use]
    pub const fn bytes(self) -> usize {
        match self {
            Self::F32 => size_of::<f32>(),
            Self::F64 => size_of::<f64>(),
        }
    }
}

/// The error returned when converting an integer [`SampleFormat`] to a [`FloatWidth`]. The field
/// holds the format that was refused.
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

/// A [`Sample`] that is a floating-point number you do arithmetic in: `f32` or `f64`.
///
/// `Float` extends [`Real`], which supplies the math (`sqrt`, constants, and the conversions
/// [`from_unit`](Real::from_unit) and [`lit`](Real::lit) from a unit or a literal), and adds what a
/// sample type needs: it is [`Pod`](bytemuck::Pod), so a slice of bytes of the right length and
/// alignment can be cast to a slice of it. Widening to `f64` is `From`/`Into`; narrowing is `as`.
///
/// A buffer stores audio as any [`Sample`]; a `Float` is what a processor computes in.
/// [`convert`](crate::convert) changes one into the other.
///
/// A `Float` is for computing, on any target. To share its values between threads, name
/// [`AtomicSample`](crate::AtomicSample) beside it (`F: Float + AtomicSample`), which `f64` has
/// only where the target has 64-bit atomics.
///
/// ```
/// use tutti_buffers::Float;
/// use tutti_units::Real;
///
/// assert_eq!(<f32 as Real>::sqrt(4.0), 2.0);
/// assert_eq!(<f32 as Float>::from_f32(0.5), 0.5);
/// ```
pub trait Float: Real + Sample + Default + bytemuck::Pod {
    /// This width as a value.
    const WIDTH: FloatWidth;

    /// The value of an `f32`: exact for `f64` and for `f32`.
    #[must_use]
    fn from_f32(x: f32) -> Self;
    /// The value as an `f32`: rounded to nearest even from `f64`.
    #[must_use]
    fn to_f32(self) -> f32;

    /// Returns `block` as a [`BlockByWidth`]: the `F32` variant when `Self` is `f32` and the `F64`
    /// variant when it is `f64`. Nothing is converted or copied. [`Block::by_width`] calls this;
    /// call that instead.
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

/// A [`Sample`] that can be read as an `F` one value at a time: `F` itself, or `i16`, [`I24`]
/// or `i32`, whose value is divided by `2^(n-1)`.
///
/// Use it as a bound on code that holds an [`AudioBuf`](crate::AudioBuf) in its stored format
/// and computes in `F`, so the buffer is never copied to `F` whole. A float of the other width is no
/// implementor (`f64` is not `IntoFloat<f32>`): narrowing or widening a float
/// buffer is a [`map`](crate::AudioBuf::map) the caller states. `i8` and the
/// offset-binary formats are no implementors either.
///
/// The read is exact for `i16` and [`I24`] into `f32` and `f64`, and for
/// `i32` into `f64`. `i32` into `f32` rounds to nearest even, as the
/// [`Sample`] rule does, since `f32` holds 24 bits.
///
/// ```
/// use tutti_buffers::{I24, IntoFloat};
///
/// assert_eq!(IntoFloat::<f32>::into_float(16384i16), 0.5);
/// assert_eq!(IntoFloat::<f64>::into_float(I24::new(-(1 << 23)).unwrap()), -1.0);
/// assert_eq!(IntoFloat::<f64>::into_float(0.25f64), 0.25);
/// ```
///
/// A float of the other width is refused:
///
/// ```compile_fail
/// use tutti_buffers::IntoFloat;
///
/// fn reads<S: IntoFloat<f32>>(_: S) {}
/// reads(0.5f64);
/// ```
pub trait IntoFloat<F: Float>: Sample {
    /// The value as `F`.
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
