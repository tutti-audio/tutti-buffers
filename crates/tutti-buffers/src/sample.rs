//! The sample formats ([`Sample`], [`SampleFormat`]), the 24-bit integer [`I24`], and [`convert`].

use crate::{BufferError, bounds};
use core::array::TryFromSliceError;
use core::fmt::Debug;

pub(crate) mod sealed {
    /// The closed set of formats: only this crate adds one.
    pub trait Sealed {
        /// The bit width of an integer format, `None` for a float.
        const INT_BITS: Option<u32>;
        /// The value of an integer format, `None` for a float.
        fn to_int(self) -> Option<i32>;
        /// The format's value for an integer already within its range. A float
        /// format never reaches this.
        fn from_int(x: i32) -> Self;
        /// The format's value for a nominal-unit `f64`, and whether the rule
        /// clipped it: the one place a float becomes this format.
        fn from_f64_clipped(x: f64) -> (Self, bool)
        where
            Self: Sized;
    }
}

/// The storage formats a [`Sample`] can be, as a value: what an encoder, a
/// device or a file header dispatches on at run time.
///
/// [`Sample::FORMAT`] names an implementor's variant. With the `serde` feature
/// it is the variant's name on a wire.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[non_exhaustive]
pub enum SampleFormat {
    /// Signed 8-bit integer.
    I8,
    /// Signed 16-bit integer.
    I16,
    /// Signed 24-bit integer ([`I24`]).
    I24,
    /// Signed 32-bit integer.
    I32,
    /// Unsigned 8-bit offset binary: the [`I8`](Self::I8) value with the sign
    /// bit flipped, silence at `0x80`.
    U8,
    /// Unsigned 16-bit offset binary: the [`I16`](Self::I16) value with the
    /// sign bit flipped, silence at `0x8000`.
    U16,
    /// Unsigned 32-bit offset binary: the [`I32`](Self::I32) value with the
    /// sign bit flipped, silence at `0x8000_0000`.
    U32,
    /// 32-bit float.
    F32,
    /// 64-bit float.
    F64,
}

/// A type that holds one audio value in memory, as a file, a device, a plugin port or a wire
/// does: an integer or float format such as `i16`, [`I24`] or `f32`.
///
/// Audio is exchanged as values in `-1.0..1.0` ("full scale"), whatever the format stores. A
/// float format stores that value directly and an integer format stores it multiplied by
/// `2^(n-1)`.
///
/// The implementors are `i8`, `i16`, [`I24`], `i32`, `u8`, `u16`, `u32`, `f32`
/// and `f64`; the trait is sealed. A float format holds the signal as it is,
/// nominally within `-1.0..=1.0`. An `n`-bit integer format holds it scaled by
/// `2^(n-1)`, so full scale is `-2^(n-1)` (that is `-1.0`) to `2^(n-1) - 1`.
/// An unsigned format is offset binary: its value is the signed integer of the
/// same width with the sign bit flipped, so `-1.0` is `0`, silence is
/// `2^(n-1)` and the top of the range is `MAX`; every rule below applies to
/// the signed value.
///
/// # Conversion
///
/// [`convert_to`](Self::convert_to) is the one conversion between any two
/// formats, and every pair follows the same rule:
///
/// - integer to float is `x / 2^(n-1)`; the result is exact in `f64`, and
///   `f32` rounds it to nearest even;
/// - float to integer is `x * 2^(n-1)`, rounded half to even, clipped to
///   `[MIN, MAX]` of the integer; NaN is `0`, and an infinity clips;
/// - float to float is a plain cast;
/// - integer to integer is the composition of the two above, computed in
///   integers with no float hop. Widening shifts left by the width difference
///   and is exact. Narrowing divides by `2^(n-m)`, rounds half to even and
///   clips to the target's range (so the source's `MAX` into a narrower format
///   rounds up out of range and clips to the target's `MAX`).
///
/// Some round trips return the original and some do not:
///
/// - Widening an integer and narrowing it back returns the original.
/// - An integer converted to a float and back to the same integer format returns the original
///   when the float holds every bit of the integer: always for `f64`, and for `f32` up to 24
///   bits (`i8`, `i16`, [`I24`]). An `i32` through `f32` can change.
/// - A float converted to an integer and back is within one least significant bit of the
///   original (half of one for a value the integer format can hold, more only where the value
///   clips).
/// - Narrowing an integer and widening it back loses the bits narrowing dropped.
///
/// ```
/// use tutti_buffers::Sample;
///
/// assert_eq!(0.5f32.convert_to::<i16>(), 16384);
/// assert_eq!(16384i16.convert_to::<f32>(), 0.5);
/// assert_eq!(2.0f32.convert_to::<i16>(), i16::MAX); // clips
/// assert_eq!(f32::NAN.convert_to::<i16>(), 0);
/// assert_eq!(0x1234i16.convert_to::<i32>(), 0x1234_0000);
/// assert_eq!(0.0f32.convert_to::<u16>(), 0x8000); // offset-binary silence
/// assert_eq!(0x8000u16.convert_to::<i16>(), 0);
/// ```
pub trait Sample:
    sealed::Sealed + Copy + Debug + PartialEq + PartialOrd + Send + Sync + 'static
{
    /// The value that plays as silence: zero, or the mid-scale value for an unsigned format.
    ///
    /// ```
    /// use tutti_buffers::Sample;
    ///
    /// assert_eq!(<i16 as Sample>::SILENCE, 0);
    /// assert_eq!(<u16 as Sample>::SILENCE, 0x8000);
    /// ```
    const SILENCE: Self;

    /// The bits one value occupies: 8, 16, 24, 32 or 64.
    ///
    /// ```
    /// use tutti_buffers::{I24, Sample};
    ///
    /// assert_eq!(<I24 as Sample>::BITS, 24);
    /// ```
    const BITS: u32;

    /// Whether the format is a float rather than a scaled integer.
    ///
    /// ```
    /// use tutti_buffers::Sample;
    ///
    /// assert!(<f32 as Sample>::IS_FLOAT && !<i16 as Sample>::IS_FLOAT);
    /// ```
    const IS_FLOAT: bool;

    /// The format as a [`SampleFormat`] value.
    ///
    /// ```
    /// use tutti_buffers::{Sample, SampleFormat};
    ///
    /// assert_eq!(<u8 as Sample>::FORMAT, SampleFormat::U8);
    /// ```
    const FORMAT: SampleFormat;

    /// The change in the full-scale value caused by one step of the integer, `2^-(n-1)` for an
    /// `n`-bit integer format; `None` for a float, which has no step.
    ///
    /// ```
    /// use tutti_buffers::Sample;
    ///
    /// assert_eq!(<i16 as Sample>::STEP, Some(1.0 / 32768.0));
    /// assert_eq!(<f32 as Sample>::STEP, None);
    /// ```
    const STEP: Option<f64>;

    /// The bytes of one stored value, an array of `BITS / 8` of them: `[u8; 3]` for [`I24`].
    ///
    /// `S::Bytes::try_from` takes the array from a slice of that length.
    type Bytes: AsRef<[u8]>
        + for<'a> TryFrom<&'a [u8], Error = TryFromSliceError>
        + Copy
        + Debug
        + PartialEq
        + Send
        + Sync
        + 'static;

    /// Returns the stored value's bytes, least significant first: the order of WAV.
    ///
    /// The value is not converted: an offset-binary format gives its offset-binary bytes and a
    /// float its IEEE 754 bits.
    ///
    /// ```
    /// use tutti_buffers::{I24, Sample};
    ///
    /// fn little_endian<S: Sample>(samples: &[S]) -> Vec<u8> {
    ///     samples.iter().flat_map(|s| s.to_le_bytes().as_ref().to_vec()).collect()
    /// }
    ///
    /// assert_eq!(little_endian(&[0x0102i16, -2]), [0x02, 0x01, 0xfe, 0xff]);
    /// assert_eq!(little_endian(&[I24::MIN]), [0x00, 0x00, 0x80]);
    /// ```
    #[must_use]
    fn to_le_bytes(self) -> Self::Bytes;

    /// Returns the value stored as `bytes`, least significant first. Every array of bytes is a
    /// value.
    ///
    /// ```
    /// use tutti_buffers::Sample;
    ///
    /// assert_eq!(<i16 as Sample>::from_le_bytes([0x02, 0x01]), 0x0102);
    /// ```
    #[must_use]
    fn from_le_bytes(bytes: Self::Bytes) -> Self;

    /// Returns the stored value's bytes, most significant first: the order of AIFF. Otherwise
    /// as [`to_le_bytes`](Self::to_le_bytes).
    ///
    /// ```
    /// use tutti_buffers::Sample;
    ///
    /// assert_eq!(Sample::to_be_bytes(0x0102i16), [0x01, 0x02]);
    /// ```
    #[must_use]
    fn to_be_bytes(self) -> Self::Bytes;

    /// Returns the value stored as `bytes`, most significant first. Every array of bytes is a
    /// value.
    ///
    /// ```
    /// use tutti_buffers::Sample;
    ///
    /// assert_eq!(<i16 as Sample>::from_be_bytes([0x01, 0x02]), 0x0102);
    /// ```
    #[must_use]
    fn from_be_bytes(bytes: Self::Bytes) -> Self;

    /// Returns the full-scale value (see the trait docs) as an `f64`: an integer divided by
    /// `2^(n-1)`, exactly, or a float widened.
    ///
    /// ```
    /// use tutti_buffers::Sample;
    ///
    /// assert_eq!(16384i16.to_f64(), 0.5);
    /// ```
    #[must_use]
    fn to_f64(self) -> f64;

    /// Returns the sample for a full-scale value `x` (see the trait docs): a float is cast, an
    /// integer is `x` times `2^(n-1)`, rounded half to even and clipped to the format's range,
    /// with NaN as `0`.
    ///
    /// ```
    /// use tutti_buffers::Sample;
    ///
    /// assert_eq!(i16::from_f64(0.5), 16384);
    /// assert_eq!(i16::from_f64(2.0), i16::MAX);
    /// ```
    #[must_use]
    fn from_f64(x: f64) -> Self;

    /// Converts to another format by the rule in the [trait docs](Sample).
    #[inline]
    #[must_use]
    fn convert_to<T: Sample>(self) -> T {
        self.convert_to_clipped().0
    }

    /// Converts to another format as [`convert_to`](Self::convert_to) does,
    /// and says whether the value was clipped: past an integer target's `MAX`
    /// or `MIN` before the clamp. A float target never clips, and NaN, which
    /// reads as `0`, is not a clip.
    ///
    /// ```
    /// use tutti_buffers::Sample;
    ///
    /// assert_eq!(1.0f32.convert_to_clipped::<i16>(), (i16::MAX, true));
    /// assert_eq!((-1.0f32).convert_to_clipped::<i16>(), (i16::MIN, false));
    /// assert_eq!(i16::MAX.convert_to_clipped::<i8>(), (i8::MAX, true));
    /// ```
    #[inline]
    #[must_use]
    fn convert_to_clipped<T: Sample>(self) -> (T, bool) {
        match (Self::INT_BITS, self.to_int(), T::INT_BITS) {
            (Some(from), Some(x), Some(to)) => {
                let (v, clipped) = rescale_clipped(x, from, to);
                (T::from_int(v), clipped)
            }
            _ => T::from_f64_clipped(self.to_f64()),
        }
    }
}

/// The nominal-unit scale of an `n`-bit integer format: `2^(n-1)`.
#[inline]
const fn scale(bits: u32) -> f64 {
    (1u64 << (bits - 1)) as f64
}

/// One least significant bit of an `n`-bit integer format in nominal units:
/// the reciprocal of [`scale`].
const fn step(bits: u32) -> f64 {
    1.0 / scale(bits)
}

/// Float to an `n`-bit integer: scale, round half to even, clip. NaN is `0`.
/// The flag says the rounded value lay past `MAX` or `MIN` and was clipped;
/// NaN is not a clip.
///
/// Branch-free, so a loop over it vectorizes. The scaled value is first limited
/// to `[-s - 1, s]`, which keeps every clip a clip and every in-range value
/// as it is (a value at `s - 0.5` rounds to the even `s`, a clip either way),
/// and bounds it far below `2^51`: there, adding and subtracting `1.5 * 2^52`
/// rounds it to an integer under the default round-half-to-even mode, which
/// is what `rint` does.
#[inline]
fn float_to_int_clipped(x: f64, bits: u32) -> (i32, bool) {
    /// `1.5 * 2^52`: the sum's ulp is `1`, so the add rounds to an integer.
    const ROUND: f64 = 6_755_399_441_055_744.0;
    let s = scale(bits);
    let capped = x * s;
    let capped = if capped > s { s } else { capped };
    let capped = if capped < -s - 1.0 { -s - 1.0 } else { capped };
    let v = (capped + ROUND) - ROUND;
    let nan = x.is_nan();
    let clipped = !nan & ((v > s - 1.0) | (v < -s));
    let v = if v > s - 1.0 { s - 1.0 } else { v };
    let v = if v < -s { -s } else { v };
    (if nan { 0 } else { v as i32 }, clipped)
}

/// An `n`-bit integer to `m` bits: the exact integer form of scaling by
/// `2^(m-n)`, rounding half to even and clipping to the `m`-bit range. The
/// flag says the rounded value lay outside that range and was clipped.
#[inline]
fn rescale_clipped(x: i32, from: u32, to: u32) -> (i32, bool) {
    let x = i64::from(x);
    if to >= from {
        return ((x << (to - from)) as i32, false);
    }
    let d = from - to;
    let floor = x >> d;
    let rem = x & ((1 << d) - 1);
    let half = 1i64 << (d - 1);
    let up = rem > half || (rem == half && floor & 1 == 1);
    let q = floor + i64::from(up);
    let max = (1i64 << (to - 1)) - 1;
    (q.clamp(-max - 1, max) as i32, q > max || q < -max - 1)
}

/// The four byte conversions of a [`Sample`], each the inherent one of `$t`.
macro_rules! stored_bytes {
    ($t:ty) => {
        type Bytes = [u8; size_of::<$t>()];
        #[inline]
        fn to_le_bytes(self) -> Self::Bytes {
            <$t>::to_le_bytes(self)
        }
        #[inline]
        fn from_le_bytes(bytes: Self::Bytes) -> Self {
            <$t>::from_le_bytes(bytes)
        }
        #[inline]
        fn to_be_bytes(self) -> Self::Bytes {
            <$t>::to_be_bytes(self)
        }
        #[inline]
        fn from_be_bytes(bytes: Self::Bytes) -> Self {
            <$t>::from_be_bytes(bytes)
        }
    };
}

macro_rules! int_sample {
    ($t:ty, $bits:literal, $format:ident) => {
        impl sealed::Sealed for $t {
            const INT_BITS: Option<u32> = Some($bits);
            #[inline]
            fn to_int(self) -> Option<i32> {
                Some(i32::from(self))
            }
            #[inline]
            fn from_int(x: i32) -> Self {
                x as $t
            }
            #[inline]
            fn from_f64_clipped(x: f64) -> (Self, bool) {
                let (v, clipped) = float_to_int_clipped(x, $bits);
                (v as $t, clipped)
            }
        }
        impl Sample for $t {
            const SILENCE: Self = 0;
            const BITS: u32 = $bits;
            const IS_FLOAT: bool = false;
            const FORMAT: SampleFormat = SampleFormat::$format;
            const STEP: Option<f64> = Some(step($bits));
            stored_bytes!($t);
            #[inline]
            fn to_f64(self) -> f64 {
                f64::from(i32::from(self)) / scale($bits)
            }
            #[inline]
            fn from_f64(x: f64) -> Self {
                <Self as sealed::Sealed>::from_f64_clipped(x).0
            }
        }
    };
}

int_sample!(i8, 8, I8);
int_sample!(i16, 16, I16);
int_sample!(i32, 32, I32);

/// An offset-binary format: `$t` holds the `$signed` value of the same width
/// with the sign bit flipped, and every rule runs on the signed value.
macro_rules! offset_sample {
    ($t:ty, $signed:ty, $bits:literal, $format:ident) => {
        impl sealed::Sealed for $t {
            const INT_BITS: Option<u32> = Some($bits);
            #[inline]
            fn to_int(self) -> Option<i32> {
                Some(i32::from((self ^ Self::SILENCE) as $signed))
            }
            #[inline]
            fn from_int(x: i32) -> Self {
                (x as $signed as $t) ^ Self::SILENCE
            }
            #[inline]
            fn from_f64_clipped(x: f64) -> (Self, bool) {
                let (v, clipped) = float_to_int_clipped(x, $bits);
                (Self::from_int(v), clipped)
            }
        }
        impl Sample for $t {
            const SILENCE: Self = 1 << ($bits - 1);
            const BITS: u32 = $bits;
            const IS_FLOAT: bool = false;
            const FORMAT: SampleFormat = SampleFormat::$format;
            const STEP: Option<f64> = Some(step($bits));
            stored_bytes!($t);
            #[inline]
            fn to_f64(self) -> f64 {
                f64::from((self ^ Self::SILENCE) as $signed) / scale($bits)
            }
            #[inline]
            fn from_f64(x: f64) -> Self {
                <Self as sealed::Sealed>::from_f64_clipped(x).0
            }
        }
    };
}

offset_sample!(u8, i8, 8, U8);
offset_sample!(u16, i16, 16, U16);
offset_sample!(u32, i32, 32, U32);

impl sealed::Sealed for I24 {
    const INT_BITS: Option<u32> = Some(24);
    #[inline]
    fn to_int(self) -> Option<i32> {
        Some(self.get())
    }
    #[inline]
    fn from_int(x: i32) -> Self {
        I24::new(x).expect("from_int takes an integer within the format's range")
    }
    #[inline]
    fn from_f64_clipped(x: f64) -> (Self, bool) {
        let (v, clipped) = float_to_int_clipped(x, 24);
        (
            I24::new(v).expect("float_to_int_clipped clips to the 24-bit range"),
            clipped,
        )
    }
}

impl Sample for I24 {
    const SILENCE: Self = I24::ZERO;
    const BITS: u32 = 24;
    const IS_FLOAT: bool = false;
    const FORMAT: SampleFormat = SampleFormat::I24;
    const STEP: Option<f64> = Some(step(24));
    stored_bytes!(I24);
    #[inline]
    fn to_f64(self) -> f64 {
        f64::from(self.get()) / scale(24)
    }
    #[inline]
    fn from_f64(x: f64) -> Self {
        <Self as sealed::Sealed>::from_f64_clipped(x).0
    }
}

impl sealed::Sealed for f32 {
    const INT_BITS: Option<u32> = None;
    #[inline]
    fn to_int(self) -> Option<i32> {
        None
    }
    #[inline]
    fn from_int(_: i32) -> Self {
        0.0
    }
    #[inline]
    fn from_f64_clipped(x: f64) -> (Self, bool) {
        (x as f32, false)
    }
}

impl Sample for f32 {
    const SILENCE: Self = 0.0;
    const BITS: u32 = 32;
    const IS_FLOAT: bool = true;
    const FORMAT: SampleFormat = SampleFormat::F32;
    const STEP: Option<f64> = None;
    stored_bytes!(f32);
    #[inline]
    fn to_f64(self) -> f64 {
        f64::from(self)
    }
    #[inline]
    fn from_f64(x: f64) -> Self {
        <Self as sealed::Sealed>::from_f64_clipped(x).0
    }
}

impl sealed::Sealed for f64 {
    const INT_BITS: Option<u32> = None;
    #[inline]
    fn to_int(self) -> Option<i32> {
        None
    }
    #[inline]
    fn from_int(_: i32) -> Self {
        0.0
    }
    #[inline]
    fn from_f64_clipped(x: f64) -> (Self, bool) {
        (x, false)
    }
}

impl Sample for f64 {
    const SILENCE: Self = 0.0;
    const BITS: u32 = 64;
    const IS_FLOAT: bool = true;
    const FORMAT: SampleFormat = SampleFormat::F64;
    const STEP: Option<f64> = None;
    stored_bytes!(f64);
    #[inline]
    fn to_f64(self) -> f64 {
        self
    }
    #[inline]
    fn from_f64(x: f64) -> Self {
        <Self as sealed::Sealed>::from_f64_clipped(x).0
    }
}

/// A signed 24-bit integer sample, stored as three little-endian bytes.
///
/// The value is in [`MIN`](Self::MIN)`..=`[`MAX`](Self::MAX) (`-8_388_608..=8_388_607`).
/// It occupies exactly three bytes, so a slice of them is the 24-bit PCM a file or device
/// holds, not an `i32` with an unused byte.
///
/// Make one with [`new`](Self::new), which returns `None` outside the range (a literal is
/// `new(x).unwrap()`), and read it with [`get`](Self::get). `TryFrom<i32>` agrees
/// with `new`, `From<I24>` converts to `i32`, and `i8` and `i16` convert to `I24` without loss.
/// With the `serde` feature a value is serialized as its `i32` and is rejected on
/// deserialization outside the range.
///
/// ```
/// use tutti_buffers::I24;
///
/// assert_eq!(I24::new(-5).map(I24::get), Some(-5));
/// assert_eq!(I24::new(1 << 23), None);
/// assert_eq!(size_of::<I24>(), 3);
/// ```
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(try_from = "i32", into = "i32"))]
#[repr(transparent)]
pub struct I24([u8; 3]);

/// The error returned when converting an `i32` to an [`I24`] outside `-8388608..=8388607`. The
/// field holds the value that was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
#[error("{0:?} is not within -8388608..=8388607")]
pub struct TryFromI24Error(pub i32);

impl I24 {
    /// The smallest value, `-8_388_608`.
    pub const MIN: I24 = I24::new(-(1 << 23)).unwrap();
    /// The largest value, `8_388_607`.
    pub const MAX: I24 = I24::new((1 << 23) - 1).unwrap();
    /// Zero.
    pub const ZERO: I24 = I24([0; 3]);

    /// Returns the value `raw`, or `None` if `raw` is outside the 24-bit range. It never clamps.
    #[inline]
    #[must_use]
    pub const fn new(raw: i32) -> Option<Self> {
        if raw >= -(1 << 23) && raw < (1 << 23) {
            let b = raw.to_le_bytes();
            Some(Self([b[0], b[1], b[2]]))
        } else {
            None
        }
    }

    /// The raw value, sign-extended.
    #[inline]
    #[must_use]
    pub const fn get(self) -> i32 {
        // Place the three bytes in the top of an `i32`, then shift arithmetically.
        i32::from_le_bytes([0, self.0[0], self.0[1], self.0[2]]) >> 8
    }

    /// The three little-endian bytes.
    #[inline]
    #[must_use]
    pub const fn to_le_bytes(self) -> [u8; 3] {
        self.0
    }

    /// The value of three little-endian bytes. Every byte triple is a
    /// value.
    #[inline]
    #[must_use]
    pub const fn from_le_bytes(bytes: [u8; 3]) -> Self {
        Self(bytes)
    }

    /// The three big-endian bytes: the order of 24-bit AIFF.
    #[inline]
    #[must_use]
    pub const fn to_be_bytes(self) -> [u8; 3] {
        [self.0[2], self.0[1], self.0[0]]
    }

    /// The value of three big-endian bytes. Every byte triple is a value.
    #[inline]
    #[must_use]
    pub const fn from_be_bytes(bytes: [u8; 3]) -> Self {
        Self([bytes[2], bytes[1], bytes[0]])
    }
}

impl core::fmt::Display for I24 {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        core::fmt::Display::fmt(&self.get(), f)
    }
}

impl Default for I24 {
    fn default() -> Self {
        Self::ZERO
    }
}

impl core::fmt::Debug for I24 {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "I24({})", self.get())
    }
}

impl PartialOrd for I24 {
    fn partial_cmp(&self, other: &Self) -> Option<core::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for I24 {
    fn cmp(&self, other: &Self) -> core::cmp::Ordering {
        self.get().cmp(&other.get())
    }
}

impl TryFrom<i32> for I24 {
    type Error = TryFromI24Error;

    #[inline]
    fn try_from(raw: i32) -> Result<Self, TryFromI24Error> {
        Self::new(raw).ok_or(TryFromI24Error(raw))
    }
}

impl From<I24> for i32 {
    #[inline]
    fn from(value: I24) -> i32 {
        value.get()
    }
}

impl From<i8> for I24 {
    #[inline]
    fn from(value: i8) -> Self {
        let b = i32::from(value).to_le_bytes();
        Self([b[0], b[1], b[2]])
    }
}

impl From<i16> for I24 {
    #[inline]
    fn from(value: i16) -> Self {
        let b = i32::from(value).to_le_bytes();
        Self([b[0], b[1], b[2]])
    }
}

/// Converts every sample of `src` into `dst`'s format by the rule in [`Sample`], and returns how
/// many values clipped.
///
/// Converts each value independently, so the slices may be mono, interleaved or one plane of a
/// planar buffer; both must have the same number of values. Writes into `dst` without
/// allocating ([`AudioBuf::map`](crate::AudioBuf::map) allocates a new buffer). To change
/// between interleaved and planar, see [`Planes::interleave_into`](crate::Planes::interleave_into)
/// and [`PlanesMut::deinterleave_from`](crate::PlanesMut::deinterleave_from).
///
/// ```
/// use tutti_buffers::convert;
///
/// let src = [0.5f32, -1.0, 2.0, f32::NAN];
/// let mut dst = [0i16; 4];
/// let clips = convert(&src, &mut dst)?;
/// assert_eq!(dst, [16384, -32768, 32767, 0]);
/// assert_eq!(clips, 1); // only the 2.0: -1.0 is `MIN` exactly, NaN reads as 0
/// # Ok::<(), tutti_buffers::BufferError>(())
/// ```
///
/// # Errors
///
/// [`BufferError::LengthMismatch`] if the two lengths differ, counted in samples. Nothing is
/// written then.
pub fn convert<A: Sample, B: Sample>(src: &[A], dst: &mut [B]) -> Result<u64, BufferError> {
    bounds::same_len(src.len(), dst.len())?;
    Ok(convert_run(src, dst))
}

/// Converts `src` into `dst` sample by sample, as far as the shorter runs, and counts the values
/// that clipped. The one loop every conversion (format, interleave, deinterleave) runs, over the
/// sources and destinations in the order the layout pairs them.
pub(crate) fn convert_run<'s, 'd, A: Sample + 's, B: Sample + 'd>(
    src: impl IntoIterator<Item = &'s A>,
    dst: impl IntoIterator<Item = &'d mut B>,
) -> u64 {
    let mut clips = 0;
    for (d, &s) in dst.into_iter().zip(src) {
        let (v, clip) = s.convert_to_clipped();
        *d = v;
        clips += u64::from(clip);
    }
    clips
}

#[cfg(test)]
mod tests;
