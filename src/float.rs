//! [`Float`]: the two arithmetic types, their width as a value ([`FloatWidth`]) and the formats
//! a float reads ([`IntoFloat`]).

use crate::{AtomicSample, Block, BlockByWidth, I24, Sample, SampleFormat};
use core::fmt::Debug;
use tutti_units::{Real, RunningPhase};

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
/// ```
/// use tutti_buffers::Float;
/// use tutti_units::Real;
///
/// assert_eq!(<f32 as Real>::sqrt(4.0), 2.0);
/// assert_eq!(<f32 as Float>::from_f32(0.5), 0.5);
/// ```
pub trait Float: Real + Sample + AtomicSample + Default + bytemuck::Pod {
    /// This width as a value.
    const WIDTH: FloatWidth;

    /// Converts a phase accumulator ([`RunningPhase`]) to this float type, as a fraction of a
    /// cycle in `[0, 1)`.
    ///
    /// The result is truncated to the float's precision (its
    /// [`MANTISSA_DIGITS`](Real::MANTISSA_DIGITS) top bits of the phase), so it never rounds up
    /// to `1.0`. Multiply by [`TAU`](Real::TAU) for radians.
    ///
    /// ```
    /// use tutti_buffers::Float;
    /// use tutti_units::{PhaseStep, RunningPhase};
    ///
    /// let half = RunningPhase::ZERO.wrapping_add(PhaseStep::new(1 << 63));
    /// assert_eq!(f32::from_phase(half), 0.5);
    /// assert_eq!(f64::from_phase(half), 0.5);
    /// ```
    #[must_use]
    fn from_phase(p: RunningPhase) -> Self {
        Self::from_fraction_bits(p.get())
    }

    /// Reads a 64-bit word as a binary fraction (the word divided by `2^64`) and returns it as
    /// this float type, in `[0, 1)`.
    ///
    /// Only the top [`MANTISSA_DIGITS`](Real::MANTISSA_DIGITS) bits are kept, so uniform bits
    /// give values uniform over steps of `2^-MANTISSA_DIGITS`, and the result never rounds up
    /// to `1.0`.
    ///
    /// ```
    /// use tutti_buffers::Float;
    ///
    /// assert_eq!(f32::from_fraction_bits(1 << 63), 0.5);
    /// assert_eq!(f64::from_fraction_bits(u64::MAX), 1.0 - 2f64.powi(-53));
    /// ```
    #[must_use]
    fn from_fraction_bits(bits: u64) -> Self {
        let digits = Self::MANTISSA_DIGITS;
        let top = bits >> (u64::BITS - digits);
        // `top` has at most `MANTISSA_DIGITS` bits and the scale is a power of two, so the `f64`
        // product is exact and so is the narrowing to `Self`.
        Self::from_design(top as f64 * (1.0 / (1_u64 << digits) as f64))
    }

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
/// assert_eq!(IntoFloat::<f64>::into_float(I24::of(-(1 << 23))), -1.0);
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

#[cfg(test)]
mod tests {
    use super::Float;
    use tutti_units::{
        Hz, PhaseIncrement, PhaseStep, ReadPosition, RunningPhase, SampleRate, Samples,
    };

    fn at(count: u64) -> RunningPhase {
        RunningPhase::ZERO.wrapping_add(PhaseStep::new(count))
    }

    #[test]
    fn the_crossing_is_the_top_24_bits_over_two_to_the_24_at_f32() {
        for top in [0_u64, 1, 12_345, (1 << 23) + 1, (1 << 24) - 1] {
            // Garbage below the top 24 bits must not change the value.
            let low = (1_u64 << 40) - 1;
            let v = f32::from_phase(at((top << 40) | low));
            assert_eq!(f64::from(v), top as f64 / 16_777_216.0, "top {top}");
        }
    }

    #[test]
    fn the_crossing_is_the_top_53_bits_over_two_to_the_53_at_f64() {
        for top in [0_u64, 1, 0x1f_ffff_ffff_ffff, (1 << 52) + 7] {
            let v = f64::from_phase(at((top << 11) | 0x7ff));
            assert_eq!(v, top as f64 / 9_007_199_254_740_992.0, "top {top}");
        }
    }

    #[test]
    fn the_crossing_stays_below_one_for_the_largest_position_at_both_widths() {
        let last = at(u64::MAX);
        assert!(f32::from_phase(last) < 1.0);
        assert!(f64::from_phase(last) < 1.0);
        assert_eq!(f32::from_phase(last), 1.0 - f32::EPSILON / 2.0);
        assert_eq!(f64::from_phase(last), 1.0 - f64::EPSILON / 2.0);
    }

    #[test]
    fn the_crossing_is_monotone_in_the_position() {
        let mut prev32 = -1.0_f32;
        let mut prev64 = -1.0_f64;
        let mut counts: Vec<u64> = (0..4096_u64)
            .map(|k| k.wrapping_mul(0x0040_1001_0020_0401))
            .collect();
        counts.sort_unstable();
        for c in counts {
            let (a, b) = (f32::from_phase(at(c)), f64::from_phase(at(c)));
            assert!(a >= prev32 && b >= prev64, "count {c}");
            (prev32, prev64) = (a, b);
        }
    }

    /// The failure a float phase had: at 0.01 Hz and 192 kHz the step is 5.2e-8 cycles, and an
    /// `f32` phase near 0.5 rounds each add to one ulp (6.0e-8), a rate 15% fast. The running
    /// phase read through `f32` wraps on the period, ten times, each to within one sample.
    #[test]
    fn an_f32_read_phase_at_001_hz_and_192_khz_completes_three_periods_to_within_a_sample() {
        let rate = SampleRate::new(192_000.0).unwrap();
        let step = PhaseStep::from(PhaseIncrement::from_frequency(Hz::new(0.01), rate));
        let period = 19_200_000_u64;
        let mut p = RunningPhase::ZERO;
        let mut wraps = 0_u32;
        let mut last = 0.0_f32;
        for n in 1..=3 * period {
            p = p.wrapping_add(step);
            let v = f32::from_phase(p);
            if v < last {
                wraps += 1;
                // The wrap lands on a multiple of the period, to within one sample.
                let k = n / period;
                assert!(n.abs_diff(k * period) <= 1, "wrap at {n}");
            }
            last = v;
        }
        assert_eq!(wraps, 2);
        assert!(f32::from_phase(p) < 1e-6 || f32::from_phase(p) > 1.0 - 1e-6);
    }

    fn position_at(count: u64) -> ReadPosition {
        ReadPosition::new(count)
    }

    /// The whole frames and the fraction of a frame, as an interpolating reader takes them.
    fn split<F: Float>(p: ReadPosition) -> (Samples, F) {
        (p.frames(), F::from_fraction_bits(p.fraction_bits()))
    }

    #[test]
    fn the_split_is_the_whole_frames_and_the_top_24_fraction_bits_over_two_to_the_24_at_f32() {
        for top in [0_u64, 1, 12_345, (1 << 23) + 1, (1 << 24) - 1] {
            // Garbage below the top 24 fraction bits must not change the value.
            let (whole, frac) = split::<f32>(position_at((7_u64 << 32) | (top << 8) | 0xff));
            assert_eq!(whole, Samples::new(7));
            assert_eq!(f64::from(frac), top as f64 / 16_777_216.0, "top {top}");
        }
    }

    #[test]
    fn the_split_is_the_whole_32_fraction_bits_over_two_to_the_32_at_f64() {
        for low in [0_u64, 1, 0x8000_0000, 0xffff_ffff] {
            let (whole, frac) = split::<f64>(position_at((1_900_800_u64 << 32) | low));
            assert_eq!(whole, Samples::new(1_900_800));
            assert_eq!(
                frac,
                low as f64 / ReadPosition::COUNTS_PER_FRAME,
                "low {low}"
            );
        }
    }

    #[test]
    fn the_split_fraction_stays_below_one_for_the_largest_position_at_both_widths() {
        let (whole, f32_frac) = split::<f32>(ReadPosition::MAX);
        assert_eq!(whole, Samples::new(u32::MAX as usize));
        assert!(f32_frac < 1.0);
        assert!(split::<f64>(ReadPosition::MAX).1 < 1.0);
    }

    /// A fraction word keeps its top mantissa bits: 0 is 0, `2^63` is a half, and the largest
    /// word is `1 - 2^-digits`, below 1 (`u64::MAX as f32 / 2^64` would round to exactly 1).
    #[test]
    fn a_fraction_word_truncates_to_the_width_and_stays_below_one() {
        assert_eq!(f32::from_fraction_bits(0), 0.0);
        assert_eq!(f64::from_fraction_bits(0), 0.0);
        assert_eq!(f32::from_fraction_bits(1 << 63), 0.5);
        assert_eq!(f64::from_fraction_bits(1 << 63), 0.5);
        assert_eq!(f32::from_fraction_bits(u64::MAX), 1.0 - 2f32.powi(-24));
        assert_eq!(f64::from_fraction_bits(u64::MAX), 1.0 - 2f64.powi(-53));
        assert!(f32::from_fraction_bits(u64::MAX) < 1.0);
    }
}
