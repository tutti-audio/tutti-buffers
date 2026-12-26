//! [`AtomicSamples`] and [`AtomicSample`]: samples shared between threads.

use crate::{I24, Sample};
use core::fmt::Debug;
#[cfg(target_has_atomic = "64")]
use core::sync::atomic::AtomicU64;
use core::sync::atomic::{AtomicU8, AtomicU16, AtomicU32, Ordering};
use tutti_units::Samples;

mod sealed {
    /// Keeps [`AtomicSample`](super::AtomicSample) to the formats this crate maps
    /// to an atomic word.
    pub trait Sealed {}
}

/// A sample type that two threads can read and write at the same time.
///
/// Each value is kept in one atomic integer of the same size. [`AtomicSamples`] copies slices of
/// them. A mistake in how the threads take turns gives a wrong sample, never undefined behaviour.
///
/// # Examples
///
/// ```
/// use tutti_buffers::AtomicSample;
///
/// let cell = i16::atom(0);
/// i16::store(&cell, 7);
/// assert_eq!(i16::load(&cell), 7);
/// ```
///
/// # Which types
///
/// The trait is sealed. Every [`Sample`] type implements it on every target, except `f64`. That one
/// needs 64-bit atomics (`cfg(target_has_atomic = "64")`), as `AtomicU64` does.
///
/// [`Float`](crate::Float) does not require it. Code that shares floats names both:
/// `F: Float + AtomicSample`.
pub trait AtomicSample: Sample + sealed::Sealed {
    /// The atomic integer that holds one sample.
    type Atom: Debug + Send + Sync;

    /// Creates a cell holding `v`.
    fn atom(v: Self) -> Self::Atom;

    /// Reads the cell with a `Relaxed` load.
    fn load(word: &Self::Atom) -> Self;

    /// Writes `v` to the cell with a `Relaxed` store.
    fn store(word: &Self::Atom, v: Self);
}

macro_rules! atomic_sample {
    ($t:ty, $atom:ident, $to:expr, $from:expr) => {
        impl sealed::Sealed for $t {}

        impl AtomicSample for $t {
            type Atom = $atom;
            #[inline]
            fn atom(v: Self) -> $atom {
                $atom::new($to(v))
            }
            #[inline]
            fn load(word: &$atom) -> Self {
                $from(word.load(Ordering::Relaxed))
            }
            #[inline]
            fn store(word: &$atom, v: Self) {
                word.store($to(v), Ordering::Relaxed);
            }
        }
    };
}

atomic_sample!(i8, AtomicU8, |v: i8| v as u8, |r: u8| r as i8);
atomic_sample!(i16, AtomicU16, |v: i16| v as u16, |r: u16| r as i16);
atomic_sample!(i32, AtomicU32, |v: i32| v as u32, |r: u32| r as i32);
atomic_sample!(u8, AtomicU8, |v: u8| v, |r: u8| r);
atomic_sample!(u16, AtomicU16, |v: u16| v, |r: u16| r);
atomic_sample!(u32, AtomicU32, |v: u32| v, |r: u32| r);
// A word only ever holds a value stored from a valid `I24` (or the initial
// silence), so the range check cannot fail on a load.
atomic_sample!(I24, AtomicU32, |v: I24| v.get() as u32, |r: u32| {
    I24::new(r as i32).expect("a slot holds only values stored from an I24")
});
atomic_sample!(f32, AtomicU32, f32::to_bits, f32::from_bits);
#[cfg(target_has_atomic = "64")]
atomic_sample!(f64, AtomicU64, f64::to_bits, f64::from_bits);

// Every format whose atom is at most 32 bits wide has one on every target.
const _: () = {
    const fn shared<T: AtomicSample>() {}
    shared::<i8>();
    shared::<i16>();
    shared::<I24>();
    shared::<i32>();
    shared::<u8>();
    shared::<u16>();
    shared::<u32>();
    shared::<f32>();
};

/// A slice of samples that another thread or process may change while you use it.
///
/// Each sample is read or written whole. So a copy that overlaps a write gets each sample either
/// old or new, never half of each.
///
/// # Examples
///
/// ```
/// use tutti_buffers::{AtomicSample, AtomicSamples};
///
/// let cells = [f32::atom(0.0), f32::atom(0.0)];
/// let samples = AtomicSamples::<f32>::new(&cells);
/// samples.store_from(&[0.5f32, -1.0]);
/// let mut back = [0.0f32; 2];
/// samples.load_into(&mut back);
/// assert_eq!(back, [0.5, -1.0]);
/// ```
///
/// # Ordering
///
/// A copy of the whole slice is not atomic. Every access is
/// [`Relaxed`](core::sync::atomic::Ordering::Relaxed), so it orders no other memory.
///
/// A reader that overlaps a writer may see parts of two writes. To know which block you read, keep
/// a sequence number beside the samples; that protocol provides the ordering. Both sides must use
/// the same cells with the same sample type.
pub struct AtomicSamples<'a, T: AtomicSample>(&'a [T::Atom]);

impl<T: AtomicSample> Clone for AtomicSamples<'_, T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T: AtomicSample> Copy for AtomicSamples<'_, T> {}

impl<T: AtomicSample> Debug for AtomicSamples<'_, T> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_tuple("AtomicSamples").field(&self.0).finish()
    }
}

impl<'a, T: AtomicSample> AtomicSamples<'a, T> {
    /// Views a slice of atomic cells as samples.
    ///
    /// See [`AtomicSamples`](Self#examples) for an example.
    #[must_use]
    pub const fn new(words: &'a [T::Atom]) -> Self {
        Self(words)
    }

    /// Returns the number of samples.
    #[must_use]
    pub const fn len(&self) -> Samples {
        Samples::new(self.0.len())
    }

    /// Returns `true` if there are no samples.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Copies the samples into `dst`.
    ///
    /// It copies as many as the shorter of the two holds. The rest of `dst` is left as it was.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_buffers::{AtomicSample, AtomicSamples};
    ///
    /// let cells = [i16::atom(3)];
    /// let mut dst = [9i16; 2];
    /// AtomicSamples::<i16>::new(&cells).load_into(&mut dst);
    /// assert_eq!(dst, [3, 9]);
    /// ```
    #[inline]
    pub fn load_into(&self, dst: &mut [T]) {
        for (sample, word) in dst.iter_mut().zip(self.0) {
            *sample = T::load(word);
        }
    }

    /// Copies `src` into the samples.
    ///
    /// It copies as many as the shorter of the two holds. The other samples are left as they were.
    ///
    /// # Examples
    ///
    /// A shorter source leaves the rest:
    ///
    /// ```
    /// use tutti_buffers::{AtomicSample, AtomicSamples};
    ///
    /// let cells = [i16::atom(1), i16::atom(2)];
    /// let shared = AtomicSamples::<i16>::new(&cells);
    /// shared.store_from(&[9]);
    /// assert_eq!((i16::load(&cells[0]), i16::load(&cells[1])), (9, 2));
    /// ```
    #[inline]
    pub fn store_from(&self, src: &[T]) {
        for (word, sample) in self.0.iter().zip(src) {
            T::store(word, *sample);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Float;

    /// A store then a load returns the very bits, a NaN payload and a negative
    /// zero included, at either width.
    fn round_trips_bits<T: Float + AtomicSample>(samples: &[T], same_bits: impl Fn(T, T) -> bool) {
        let cells: Vec<T::Atom> = samples.iter().map(|_| T::atom(T::default())).collect();
        let words = AtomicSamples::<T>::new(&cells);
        words.store_from(samples);
        let mut back = vec![T::default(); samples.len()];
        words.load_into(&mut back);
        for (a, b) in samples.iter().zip(&back) {
            assert!(same_bits(*a, *b), "a sample changed bits");
        }
    }

    /// A store then a load returns every value of an integer format, its
    /// extremes and its silence included.
    fn round_trips<T: AtomicSample + PartialEq + Debug>(samples: &[T]) {
        let cells: Vec<T::Atom> = samples.iter().map(|_| T::atom(T::SILENCE)).collect();
        let words = AtomicSamples::<T>::new(&cells);
        words.store_from(samples);
        let mut back = vec![T::SILENCE; samples.len()];
        words.load_into(&mut back);
        assert_eq!(back, samples);
    }

    #[test]
    fn every_integer_format_round_trips_its_extremes_and_silence() {
        round_trips(&[i8::MIN, -1, i8::SILENCE, i8::MAX]);
        round_trips(&[i16::MIN, -1, i16::SILENCE, i16::MAX]);
        round_trips(&[I24::MIN, I24::SILENCE, I24::MAX]);
        round_trips(&[i32::MIN, -1, i32::SILENCE, i32::MAX]);
        round_trips(&[u8::MIN, u8::SILENCE, u8::MAX]);
        round_trips(&[u16::MIN, u16::SILENCE, u16::MAX]);
        round_trips(&[u32::MIN, u32::SILENCE, u32::MAX]);
    }

    #[test]
    fn an_f32_run_round_trips_its_bits() {
        let nan = f32::from_bits(0x7fc0_1234);
        round_trips_bits(&[nan, -0.0f32, 1.5, f32::MIN_POSITIVE / 2.0], |a, b| {
            a.to_bits() == b.to_bits()
        });
    }

    #[cfg(target_has_atomic = "64")]
    #[test]
    fn an_f64_run_round_trips_its_bits() {
        let nan = f64::from_bits(0x7ff8_0000_dead_beef);
        round_trips_bits(&[nan, -0.0f64, 1.5, f64::MIN_POSITIVE / 2.0], |a, b| {
            a.to_bits() == b.to_bits()
        });
    }
}
