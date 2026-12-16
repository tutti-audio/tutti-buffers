//! [`FftFloat`]: the float a transform runs in.

use tutti_units::Real;

mod sealed {
    /// The floats the transforms are planned for; no other type implements it.
    pub trait Sealed: rustfft::FftNum {}

    impl Sealed for f32 {}
    impl Sealed for f64 {}
}

/// The float width of a transform: `f32` or `f64`, the two [`Real`]s the FFT is planned for. It
/// implies the bound the FFT library puts on its number type.
///
/// A generic type that transforms is bounded by this one trait, so a crate that holds one in a
/// node generic over the graph's float names `F: FftFloat` and nothing of the FFT library. It is
/// sealed: it is implemented for `f32` and `f64` and for nothing else. It is available with the
/// `fft` feature.
///
/// # Examples
///
/// ```
/// use tutti_spectrum::FftFloat;
///
/// // A function over any transform float, with no FFT library named.
/// fn bytes<F: FftFloat>() -> usize {
///     size_of::<F>()
/// }
/// assert_eq!((bytes::<f32>(), bytes::<f64>()), (4, 8));
/// ```
pub trait FftFloat: Real + sealed::Sealed {}

impl FftFloat for f32 {}
impl FftFloat for f64 {}
