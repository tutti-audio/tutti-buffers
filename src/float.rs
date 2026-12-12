//! [`Float`]: the two arithmetic types, their width as a value ([`FloatWidth`]), the type
//! built over a width ([`OverFloat`], [`ByWidth`]) and the formats a float reads ([`ReadsAs`]).

use crate::{I24, Sample, SampleFormat};
use core::fmt::Debug;
use tutti_units::{ReadPosition, Real, RunningPhase, Samples};

/// The two float widths, as a value: what a plugin ABI, a shared-memory buffer or a
/// wire says audio is exchanged in, where an integer format is not a choice.
///
/// [`Float::WIDTH`] names an implementor's variant. It converts to the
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

/// An integer [`SampleFormat`] is no [`FloatWidth`].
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

/// A type built over a float width: `At<S>` for each `S: Float`. The shape
/// [`Float::by_width`] takes a value of, and what [`ByWidth`] holds one of at
/// each width.
///
/// ```
/// use tutti_buffers::{ByWidth, Float, OverFloat};
///
/// struct Words;
/// impl OverFloat for Words {
///     type At<S: Float> = Vec<S>;
/// }
///
/// assert!(matches!(f32::by_width::<Words>(vec![0.5]), ByWidth::F32(_)));
/// ```
pub trait OverFloat {
    /// The type at width `S`.
    type At<S: Float>;
}

/// A value of `T::At<S>` for a `S` that is `f32` or `f64`, as the one it is.
///
/// Made by [`Float::by_width`], and it carries no conversion: `F32` holds the
/// `f32` value of the shape, `F64` the `f64` one. The two arms are exhaustive:
/// `Float` is closed (`Sample` is sealed), so a float width is one of them.
pub enum ByWidth<T: OverFloat> {
    /// The value, at `f32`.
    F32(T::At<f32>),
    /// The value, at `f64`.
    F64(T::At<f64>),
}

impl<T: OverFloat> ByWidth<T> {
    /// The width this value is at.
    #[must_use]
    pub const fn width(&self) -> FloatWidth {
        match self {
            Self::F32(_) => FloatWidth::F32,
            Self::F64(_) => FloatWidth::F64,
        }
    }
}

impl<T: OverFloat> core::fmt::Debug for ByWidth<T>
where
    T::At<f32>: core::fmt::Debug,
    T::At<f64>: core::fmt::Debug,
{
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::F32(x) => f.debug_tuple("F32").field(x).finish(),
            Self::F64(x) => f.debug_tuple("F64").field(x).finish(),
        }
    }
}

/// A [`Sample`] that arithmetic runs in: `f32` or `f64`.
///
/// Its arithmetic is [`Real`]; a `Float` adds what a sample
/// format needs: plain bytes ([`Pod`](bytemuck::Pod)), so a buffer of lines of
/// it can be cast to a slice of it. The crossings from a quantity
/// ([`from_unit`](Real::from_unit)) and from a literal ([`lit`](Real::lit)) are
/// `Real`'s.
/// Widening is `From`/`Into` (a `Float` is `Into<f64>`), narrowing is `as`.
///
/// ```
/// use tutti_buffers::Float;
/// use tutti_units::Real;
///
/// assert_eq!(<f32 as Real>::sqrt(4.0), 2.0);
/// assert_eq!(<f32 as Float>::from_f32(0.5), 0.5);
/// ```
pub trait Float: Real + Sample + Default + bytemuck::Pod {
    /// The −3 dB amplitude, `1/√2 ≈ 0.7071`: the attenuation of the ITU-R
    /// BS.775 / Dolby consumer downmix for a channel folded into the front
    /// pair.
    const MINUS_3_DB: Self;

    /// This width as a value.
    const WIDTH: FloatWidth;

    /// A running phase in cycles as data of this width, in `[0, 1)`: the top
    /// [`MANTISSA_DIGITS`](Real::MANTISSA_DIGITS) bits of the position as an integer,
    /// scaled by a power of two. The integer converts exactly and so does the
    /// scaling, so the value is the position truncated to the float's own
    /// resolution and is never rounded up to `1.0`.
    ///
    /// This is the one spelling of phase to data; a processor multiplies by
    /// [`TAU`](Real::TAU) after it when its wave takes radians.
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

    /// A 64-bit word read as a `0.64` fixed-point fraction, as data of this width in `[0, 1)`:
    /// the top [`MANTISSA_DIGITS`](Real::MANTISSA_DIGITS) bits kept and truncated, so the value
    /// is uniform over the grid of `2^-MANTISSA_DIGITS` for uniform bits and never rounds up to
    /// `1.0`. The integer converts exactly and so does the scaling.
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

    /// A read position as its whole frames and a fraction of this width in `[0, 1)`:
    /// the top bits of the position's fraction (the width's mantissa, capped at the
    /// fraction's own [`FRACTION_BITS`](ReadPosition::FRACTION_BITS)) as an integer,
    /// scaled by a power of two. The integer converts exactly and so does the
    /// scaling, so the fraction is the position's truncated to the float's own
    /// resolution and is never rounded up to `1.0`, whatever the whole frames are.
    ///
    /// This is the one spelling of position to data; an interpolating read takes the
    /// frames as the index and the fraction as the weight.
    ///
    /// ```
    /// use tutti_buffers::Float;
    /// use tutti_units::{ReadPosition, Samples};
    ///
    /// let p = ReadPosition::new((7_u64 << 32) | (1 << 31));
    /// assert_eq!(f32::split_position(p), (Samples::new(7), 0.5));
    /// assert_eq!(f64::split_position(p), (Samples::new(7), 0.5));
    /// ```
    #[must_use]
    fn split_position(p: ReadPosition) -> (Samples, Self) {
        let bits = Self::MANTISSA_DIGITS.min(ReadPosition::FRACTION_BITS);
        let fraction = (p.get() & ((1 << ReadPosition::FRACTION_BITS) - 1))
            >> (ReadPosition::FRACTION_BITS - bits);
        // At most `bits` wide and scaled by a power of two: the product and narrowing are exact.
        let scaled = fraction as f64 * (1.0 / (1_u64 << bits) as f64);
        (p.frames(), Self::from_design(scaled))
    }

    /// The position `by` frames on from `p`, `by` data of a modulation: the one
    /// spelling of data to position. The offset is widened to `f64` (exact), scaled
    /// to counts (exact) and rounded to the nearest `2^-32` frame, so the sum is
    /// exact to the position's quantum, ties rounding away from zero. It saturates
    /// at [`ReadPosition::ZERO`] for an offset that reaches behind it and at
    /// [`ReadPosition::MAX`] past the range; a NaN offset moves nothing.
    ///
    /// ```
    /// use tutti_buffers::Float;
    /// use tutti_units::ReadPosition;
    ///
    /// let p = ReadPosition::new(10_u64 << 32);
    /// assert_eq!(f32::offset_position(p, 0.5).get(), (10_u64 << 32) + (1 << 31));
    /// assert_eq!(f64::offset_position(p, -11.0), ReadPosition::ZERO);
    /// ```
    #[must_use]
    fn offset_position(p: ReadPosition, by: Self) -> ReadPosition {
        let counts = Into::<f64>::into(by) * ReadPosition::COUNTS_PER_FRAME;
        // `as` saturates at the `u64` range and maps NaN to 0.
        let moved = libm::round(counts.abs()) as u64;
        ReadPosition::new(if counts >= 0.0 {
            p.get().saturating_add(moved)
        } else {
            p.get().saturating_sub(moved)
        })
    }

    /// The value of an `f32`: exact for `f64` and for `f32`.
    #[must_use]
    fn from_f32(x: f32) -> Self;
    /// The value as an `f32`: rounded to nearest even from `f64`.
    #[must_use]
    fn to_f32(self) -> f32;

    /// `x`, a value built over this width, as the `f32` or the `f64` one it
    /// is: the type-level fact that `Self` is one of the two, in a form a
    /// `match` reads. No conversion happens and nothing is allocated.
    ///
    /// What a block does to pass through code written for one width (a plugin
    /// format's ABI) while it is generic over the float. `T` names the shape
    /// of `x` ([`OverFloat`]);
    /// [`InputOutput::by_width`](crate::InputOutput::by_width) is the usual
    /// caller.
    #[must_use]
    fn by_width<T: OverFloat>(x: T::At<Self>) -> ByWidth<T>;
}

impl Float for f32 {
    const MINUS_3_DB: Self = core::f32::consts::FRAC_1_SQRT_2;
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
    fn by_width<T: OverFloat>(x: T::At<Self>) -> ByWidth<T> {
        ByWidth::F32(x)
    }
}

impl Float for f64 {
    const MINUS_3_DB: Self = core::f64::consts::FRAC_1_SQRT_2;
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
    fn by_width<T: OverFloat>(x: T::At<Self>) -> ByWidth<T> {
        ByWidth::F64(x)
    }
}

/// A [`Sample`] format a float `F` reads: `F` itself, or an integer format
/// (`i16`, [`I24`], `i32`), whose value is the [`Sample`] rule `x / 2^(n-1)`.
///
/// This is the bound of a reader that holds a [`Wave`](crate::Wave) in its
/// own format and computes in `F`: it takes one value at a time, so the
/// wave is never copied to `F` whole. A float of the other width is no
/// implementor (`f64` is not `ReadsAs<f32>`): narrowing or widening a float
/// wave is a [`map`](crate::Wave::map) the caller states. `i8` and the
/// offset-binary formats are no implementors either.
///
/// The read is exact for `i16` and [`I24`] into `f32` and `f64`, and for
/// `i32` into `f64`. `i32` into `f32` rounds to nearest even, as the
/// [`Sample`] rule does, since `f32` holds 24 bits.
///
/// ```
/// use tutti_buffers::{I24, ReadsAs};
///
/// assert_eq!(ReadsAs::<f32>::read_as(16384i16), 0.5);
/// assert_eq!(ReadsAs::<f64>::read_as(I24::of(-(1 << 23))), -1.0);
/// assert_eq!(ReadsAs::<f64>::read_as(0.25f64), 0.25);
/// ```
///
/// A float of the other width is refused:
///
/// ```compile_fail
/// use tutti_buffers::ReadsAs;
///
/// fn reads<S: ReadsAs<f32>>(_: S) {}
/// reads(0.5f64);
/// ```
pub trait ReadsAs<F: Float>: Sample {
    /// The value as `F`.
    #[must_use]
    fn read_as(self) -> F;
}

impl<F: Float> ReadsAs<F> for F {
    #[inline]
    fn read_as(self) -> F {
        self
    }
}

macro_rules! int_reads_as {
    ($($t:ty),*) => {$(
        impl<F: Float> ReadsAs<F> for $t {
            #[inline]
            fn read_as(self) -> F {
                self.convert_to::<F>()
            }
        }
    )*};
}

int_reads_as!(i16, I24, i32);

#[cfg(test)]
mod tests {
    use super::{ByWidth, Float, OverFloat};
    use tutti_units::{
        Hz, PhaseIncrement, PhaseStep, ReadPosition, RunningPhase, SampleRate, Samples,
    };

    /// A value over `S` is the `f32` arm at `f32` and the `f64` arm at
    /// `f64`, and keeps its contents.
    #[test]
    fn by_width_names_the_arm_of_the_width_it_was_made_at() {
        struct Words;
        impl OverFloat for Words {
            type At<S: Float> = Vec<S>;
        }
        fn arm<S: Float>(words: Vec<S>) -> &'static str {
            match S::by_width::<Words>(words) {
                ByWidth::F32(w) => {
                    assert_eq!(w, [0.5f32]);
                    "f32"
                }
                ByWidth::F64(w) => {
                    assert_eq!(w, [0.5f64]);
                    "f64"
                }
            }
        }
        assert_eq!(arm(vec![0.5f32]), "f32");
        assert_eq!(arm(vec![0.5f64]), "f64");
    }

    #[test]
    fn minus_3_db_is_one_over_root_two_at_both_widths() {
        assert_eq!(f32::MINUS_3_DB, core::f32::consts::FRAC_1_SQRT_2);
        assert_eq!(f64::MINUS_3_DB, core::f64::consts::FRAC_1_SQRT_2);
    }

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

    #[test]
    fn the_split_is_the_whole_frames_and_the_top_24_fraction_bits_over_two_to_the_24_at_f32() {
        for top in [0_u64, 1, 12_345, (1 << 23) + 1, (1 << 24) - 1] {
            // Garbage below the top 24 fraction bits must not change the value.
            let (whole, frac) = f32::split_position(position_at((7_u64 << 32) | (top << 8) | 0xff));
            assert_eq!(whole, Samples::new(7));
            assert_eq!(f64::from(frac), top as f64 / 16_777_216.0, "top {top}");
        }
    }

    #[test]
    fn the_split_is_the_whole_32_fraction_bits_over_two_to_the_32_at_f64() {
        for low in [0_u64, 1, 0x8000_0000, 0xffff_ffff] {
            let (whole, frac) = f64::split_position(position_at((1_900_800_u64 << 32) | low));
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
        let (whole, f32_frac) = f32::split_position(ReadPosition::MAX);
        assert_eq!(whole, Samples::new(u32::MAX as usize));
        assert!(f32_frac < 1.0);
        assert!(f64::split_position(ReadPosition::MAX).1 < 1.0);
    }

    #[test]
    fn an_offset_of_a_dyadic_frame_count_moves_exactly_that_many_quanta() {
        let base = position_at(1_000_u64 << 32);
        // 2^-3 and 3 * 2^-5 are exact in f32; 2^-32 is the quantum itself.
        assert_eq!(
            Float::offset_position(base, 0.125_f32).get(),
            (1_000_u64 << 32) + (1 << 29)
        );
        assert_eq!(
            Float::offset_position(base, -0.093_75_f32).get(),
            (1_000_u64 << 32) - 3 * (1 << 27)
        );
        assert_eq!(
            Float::offset_position(base, 2f64.powi(-32)).get(),
            (1_000_u64 << 32) + 1
        );
        assert_eq!(
            Float::offset_position(base, -(2f64.powi(-32))).get(),
            (1_000_u64 << 32) - 1
        );
    }

    #[test]
    fn an_offset_rounds_to_the_nearest_quantum() {
        let base = position_at(0x1234_u64 << 32);
        // 0.4 and 0.6 of a quantum.
        assert_eq!(Float::offset_position(base, 0.4 * 2f64.powi(-32)), base);
        assert_eq!(
            Float::offset_position(base, 0.6 * 2f64.powi(-32)).get(),
            base.get() + 1
        );
    }

    #[test]
    fn an_offset_saturates_at_the_start_and_at_the_range() {
        let base = position_at(5_u64 << 32);
        assert_eq!(Float::offset_position(base, -6.0_f32), ReadPosition::ZERO);
        assert_eq!(
            Float::offset_position(base, f32::NEG_INFINITY),
            ReadPosition::ZERO
        );
        assert_eq!(
            Float::offset_position(base, 4.0e9_f32).get(),
            base.get() + (4_000_000_000_u64 << 32)
        );
        assert_eq!(
            Float::offset_position(ReadPosition::MAX, 1.0_f32),
            ReadPosition::MAX
        );
        assert_eq!(
            Float::offset_position(base, f32::INFINITY),
            ReadPosition::MAX
        );
    }

    #[test]
    fn a_nan_offset_moves_nothing() {
        let base = position_at(77);
        assert_eq!(Float::offset_position(base, f32::NAN), base);
    }

    #[test]
    fn an_offset_of_half_a_quantum_rounds_away_from_zero_in_both_directions() {
        let base = position_at(1_000);
        let half = 2f64.powi(-33);
        assert_eq!(Float::offset_position(base, half).get(), 1_001);
        assert_eq!(Float::offset_position(base, -half).get(), 999);
        assert_eq!(
            Float::offset_position(base, -1.5 * 2f64.powi(-32)).get(),
            998
        );
    }

    #[test]
    fn a_negative_offset_moves_back_by_that_many_quanta() {
        let base = position_at((10_u64 << 32) + 5);
        assert_eq!(
            Float::offset_position(base, -2.5_f32).get(),
            (7_u64 << 32) + (1 << 31) + 5
        );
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
