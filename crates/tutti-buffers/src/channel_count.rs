//! [`ChannelCount`] and the [`ChannelIndex`] of one channel.

use tutti_units::{Samples, Unit};

/// The most channels a speaker arrangement or an ambisonic format can have: 64.
///
/// It is room for 22.2 surround (24 channels), for the widest arrangement VST3 names, and for
/// seventh-order ambisonics, the highest order VST3 names. Constructors return an error past it
/// rather than drop channels. A [`ChannelCount`] itself may be larger.
///
/// # Examples
///
/// ```
/// use tutti_buffers::{MAX_CHANNELS, Speaker, SpeakerArrangement};
///
/// assert!(SpeakerArrangement::new([Speaker::Unassigned; MAX_CHANNELS]).is_ok());
/// assert!(SpeakerArrangement::new([Speaker::Unassigned; MAX_CHANNELS + 1]).is_err());
/// ```
pub const MAX_CHANNELS: usize = 64;

/// How many audio channels something has: 1 for mono, 2 for stereo, and so on.
///
/// It goes from 0 to `u16::MAX`. It does not say what the channels are, such as which one is front
/// left; that is a [`ChannelMap`](crate::ChannelMap).
///
/// # Examples
///
/// Constants for the common counts, and `From` for the rest:
///
/// ```
/// use tutti_buffers::ChannelCount;
///
/// let surround = ChannelCount::from(6);
/// assert_eq!(surround.count(), 6);
/// assert!(surround > ChannelCount::STEREO);
/// assert_eq!(format!("{:?}", ChannelCount::STEREO), "Stereo");
/// ```
///
/// Larger number types must be checked:
///
/// ```
/// # use tutti_buffers::ChannelCount;
/// assert_eq!(ChannelCount::try_from(6usize), Ok(ChannelCount::from(6)));
/// assert!(ChannelCount::try_from(65_538usize).is_err());
/// ```
///
/// # No default
///
/// No count is a neutral choice, so there is no `Default`:
///
/// ```compile_fail
/// # use tutti_buffers::ChannelCount;
/// let _ = ChannelCount::default();
/// ```
///
/// There are no constants for 5.1 or 7.1, because a name would suggest a speaker order.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct ChannelCount(u16);

/// Formats an empty, mono, stereo or quad count by name (`Stereo`) and any other count as its
/// number (`6 channels`).
impl core::fmt::Debug for ChannelCount {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self.0 {
            0 => f.write_str("Empty"),
            1 => f.write_str("Mono"),
            2 => f.write_str("Stereo"),
            4 => f.write_str("Quad"),
            n => write!(f, "{n} channels"),
        }
    }
}

impl ChannelCount {
    /// No channels. It is neither mono nor multi.
    pub const EMPTY: Self = Self(0);

    /// One channel.
    pub const MONO: Self = Self(1);

    /// Two channels.
    pub const STEREO: Self = Self(2);

    /// Four channels, as in quad speakers or first-order ambisonics.
    pub const QUAD: Self = Self(4);

    /// Returns the [`ChannelIndex`] of `channel`, or `None` if there is no such channel.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_buffers::ChannelCount;
    ///
    /// assert_eq!(ChannelCount::STEREO.index(1).map(|i| i.get()), Some(1));
    /// assert_eq!(ChannelCount::STEREO.index(2), None);
    /// ```
    #[must_use]
    pub fn index(self, channel: usize) -> Option<ChannelIndex> {
        ChannelIndex::new(channel).filter(|i| i.get() < usize::from(self.0))
    }

    /// Returns an iterator over every channel index, from 0 up.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_buffers::ChannelCount;
    ///
    /// let all: Vec<usize> = ChannelCount::STEREO.indices().map(|i| i.get()).collect();
    /// assert_eq!(all, [0, 1]);
    /// ```
    pub fn indices(self) -> impl DoubleEndedIterator<Item = ChannelIndex> + ExactSizeIterator {
        // `0..self.0` stops below `u16::MAX`, so each index is in `ChannelIndex`'s range.
        (0..self.0).map(|i| ChannelIndex(usize::from(i)))
    }

    /// Returns the number of channels.
    ///
    /// See [`ChannelCount`](Self#examples) for an example.
    #[must_use]
    pub const fn count(self) -> usize {
        self.0 as usize
    }

    /// Returns how many samples `frames` interleaved frames take: `frames × channels`.
    ///
    /// It stops at `usize::MAX` instead of overflowing, so a corrupt length fails later rather than
    /// wrapping to a short one.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_buffers::ChannelCount;
    /// use tutti_units::Samples;
    ///
    /// assert_eq!(ChannelCount::STEREO.interleaved_len(Samples::new(3)), 6);
    /// ```
    #[inline]
    #[must_use]
    pub const fn interleaved_len(self, frames: Samples) -> usize {
        frames.get().saturating_mul(self.0 as usize)
    }

    /// Returns how many whole frames a slice of `len` interleaved samples holds.
    ///
    /// A partial frame at the end is not counted. [`EMPTY`](Self::EMPTY) gives zero frames rather than
    /// dividing by zero.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_buffers::ChannelCount;
    /// use tutti_units::Samples;
    ///
    /// assert_eq!(ChannelCount::STEREO.from_interleaved_len(7), Samples::new(3));
    /// assert_eq!(ChannelCount::EMPTY.from_interleaved_len(7), Samples::ZERO);
    /// ```
    #[inline]
    #[must_use]
    pub const fn from_interleaved_len(self, len: usize) -> Samples {
        match self.0 {
            0 => Samples::ZERO,
            ch => Samples::new(len / ch as usize),
        }
    }

    /// Returns `true` for exactly one channel.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_buffers::ChannelCount;
    ///
    /// assert!(ChannelCount::MONO.is_mono() && !ChannelCount::EMPTY.is_mono());
    /// ```
    #[must_use]
    pub const fn is_mono(self) -> bool {
        self.0 == 1
    }

    /// Returns `true` for two or more channels.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_buffers::ChannelCount;
    ///
    /// assert!(ChannelCount::STEREO.is_multi() && !ChannelCount::EMPTY.is_multi());
    /// ```
    #[must_use]
    pub const fn is_multi(self) -> bool {
        self.0 > 1
    }

    /// Creates a count of `n` channels, using `u16::MAX` if `n` is larger.
    ///
    /// Prefer `TryFrom`, which returns an error instead.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_buffers::ChannelCount;
    ///
    /// assert_eq!(ChannelCount::clamped(2), ChannelCount::STEREO);
    /// assert_eq!(ChannelCount::clamped(100_000), ChannelCount::from(u16::MAX));
    /// ```
    #[must_use]
    pub fn clamped(n: usize) -> Self {
        Self(u16::try_from(n).unwrap_or(u16::MAX))
    }

    /// Creates a count of `n` channels. It is `From<u16>` for use in a `const`.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_buffers::ChannelCount;
    ///
    /// const SURROUND: ChannelCount = ChannelCount::from_count(6);
    /// assert_eq!(SURROUND.count(), 6);
    /// ```
    #[must_use]
    pub const fn from_count(n: u16) -> Self {
        Self(n)
    }
}

/// The error for a channel count above `u16::MAX`. It holds the number given.
///
/// # Examples
///
/// ```
/// use tutti_buffers::{ChannelCount, TryFromChannelCountError};
///
/// assert_eq!(ChannelCount::try_from(70_000u32), Err(TryFromChannelCountError(70_000)));
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("{0} channels do not fit a channel count (at most {max})", max = u16::MAX)]
pub struct TryFromChannelCountError(pub u64);

impl From<u16> for ChannelCount {
    fn from(n: u16) -> Self {
        Self::from_count(n)
    }
}

impl ChannelCount {
    /// A count of `n` channels, or [`TryFromChannelCountError`] above `u16::MAX`.
    fn from_wide(n: u64) -> Result<Self, TryFromChannelCountError> {
        u16::try_from(n)
            .map(Self::from_count)
            .map_err(|_| TryFromChannelCountError(n))
    }
}

/// Creates a count from a `u32`, such as a number another interface reports.
///
/// A number above `u16::MAX` is an error, not cut short.
impl TryFrom<u32> for ChannelCount {
    type Error = TryFromChannelCountError;

    fn try_from(n: u32) -> Result<Self, Self::Error> {
        Self::from_wide(u64::from(n))
    }
}

/// Returns the count as a `u16`.
///
/// # Examples
///
/// ```
/// use tutti_buffers::ChannelCount;
///
/// assert_eq!(u16::from(ChannelCount::STEREO), 2);
/// assert_eq!(u32::from(ChannelCount::from(u16::MAX)), 65_535);
/// ```
impl From<ChannelCount> for u16 {
    fn from(count: ChannelCount) -> u16 {
        count.0
    }
}

/// Returns the count as a `u32`, as CLAP and Audio Unit take it.
impl From<ChannelCount> for u32 {
    fn from(count: ChannelCount) -> u32 {
        u32::from(count.0)
    }
}

impl TryFrom<usize> for ChannelCount {
    type Error = TryFromChannelCountError;

    fn try_from(n: usize) -> Result<Self, Self::Error> {
        Self::from_wide(u64::try_from(n).unwrap_or(u64::MAX))
    }
}

/// The position of one channel, counted from 0 up to `65_534`.
///
/// Creating one does not say that the channel exists. [`ChannelCount::index`] checks that.
///
/// # Examples
///
/// ```
/// use tutti_buffers::ChannelIndex;
///
/// assert_eq!(ChannelIndex::new(1).map(ChannelIndex::get), Some(1));
/// assert_eq!(ChannelIndex::new(65_535), None);
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Unit)]
#[cfg_attr(feature = "serde", unit(Serde))]
#[unit(range(min = 0, max = 65_534))]
pub struct ChannelIndex(usize);

#[cfg(test)]
mod tests;
