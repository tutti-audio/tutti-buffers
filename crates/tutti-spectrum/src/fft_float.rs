//! [`FftFloat`]: the number types a Fourier transform runs in.

use tutti_units::Real;

mod sealed {
    /// The floats the transforms are planned for; no other type implements it.
    pub trait Sealed: rustfft::FftNum {}

    impl Sealed for f32 {}
    impl Sealed for f64 {}
}

/// `f32` or `f64`, as a bound for code that runs a Fourier transform.
///
/// It includes what the `rustfft` library asks of its number type, so your code need not name that
/// library. Only `f32` and `f64` implement it. It needs the `fft` feature.
///
/// # Examples
///
/// ```
/// use tutti_spectrum::FftFloat;
///
/// fn bytes<F: FftFloat>() -> usize {
///     size_of::<F>()
/// }
/// assert_eq!((bytes::<f32>(), bytes::<f64>()), (4, 8));
/// ```
pub trait FftFloat: Real + sealed::Sealed {}

impl FftFloat for f32 {}
impl FftFloat for f64 {}
