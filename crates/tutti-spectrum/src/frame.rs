//! [`FrameIndex`] and [`FrameCount`]: which frame, and how many.

use tutti_units::{Samples, Unit};

/// The position of a frame in time order, counted from 0.
///
/// # Examples
///
/// ```
/// use tutti_spectrum::{FrameIndex, Series};
///
/// let loudness = [0.1f32, 0.9];
/// assert_eq!(Series::new(&loudness)[FrameIndex::new(1)], 0.9);
/// ```
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Unit)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(transparent))]
#[unit(Counted)]
pub struct FrameIndex(usize);

/// How many frames there are: a count, not a position.
///
/// # Examples
///
/// ```
/// use tutti_spectrum::{FrameCount, Series};
///
/// assert_eq!(Series::new(&[0.0f32; 3]).len(), FrameCount::new(3));
/// ```
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Unit)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(transparent))]
#[unit(Counted)]
pub struct FrameCount(usize);

impl FrameCount {
    /// Returns how many whole analysis frames fit in `len` samples.
    ///
    /// Each frame is `window` samples long and starts `hop` samples after the one before. The
    /// result is 0 if `len` is shorter than a window, or if `window` or `hop` is 0.
    ///
    /// # Examples
    ///
    /// One second at 48 kHz, in windows of 1024 samples every 512:
    ///
    /// ```
    /// use tutti_spectrum::FrameCount;
    /// use tutti_units::Samples;
    ///
    /// let frames = FrameCount::fitting(Samples::new(48_000), Samples::new(1024), Samples::new(512));
    /// assert_eq!(frames, FrameCount::new(92));
    /// ```
    ///
    /// Too short for even one:
    ///
    /// ```
    /// # use tutti_spectrum::FrameCount;
    /// # use tutti_units::Samples;
    /// let frames = FrameCount::fitting(Samples::new(100), Samples::new(1024), Samples::new(512));
    /// assert_eq!(frames, FrameCount::new(0));
    /// ```
    #[inline]
    #[must_use]
    pub fn fitting(len: Samples, window: Samples, hop: Samples) -> Self {
        if hop.is_zero() || window.is_zero() {
            return Self(0);
        }
        match len.checked_sub(window) {
            Some(spare) => Self(spare.get() / hop.get() + 1),
            None => Self(0),
        }
    }

    /// Returns an iterator over every frame position, in order.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_spectrum::{FrameCount, FrameIndex};
    ///
    /// let all: Vec<FrameIndex> = FrameCount::new(2).indices().collect();
    /// assert_eq!(all, [FrameIndex::new(0), FrameIndex::new(1)]);
    /// ```
    #[inline]
    pub fn indices(self) -> impl DoubleEndedIterator<Item = FrameIndex> + ExactSizeIterator {
        (0..self.0).map(FrameIndex)
    }
}

#[cfg(test)]
mod tests;
