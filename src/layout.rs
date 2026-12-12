//! [`ChannelLayout`], this crate's one answer to "mono, stereo, or how many?", and the
//! [`ChannelIndex`] of one channel within it.
//!
//! A newtype over the count rather than an enum of named widths, so there is
//! exactly one way to spell each width: two layouts of the same width are
//! always the same value, hash the same, and match the same arm. `from_count`
//! stays as the `const` primitive the `From` impls delegate to, because
//! `From::from` cannot be `const`. Every `u16` is a width, so there is no
//! `new` returning `Option`; a wider integer converts through a refusing
//! `TryFrom`.

use tutti_units::{Samples, Unit};

/// The most channels one bus, a main output or a speaker layout holds: sixteen,
/// which is a 7.1.4 bed with room to spare and a third-order ambisonic signal exactly.
///
/// A width past it is refused where it is stated, never truncated.
pub const MAX_CHANNELS: usize = 16;

/// How many audio channels a signal, port, bus, wave, or device carries.
///
/// The shared "mono vs stereo vs N" vocabulary, in
/// place of a private enum or a bare `channels: usize` per subsystem. Read the
/// count back with [`count`](Self::count).
///
/// It is a count, not a placement: a surround bus is a width of 6, with no
/// statement about which channel is front-left or LFE. That is
/// [`ChannelTopology`](crate::ChannelTopology)'s job. Foreign layout types that
/// carry placement (VST3 `SpeakerArrangement`, CLAP port tags) convert to this
/// at their crate boundary.
///
/// # Constructing one
///
/// A named constant if the width has a name ([`MONO`](Self::MONO),
/// [`STEREO`](Self::STEREO), [`QUAD`](Self::QUAD), [`EMPTY`](Self::EMPTY)),
/// [`From`]/[`Into`] from a `u8` or `u16` otherwise, and [`TryFrom`] from a
/// `u32` or `usize`, which refuses a count above `u16::MAX` with
/// [`TryFromChannelLayoutError`]. 5.1 and 7.1 get no names, because a name would
/// imply a speaker *order* this count-only type does not carry.
///
/// Ordering is by channel count, so `a > b` reads as "a is wider than b".
///
/// # No `Default`
///
/// Nothing about a width has a neutral value (stereo is a guess, and `EMPTY`
/// is a different guess), so a struct holding one names the width it means:
///
/// ```compile_fail
/// # use tutti_buffers::ChannelLayout;
/// // A width is always chosen, never defaulted.
/// let _ = ChannelLayout::default();
/// ```
///
/// # Examples
///
/// ```
/// use tutti_buffers::ChannelLayout;
///
/// let surround = ChannelLayout::from(6u16);
/// assert_eq!(surround.count(), 6);
/// assert_eq!(ChannelLayout::try_from(6usize), Ok(surround));
/// assert!(ChannelLayout::try_from(65_538usize).is_err());
/// assert!(surround > ChannelLayout::STEREO);
/// assert!(ChannelLayout::STEREO.is_multi());
/// assert!(!ChannelLayout::EMPTY.is_mono() && !ChannelLayout::EMPTY.is_multi());
/// assert_eq!(format!("{:?}", ChannelLayout::try_from(2u32).unwrap()), "Stereo");
/// ```
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct ChannelLayout(u16);

/// Names the common widths, so a diagnostic reads `Stereo` rather than
/// `ChannelLayout(2)`.
///
/// Hand-written rather than derived: the derive on a newtype prints the wrapper
/// and the number, and error messages depend on the name. "cannot record
/// Stereo into 6 channels" is the line an author has to act on.
impl core::fmt::Debug for ChannelLayout {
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

impl ChannelLayout {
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

    /// `channel` as an index into this layout, or `None` when the layout has no such channel
    /// (an index at or past [`count`](Self::count)): a channel is refused, never wrapped or
    /// truncated.
    #[must_use]
    pub fn index(self, channel: usize) -> Option<ChannelIndex> {
        ChannelIndex::new(channel).filter(|i| i.get() < usize::from(self.0))
    }

    /// Every channel index of this layout, in order: `0..count`.
    pub fn indices(self) -> impl DoubleEndedIterator<Item = ChannelIndex> + ExactSizeIterator {
        // `0..self.0` stops below `u16::MAX`, so each index is in `ChannelIndex`'s range.
        (0..self.0).map(|i| ChannelIndex(usize::from(i)))
    }

    /// Returns the channel count this layout describes.
    #[must_use]
    pub const fn count(self) -> usize {
        self.0 as usize
    }

    /// Returns how many **samples** `frames` occupy in a flat interleaved
    /// buffer this layout wide: `frames × channels`.
    ///
    /// The one sanctioned way from a frame count to a slice length.
    ///
    /// Returns a bare `usize` on purpose: the result indexes a `&[f32]`, and a
    /// slice has no other unit. It is the *only* place on the
    /// [`Read`](crate::Read) / [`Write`](crate::Write) edge
    /// where a count leaves [`Samples`], so a stride mistake has one site to live
    /// in rather than one per caller.
    ///
    /// Saturating, like `Samples`' `Mul` impl: an overflowing length can only come
    /// from a corrupt count, and slicing with `usize::MAX` panics at the slice
    /// rather than wrapping to a short, plausible-looking window.
    #[inline]
    #[must_use]
    pub const fn interleaved_len(self, frames: Samples) -> usize {
        frames.get().saturating_mul(self.0 as usize)
    }

    /// Returns how many **whole frames** a flat interleaved buffer of `len`
    /// samples holds at this layout's width: `len / channels`, the inverse of
    /// [`interleaved_len`](Self::interleaved_len).
    ///
    /// A trailing partial frame is **not** counted: a short frame is not a
    /// frame, and writing one desynchronises the interleave for everything
    /// after it.
    ///
    /// A zero-width layout holds no frames, so [`EMPTY`](Self::EMPTY) gives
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

    /// Returns whether this layout carries exactly one channel.
    ///
    /// The canonical "is there a second channel to read?" test, for the very
    /// common processor shape that takes `left` and falls back to `left` for `right`
    /// when the input is mono. [`EMPTY`](Self::EMPTY) is not mono.
    #[must_use]
    pub const fn is_mono(self) -> bool {
        self.0 == 1
    }

    /// Returns whether this layout carries two or more channels — the negation of
    /// [`is_mono`](Self::is_mono) for any non-empty layout.
    ///
    /// [`EMPTY`](Self::EMPTY) is neither mono nor multi: it has no channels at
    /// all. Both predicates report `false` for it.
    #[must_use]
    pub const fn is_multi(self) -> bool {
        self.0 > 1
    }

    /// Creates a layout from an unsigned count, saturating at `u16::MAX`.
    ///
    /// Named saturation, for a boundary where refusing is wrong and no error
    /// path exists: a count past `u16::MAX` is not a width, so it saturates
    /// (and any per-site cap then refuses it) instead of wrapping into a small
    /// width as `as u16` does. Everywhere else use [`TryFrom`].
    #[must_use]
    pub fn clamped(n: usize) -> Self {
        Self(u16::try_from(n).unwrap_or(u16::MAX))
    }

    /// Creates a layout from a channel count, in `const` context.
    ///
    /// **Prefer [`From`]/[`Into`] at call sites** — `ChannelLayout::from(n)` or
    /// `n.into()`. This exists because `From::from` cannot be `const`, so a
    /// `const` item or an associated constant has no other way to spell a width
    /// that isn't one of the named ones. The `From` impls delegate here.
    #[must_use]
    pub const fn from_count(n: u16) -> Self {
        Self(n)
    }
}

/// Why a [`ChannelLayout`] was not built from a count.
///
/// Zero is not among the reasons: [`ChannelLayout::EMPTY`] is a layout. A
/// caller that needs at least one channel refuses it with its own error.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum TryFromChannelLayoutError {
    /// The count is above `u16::MAX`. Carries the refused count.
    #[error("{0} channels do not fit a layout (at most {max})", max = u16::MAX)]
    TooWide(u64),
}

/// Build a layout from a width that cannot be too large: `u8` and `u16`.
impl From<u8> for ChannelLayout {
    fn from(n: u8) -> Self {
        Self::from_count(u16::from(n))
    }
}

impl From<u16> for ChannelLayout {
    fn from(n: u16) -> Self {
        Self::from_count(n)
    }
}

impl ChannelLayout {
    /// A layout of `n` channels, or [`TryFromChannelLayoutError::TooWide`] above `u16::MAX`.
    fn from_wide(n: u64) -> Result<Self, TryFromChannelLayoutError> {
        u16::try_from(n)
            .map(Self::from_count)
            .map_err(|_| TryFromChannelLayoutError::TooWide(n))
    }
}

/// Build a layout from a width an upstream API reports in a wider integer:
/// `u32` (CoreAudio's `mChannelsPerFrame`) and `usize` (`Vec::len`, VST3's bus
/// counts). A count above `u16::MAX` is refused rather than truncated, so a
/// plugin that reports 65 538 channels is an error, not a stereo bus.
///
/// There is deliberately **no reverse `From`**: `ChannelLayout -> u8` would
/// truncate above 255 channels. Read the width with
/// [`count`](ChannelLayout::count).
impl TryFrom<u32> for ChannelLayout {
    type Error = TryFromChannelLayoutError;

    fn try_from(n: u32) -> Result<Self, Self::Error> {
        Self::from_wide(u64::from(n))
    }
}

impl TryFrom<usize> for ChannelLayout {
    type Error = TryFromChannelLayoutError;

    fn try_from(n: usize) -> Result<Self, Self::Error> {
        Self::from_wide(u64::try_from(n).unwrap_or(u64::MAX))
    }
}

/// The index of one channel of a layout, `0..u16::MAX`: any channel a [`ChannelLayout`]
/// can have, the widest holding `u16::MAX` channels. The range is static; whether a
/// channel is in a given layout is the layout's check, [`ChannelLayout::index`]. A bus is
/// narrower ([`MAX_CHANNELS`]), and bus-limited code refuses a width past it where the
/// width is stated, not through this type.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Unit)]
#[unit(range(
    error = TryFromChannelIndexError,
    what = "a channel index below u16::MAX",
    valid = |raw| raw < u16::MAX as usize
))]
pub struct ChannelIndex(usize);

#[cfg(test)]
mod tests;
