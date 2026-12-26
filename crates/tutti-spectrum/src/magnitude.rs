//! The magnitude and the phase of a bin.

use num_complex::Complex;
use tutti_units::{Radians, Real};

/// Returns how strong a bin is: the length of the complex number, `hypot(re, im)`.
///
/// The result is an `f64` for either input size. It is computed without overflow by the pure-Rust
/// `libm`, so it does not depend on the platform.
///
/// # Examples
///
/// ```
/// use tutti_spectrum::{Complex, magnitude};
///
/// assert_eq!(magnitude(Complex::new(3.0f32, 4.0)), 5.0);
/// ```
///
/// A whole frame of them:
///
/// ```
/// # use tutti_spectrum::{Complex, magnitude};
/// let frame = [Complex::new(0.0f32, 2.0), Complex::new(-1.0, 0.0)];
/// let strength: Vec<f64> = frame.iter().map(|&bin| magnitude(bin)).collect();
/// assert_eq!(strength, [2.0, 1.0]);
/// ```
#[inline]
#[must_use]
pub fn magnitude<F: Real>(bin: Complex<F>) -> f64 {
    libm::hypot(bin.re.into(), bin.im.into())
}

/// Returns the angle of a bin, `atan2(im, re)`, in radians from `-pi` to `pi`.
///
/// A bin of `+0 + 0i` has phase 0.
///
/// # Examples
///
/// ```
/// use tutti_spectrum::{Complex, phase};
///
/// assert_eq!(phase(Complex::new(0.0f64, 1.0)).get(), core::f64::consts::FRAC_PI_2);
/// assert_eq!(phase(Complex::new(0.0f64, 0.0)).get(), 0.0);
/// ```
#[inline]
#[must_use]
pub fn phase<F: Real>(bin: Complex<F>) -> Radians {
    Radians::new(libm::atan2(bin.im.into(), bin.re.into()))
}

#[cfg(test)]
mod tests;
