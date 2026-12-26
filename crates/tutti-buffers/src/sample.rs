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

/// The number type of audio samples, as a value you can check at run time.
///
/// A file header or a device reports one. [`Sample::FORMAT`] gives the variant for a Rust type.
/// With the `serde` feature it is saved as the variant's name.
///
/// # Examples
///
/// ```
/// use tutti_buffers::{Sample, SampleFormat};
///
/// let name = |format: SampleFormat| if format == <i16 as Sample>::FORMAT { "16-bit" } else { "other" };
/// assert_eq!(name(SampleFormat::I16), "16-bit");
/// ```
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
    /// Unsigned 8-bit, with silence at `0x80`.
    ///
    /// It is the [`I8`](Self::I8) value with the top bit flipped, called *offset binary*.
    U8,
    /// Unsigned 16-bit offset binary, with silence at `0x8000`.
    U16,
    /// Unsigned 32-bit offset binary, with silence at `0x8000_0000`.
    U32,
    /// 32-bit float.
    F32,
    /// 64-bit float.
    F64,
}

/// A number type that audio is stored in, such as `i16` or `f32`.
///
/// It is implemented for `i8`, `i16`, [`I24`], `i32`, `u8`, `u16`, `u32`, `f32` and `f64`. The
/// trait is sealed, so you cannot add to the list. To compute with samples, see
/// [`Float`](crate::Float).
///
/// # Examples
///
/// Converting between types:
///
/// ```
/// use tutti_buffers::Sample;
///
/// assert_eq!(0.5f32.convert_to::<i16>(), 16384);
/// assert_eq!(16384i16.convert_to::<f32>(), 0.5);
/// assert_eq!(0x1234i16.convert_to::<i32>(), 0x1234_0000);
/// ```
///
/// Values that do not fit are limited, which is called *clipping*:
///
/// ```
/// # use tutti_buffers::Sample;
/// assert_eq!(2.0f32.convert_to::<i16>(), i16::MAX);
/// assert_eq!(f32::NAN.convert_to::<i16>(), 0);
/// ```
///
/// Unsigned types are silent in the middle of their range:
///
/// ```
/// # use tutti_buffers::Sample;
/// assert_eq!(0.0f32.convert_to::<u16>(), 0x8000);
/// assert_eq!(0x8000u16.convert_to::<i16>(), 0);
/// ```
///
/// # Full scale
///
/// Audio runs from -1.0 to 1.0, which is called *full scale*. A float type stores that value as it
/// is.
///
/// An `n`-bit integer type stores it times `2^(n-1)`. So its range is `-2^(n-1)`, which is -1.0, to
/// `2^(n-1) - 1`, just below 1.0.
///
/// An unsigned type is *offset binary*: the signed value with the top bit flipped. -1.0 is `0` and
/// silence is `2^(n-1)`. The rules below apply to the signed value.
///
/// # Conversion
///
/// [`convert_to`](Self::convert_to) converts between any two types:
///
/// - Integer to float divides by `2^(n-1)`. It is exact in `f64`; `f32` rounds to nearest even.
/// - Float to integer multiplies by `2^(n-1)`, rounds half to even and clips. NaN becomes `0`, and
///   an infinity clips.
/// - Float to float is a plain cast.
/// - Integer to integer gives the result of going through full scale, using only integer
///   arithmetic.
///
/// Widening an integer shifts it left and is exact. Narrowing divides by `2^(n-m)`, rounds half to
/// even and clips. So the source's `MAX` rounds up out of range and clips to the target's `MAX`.
///
/// # Round trips
///
/// - Widening an integer and narrowing it again gives the original.
/// - Integer to float and back gives the original if the float holds every bit. `f64` always does.
///   `f32` does up to 24 bits, so an `i32` can change.
/// - Float to integer and back is within one step of the integer. It is within half a step if the
///   value does not clip.
/// - Narrowing an integer and widening it again loses the dropped bits.
pub trait Sample:
    sealed::Sealed + Copy + Debug + PartialEq + PartialOrd + Send + Sync + 'static
{
    /// The value that sounds as silence: 0, or the middle of the range for an unsigned type.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_buffers::Sample;
    ///
    /// assert_eq!(<i16 as Sample>::SILENCE, 0);
    /// assert_eq!(<u16 as Sample>::SILENCE, 0x8000);
    /// ```
    const SILENCE: Self;

    /// The size of one value in bits.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_buffers::{I24, Sample};
    ///
    /// assert_eq!(<I24 as Sample>::BITS, 24);
    /// ```
    const BITS: u32;

    /// `true` for `f32` and `f64`.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_buffers::Sample;
    ///
    /// assert!(<f32 as Sample>::IS_FLOAT && !<i16 as Sample>::IS_FLOAT);
    /// ```
    const IS_FLOAT: bool;

    /// This type as a [`SampleFormat`] value.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_buffers::{Sample, SampleFormat};
    ///
    /// assert_eq!(<u8 as Sample>::FORMAT, SampleFormat::U8);
    /// ```
    const FORMAT: SampleFormat;

    /// How much one integer step is worth at full scale, `2^-(n-1)`. `None` for a float.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_buffers::Sample;
    ///
    /// assert_eq!(<i16 as Sample>::STEP, Some(1.0 / 32768.0));
    /// assert_eq!(<f32 as Sample>::STEP, None);
    /// ```
    const STEP: Option<f64>;

    /// The sample as bytes: `[u8; 2]` for `i16`, `[u8; 3]` for [`I24`].
    type Bytes: AsRef<[u8]>
        + for<'a> TryFrom<&'a [u8], Error = TryFromSliceError>
        + Copy
        + Debug
        + PartialEq
        + Send
        + Sync
        + 'static;

    /// Returns the sample as bytes, least significant first (little-endian).
    ///
    /// # Examples
    ///
    /// Writing 16-bit audio as a WAV file stores it:
    ///
    /// ```
    /// use tutti_buffers::Sample;
    ///
    /// let bytes: Vec<u8> = [0x0102i16, -2].iter().flat_map(|&s| Sample::to_le_bytes(s)).collect();
    /// assert_eq!(bytes, [0x02, 0x01, 0xfe, 0xff]);
    /// ```
    #[must_use]
    fn to_le_bytes(self) -> Self::Bytes;

    /// Creates a sample from little-endian bytes.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_buffers::Sample;
    ///
    /// assert_eq!(<i16 as Sample>::from_le_bytes([0x02, 0x01]), 0x0102);
    /// ```
    #[must_use]
    fn from_le_bytes(bytes: Self::Bytes) -> Self;

    /// Returns the sample as bytes, most significant first (big-endian).
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_buffers::Sample;
    ///
    /// assert_eq!(Sample::to_be_bytes(0x0102i16), [0x01, 0x02]);
    /// ```
    #[must_use]
    fn to_be_bytes(self) -> Self::Bytes;

    /// Creates a sample from big-endian bytes.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_buffers::Sample;
    ///
    /// assert_eq!(<i16 as Sample>::from_be_bytes([0x01, 0x02]), 0x0102);
    /// ```
    #[must_use]
    fn from_be_bytes(bytes: Self::Bytes) -> Self;

    /// Returns the sample's full-scale value as an `f64`.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_buffers::Sample;
    ///
    /// assert_eq!(16384i16.to_f64(), 0.5);
    /// ```
    #[must_use]
    fn to_f64(self) -> f64;

    /// Creates a sample from a full-scale value, rounding and clipping as the
    /// [trait docs](Sample#conversion) say.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_buffers::Sample;
    ///
    /// assert_eq!(i16::from_f64(0.5), 16384);
    /// assert_eq!(i16::from_f64(2.0), i16::MAX);
    /// ```
    #[must_use]
    fn from_f64(x: f64) -> Self;

    /// Converts to another number type, as the [trait docs](Sample#conversion) say.
    #[inline]
    #[must_use]
    fn convert_to<T: Sample>(self) -> T {
        self.convert_to_clipped().0
    }

    /// Converts like [`convert_to`](Self::convert_to), and also says whether the value was clipped.
    ///
    /// A float target never clips. NaN becomes `0` and does not count as clipped.
    ///
    /// # Examples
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

/// Implements the byte conversions of [`Sample`] with the inherent methods of `$t`.
macro_rules! impl_byte_conversions {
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
            impl_byte_conversions!($t);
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
            impl_byte_conversions!($t);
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
    impl_byte_conversions!(I24);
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
    impl_byte_conversions!(f32);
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
    impl_byte_conversions!(f64);
    #[inline]
    fn to_f64(self) -> f64 {
        self
    }
    #[inline]
    fn from_f64(x: f64) -> Self {
        <Self as sealed::Sealed>::from_f64_clipped(x).0
    }
}

/// A 24-bit signed integer sample, stored in exactly three bytes.
///
/// Use it for 24-bit files and devices. A slice of `I24` is the packed audio itself, with no fourth
/// byte as an `i32` would have.
///
/// # Examples
///
/// ```
/// use tutti_buffers::I24;
///
/// assert_eq!(I24::new(-5).map(I24::get), Some(-5));
/// assert_eq!(I24::new(1 << 23), None);
/// assert_eq!(size_of::<I24>(), 3);
/// ```
///
/// # Conversions
///
/// `TryFrom<i32>` accepts what [`new`](Self::new) accepts. An `I24` converts to `i32`, and `i8` and
/// `i16` convert to `I24` without loss.
///
/// With the `serde` feature a value is saved as its `i32`. Loading a number out of range is an
/// error.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(try_from = "i32", into = "i32"))]
#[repr(transparent)]
pub struct I24([u8; 3]);

/// The error from turning an `i32` outside `-8388608..=8388607` into an [`I24`].
///
/// It holds the refused value.
///
/// # Examples
///
/// ```
/// use tutti_buffers::{I24, TryFromI24Error};
///
/// assert_eq!(I24::try_from(1 << 23), Err(TryFromI24Error(1 << 23)));
/// ```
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

    /// Creates a value, or returns `None` if `raw` does not fit in 24 bits. It never clamps.
    ///
    /// See [`I24`](Self#examples) for an example.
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

    /// Returns the value as an `i32`.
    ///
    /// See [`I24`](Self#examples) for an example.
    #[inline]
    #[must_use]
    pub const fn get(self) -> i32 {
        // Place the three bytes in the top of an `i32`, then shift arithmetically.
        i32::from_le_bytes([0, self.0[0], self.0[1], self.0[2]]) >> 8
    }

    /// Returns the three bytes, least significant first.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_buffers::I24;
    ///
    /// assert_eq!(I24::MIN.to_le_bytes(), [0x00, 0x00, 0x80]);
    /// ```
    #[inline]
    #[must_use]
    pub const fn to_le_bytes(self) -> [u8; 3] {
        self.0
    }

    /// Creates a value from three little-endian bytes. Any three bytes are valid.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_buffers::I24;
    ///
    /// assert_eq!(I24::from_le_bytes([1, 0, 0]).get(), 1);
    /// assert_eq!(I24::from_le_bytes([0xff; 3]).get(), -1);
    /// ```
    #[inline]
    #[must_use]
    pub const fn from_le_bytes(bytes: [u8; 3]) -> Self {
        Self(bytes)
    }

    /// Returns the three bytes, most significant first, as 24-bit AIFF files store them.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_buffers::I24;
    ///
    /// assert_eq!(I24::MAX.to_be_bytes(), [0x7f, 0xff, 0xff]);
    /// ```
    #[inline]
    #[must_use]
    pub const fn to_be_bytes(self) -> [u8; 3] {
        [self.0[2], self.0[1], self.0[0]]
    }

    /// Creates a value from three big-endian bytes. Any three bytes are valid.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_buffers::I24;
    ///
    /// assert_eq!(I24::from_be_bytes([0, 0, 1]).get(), 1);
    /// ```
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

/// Converts a slice of samples to another number type, and returns how many values clipped.
///
/// Each value is converted on its own by the rule in [`Sample`], so any layout works. It writes
/// into `dst` without allocating.
///
/// To change between interleaved and planar at the same time, use
/// [`Planes::interleave_into`](crate::Planes::interleave_into) or
/// [`PlanesMut::deinterleave_from`](crate::PlanesMut::deinterleave_from).
///
/// # Errors
///
/// Returns [`BufferError::LengthMismatch`] if the slices have different lengths. Nothing is written
/// then.
///
/// # Examples
///
/// ```
/// use tutti_buffers::convert;
///
/// let src = [0.5f32, -1.0, 2.0, f32::NAN];
/// let mut dst = [0i16; 4];
/// let clips = convert(&src, &mut dst)?;
/// assert_eq!(dst, [16384, -32768, 32767, 0]);
/// assert_eq!(clips, 1); // only the 2.0: -1.0 just fits, and NaN is silent
/// # Ok::<(), tutti_buffers::BufferError>(())
/// ```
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
