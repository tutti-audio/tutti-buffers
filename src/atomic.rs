//! [`AtomicSamples`]: a run of samples copied through the atomic words of an [`AtomicSample`]
//! format.
//!
//! Memory another process writes while this one reads (a shared slab's samples)
//! is accessed only through these words, each sample whole and at one size on
//! both sides, so a copy that overlaps the peer's is no data race and yields,
//! per sample, a value one side stored. The copies are `Relaxed`: the ordering
//! that says which block the samples belong to is the caller's
//! (a sequence number beside the samples).
//!
//! ```
//! use tutti_buffers::{AtomicSamples, AtomicSample};
//!
//! let cells = [f32::atom(0.0), f32::atom(0.0)];
//! let samples = AtomicSamples::<f32>::new(&cells);
//! samples.store_from(&[0.5f32, -1.0]);
//! let mut back = [0.0f32; 2];
//! samples.load_into(&mut back);
//! assert_eq!(back, [0.5, -1.0]);
//! ```

use crate::{I24, Sample};
use core::fmt::Debug;
use core::sync::atomic::{AtomicU8, AtomicU16, AtomicU32, AtomicU64, Ordering};
use tutti_units::Samples;

mod sealed {
    /// Keeps [`AtomicSample`](super::AtomicSample) to the formats this crate maps
    /// to an atomic word.
    pub trait Sealed {}
}

/// A [`Sample`] format whose every value is one atomic word of its own width: the
/// width bound of a lock-free ring of samples and of a shared slab's sample copy
/// ([`AtomicSamples`]).
///
/// A run of samples is a run of such words, each loaded and stored whole and at
/// that width, so a slip in a protocol is a wrong sample, never undefined
/// behaviour, and two processes that name the same cell at the same width never
/// race.
///
/// Implemented for every [`Sample`] format (`i8`, `i16`, [`I24`], `i32`, the
/// offset-binary `u8`, `u16` and `u32`, `f32` and `f64`) and sealed.
pub trait AtomicSample: Sample + sealed::Sealed {
    /// The atomic word one sample occupies.
    type Atom: Debug + Send + Sync;

    /// A word holding `v`.
    fn atom(v: Self) -> Self::Atom;

    /// The sample the word holds, a `Relaxed` load.
    fn load(word: &Self::Atom) -> Self;

    /// Stores `v` in the word, a `Relaxed` store.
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
atomic_sample!(f64, AtomicU64, f64::to_bits, f64::from_bits);

/// A borrowed run of atomic words holding samples: a shared slab's samples, or a lock-free ring's
/// slots.
///
/// Each word is loaded or stored `Relaxed`: a sample is whole (one word, one width on both
/// sides), but a copy has no ordering with other memory and no atomicity across words, so a
/// reader that overlaps a writer may see a mix of two writes. The caller's protocol (a seqlock,
/// a generation) provides the ordering.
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
    /// The samples held in `words`.
    #[must_use]
    pub const fn new(words: &'a [T::Atom]) -> Self {
        Self(words)
    }

    /// The number of samples.
    #[must_use]
    pub const fn len(&self) -> Samples {
        Samples::new(self.0.len())
    }

    /// Whether there are no samples.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Copies the words into `dst`, one `Relaxed` load per sample: the first
    /// `dst.len()` or [`len`](Self::len), whichever is fewer, of them.
    #[inline]
    pub fn load_into(&self, dst: &mut [T]) {
        for (sample, word) in dst.iter_mut().zip(self.0) {
            *sample = T::load(word);
        }
    }

    /// Copies `src` into the words, one `Relaxed` store per sample: the first
    /// `src.len()` or [`len`](Self::len), whichever is fewer, of them.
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
    fn round_trips_bits<T: Float>(samples: &[T], same_bits: impl Fn(T, T) -> bool) {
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

    #[test]
    fn an_f64_run_round_trips_its_bits() {
        let nan = f64::from_bits(0x7ff8_0000_dead_beef);
        round_trips_bits(&[nan, -0.0f64, 1.5, f64::MIN_POSITIVE / 2.0], |a, b| {
            a.to_bits() == b.to_bits()
        });
    }
}
