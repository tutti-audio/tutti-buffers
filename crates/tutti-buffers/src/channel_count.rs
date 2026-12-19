//! [`ChannelCount`] and the [`ChannelIndex`] of one channel within it.

use tutti_units::{Samples, Unit};

/// The most channels a [`SpeakerArrangement`](crate::SpeakerArrangement) or an
/// [`AmbisonicFormat`](crate::AmbisonicFormat) holds: sixty-four. That is room for 22.2
/// (twenty-four channels), the widest arrangement VST3 names (sixty-four), and exactly a
/// seventh-order ambisonic signal, the highest order VST3 names.
///
/// Constructors that would exceed it return an error rather than dropping channels. A
/// [`ChannelCount`] itself may be larger.
pub const MAX_CHANNELS: usize = 64;

/// The number of audio channels in a signal, port, bus, buffer or device, from none
/// ([`EMPTY`](Self::EMPTY)) to `u16::MAX`.
///
/// Read the number back with [`count`](Self::count). Counts compare by number, so `a > b` means
/// `a` has more channels than `b`.
///
/// It is a count, not a placement: six channels do not say which is front left or the
/// low-frequency effects channel. That is [`ChannelMap`](crate::ChannelMap)'s job. A *bus* is
/// one group of channels moving together, such as a plugin's main output, and has a count.
///
/// # Constructing one
///
/// Use a named constant if the count has a name ([`MONO`](Self::MONO),
/// [`STEREO`](Self::STEREO), [`QUAD`](Self::QUAD), [`EMPTY`](Self::EMPTY)), [`From`]/[`Into`]
/// from a `u16` otherwise, and [`TryFrom`] from a `u32` or `usize`, which returns
/// [`TryFromChannelCountError`] for a number above `u16::MAX`. 5.1 and 7.1 have no names,
/// because a name would suggest a speaker order that a count does not carry.
///
/// # No `Default`
///
/// No count is a neutral choice (stereo and `EMPTY` are both guesses), so there is no
/// `Default`, and a struct holding one names the count it means:
///
/// ```compile_fail
/// # use tutti_buffers::ChannelCount;
/// // A width is always chosen, never defaulted.
/// let _ = ChannelCount::default();
/// ```
///
/// # Examples
///
/// ```
/// use tutti_buffers::ChannelCount;
///
/// let surround = ChannelCount::from(6);
/// assert_eq!(surround.count(), 6);
/// assert_eq!(ChannelCount::try_from(6usize), Ok(surround));
/// assert!(ChannelCount::try_from(65_538usize).is_err());
/// assert!(surround > ChannelCount::STEREO);
/// assert!(ChannelCount::STEREO.is_multi());
/// assert!(!ChannelCount::EMPTY.is_mono() && !ChannelCount::EMPTY.is_multi());
/// assert_eq!(format!("{:?}", ChannelCount::try_from(2u32).unwrap()), "Stereo");
/// ```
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
    /// No channels at all — the empty bus.
    ///
    /// Neither mono nor multi: both predicates report `false`, which is what a
    /// caller branching on "is there a channel to read?" needs.
    pub const EMPTY: Self = Self(0);

    /// One channel.
    pub const MONO: Self = Self(1);

    /// Two channels.
    pub const STEREO: Self = Self(2);

    /// Four channels (quad / ambisonic B-format). Named because it's the one
    /// surround width common enough — and unambiguous enough (4 is 4, no
    /// placement question) — to earn a name.
    pub const QUAD: Self = Self(4);

    /// Returns `channel` as a [`ChannelIndex`], or `None` if `channel` is not less than
    /// [`count`](Self::count).
    #[must_use]
    pub fn index(self, channel: usize) -> Option<ChannelIndex> {
        ChannelIndex::new(channel).filter(|i| i.get() < usize::from(self.0))
    }

    /// Every channel index of this count, in order: `0..count`.
    pub fn indices(self) -> impl DoubleEndedIterator<Item = ChannelIndex> + ExactSizeIterator {
        // `0..self.0` stops below `u16::MAX`, so each index is in `ChannelIndex`'s range.
        (0..self.0).map(|i| ChannelIndex(usize::from(i)))
    }

    /// Returns the channel count this count describes.
    #[must_use]
    pub const fn count(self) -> usize {
        self.0 as usize
    }

    /// Returns how many samples `frames` frames occupy in an interleaved slice this many channels
    /// wide: `frames × channels`. Use it to size such a slice.
    ///
    /// The result is a plain `usize` because it indexes a slice. It saturates at `usize::MAX`
    /// rather than overflowing, so a corrupt count fails at the slice instead of wrapping to a
    /// short length.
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

    /// Returns how many **whole frames** a flat interleaved buffer of `len`
    /// samples holds at this count's width: `len / channels`, the inverse of
    /// [`interleaved_len`](Self::interleaved_len).
    ///
    /// A trailing partial frame is **not** counted: a short frame is not a
    /// frame, and writing one desynchronises the interleave for everything
    /// after it.
    ///
    /// A zero count holds no frames, so [`EMPTY`](Self::EMPTY) gives
    /// [`Samples::ZERO`] rather than a divide-by-zero panic. That is the answer
    /// a copy loop over an empty bus wants: nothing to move.
    #[inline]
    #[must_use]
    pub const fn from_interleaved_len(self, len: usize) -> Samples {
        match self.0 {
            0 => Samples::ZERO,
            ch => Samples::new(len / ch as usize),
        }
    }

    /// Returns whether this count carries exactly one channel.
    ///
    /// The canonical "is there a second channel to read?" test, for the very
    /// common processor shape that takes `left` and falls back to `left` for `right`
    /// when the input is mono. [`EMPTY`](Self::EMPTY) is not mono.
    #[must_use]
    pub const fn is_mono(self) -> bool {
        self.0 == 1
    }

    /// Returns whether this count carries two or more channels — the negation of
    /// [`is_mono`](Self::is_mono) for any non-empty count.
    ///
    /// [`EMPTY`](Self::EMPTY) is neither mono nor multi: it has no channels at
    /// all. Both predicates report `false` for it.
    #[must_use]
    pub const fn is_multi(self) -> bool {
        self.0 > 1
    }

    /// Returns a count of `n` channels, or of `u16::MAX` if `n` is larger. Prefer [`TryFrom`],
    /// which returns an error for a count that does not fit.
    #[must_use]
    pub fn clamped(n: usize) -> Self {
        Self(u16::try_from(n).unwrap_or(u16::MAX))
    }

    /// Returns a count of `n` channels. A `const` form of `From<u16>`.
    #[must_use]
    pub const fn from_count(n: u16) -> Self {
        Self(n)
    }
}

/// The error when a channel count is above `u16::MAX`; it holds the count that was given.
///
/// Zero is a valid count ([`ChannelCount::EMPTY`]), so it is not an error here.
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

/// Builds a count from a `u32` or `usize`, such as a length or a count another API reports.
/// A number above `u16::MAX` is an error, not truncated: 65 538 channels is not a stereo bus.
///
/// The other way is exact: a count converts to a `u16`, `u32` or (through
/// [`count`](ChannelCount::count)) `usize`, the widths a plugin or device interface takes.
impl TryFrom<u32> for ChannelCount {
    type Error = TryFromChannelCountError;

    fn try_from(n: u32) -> Result<Self, Self::Error> {
        Self::from_wide(u64::from(n))
    }
}

/// The count as the `u16` it is stored in.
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

/// The count as a `u32`, as CLAP and Audio Unit fields take it.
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

/// The position of one channel, from `0` to `65_534`: any channel of any [`ChannelCount`].
///
/// The type checks only that range. Whether a channel exists in a particular count is checked
/// by [`ChannelCount::index`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Unit)]
#[cfg_attr(feature = "serde", unit(Serde))]
#[unit(range(min = 0, max = 65_534))]
pub struct ChannelIndex(usize);

#[cfg(test)]
mod tests;
