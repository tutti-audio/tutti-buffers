//! [`ChannelMap`], what a signal's channels are, and the [`Origin`] of a map.

use crate::sound_system::system_for;
use crate::{AmbisonicFormat, ChannelCount, SoundSystem, SpeakerArrangement};

/// What a signal's channels are: speaker feeds, an ambisonic encoding, or numbered channels
/// that feed nothing in particular.
///
/// [`ChannelCount`] says how many channels there are; a map says what they are.
/// [`channels`](Self::channels) returns the count of any map.
///
/// # A count alone is not a placement
///
/// A [`ChannelCount`] says how many channels there are and nothing about what they carry: 4
/// could be quad or first-order ambisonics, 6 could be 5.1 or six interface inputs, 12 could be
/// 7.1.4 or twelve tracks. Only the code that reads the file or talks to the device can know.
/// It should build the right map if the format says, and otherwise use
/// [`default_for`](Self::default_for) and report the result as [`Origin::Guessed`].
///
/// [`Discrete`](Self::Discrete) is the one spelling of channels that are numbered and not
/// placed (a 16-input interface, a multitrack file), at any count, wider than a
/// [`SpeakerArrangement`] holds too.
///
/// # Examples
///
/// ```
/// use tutti_buffers::{ChannelCount, ChannelMap, SoundSystem, Speaker};
///
/// let surround = ChannelMap::default_for(ChannelCount::from(6));
/// assert_eq!(surround, ChannelMap::from(SoundSystem::Surround51));
/// assert_eq!(surround.channels().count(), 6);
///
/// let wide = ChannelMap::default_for(ChannelCount::from(24));
/// assert_eq!(wide, ChannelMap::Discrete(ChannelCount::from(24)));
/// let ChannelMap::Speakers(arrangement) = surround else { unreachable!() };
/// assert_eq!(arrangement.as_slice()[2], Speaker::FrontCenter);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[expect(
    clippy::large_enum_variant,
    reason = "the speaker list is inline so a map is Copy and never allocates; a few hundred bytes copied on the control side"
)]
pub enum ChannelMap {
    /// Speaker feeds, in channel order.
    Speakers(SpeakerArrangement),
    /// A spherical-harmonic encoding.
    Ambisonic(AmbisonicFormat),
    /// Numbered channels that feed no speaker, any count.
    Discrete(ChannelCount),
}

impl ChannelMap {
    /// No channels.
    pub const EMPTY: Self = Self::Discrete(ChannelCount::EMPTY);

    /// One channel at the front centre: a mono source.
    pub const MONO: Self = Self::Speakers(SpeakerArrangement::MONO);

    /// A stereo pair: front left, front right.
    pub const STEREO: Self = Self::Speakers(SpeakerArrangement::STEREO);

    /// The channel count: the speaker count, that of the ambisonic format, or the discrete count.
    #[must_use]
    pub const fn channels(&self) -> ChannelCount {
        match self {
            Self::Speakers(s) => s.channels(),
            Self::Ambisonic(f) => f.channels(),
            Self::Discrete(count) => *count,
        }
    }

    /// Returns the usual map for a bare channel count: 1 is
    /// [`Mono`](SoundSystem::Mono), 2 [`Stereo`](SoundSystem::Stereo), 4
    /// [`Quad`](SoundSystem::Quad), 6 [`Surround51`](SoundSystem::Surround51), 8
    /// [`Surround71`](SoundSystem::Surround71), 12 [`Surround714`](SoundSystem::Surround714),
    /// and any other count is [`Discrete`](Self::Discrete).
    ///
    /// Use it when a file or device gives a count and nothing else, and report the map as
    /// [`Origin::Guessed`]. Four channels map to quad, not first-order ambisonics.
    ///
    /// ```
    /// use tutti_buffers::{ChannelCount, ChannelMap};
    ///
    /// assert_eq!(ChannelMap::default_for(ChannelCount::STEREO), ChannelMap::STEREO);
    /// ```
    #[must_use]
    pub fn default_for(count: ChannelCount) -> Self {
        match system_for(count) {
            Some(system) => Self::from(system),
            None => Self::Discrete(count),
        }
    }
}

impl From<SpeakerArrangement> for ChannelMap {
    fn from(speakers: SpeakerArrangement) -> Self {
        Self::Speakers(speakers)
    }
}

impl From<AmbisonicFormat> for ChannelMap {
    fn from(format: AmbisonicFormat) -> Self {
        Self::Ambisonic(format)
    }
}

impl From<SoundSystem> for ChannelMap {
    fn from(system: SoundSystem) -> Self {
        Self::Speakers(system.arrangement())
    }
}

/// Where a reported [`ChannelMap`] came from.
///
/// A decoder or device that only knows a channel count builds its map with
/// [`ChannelMap::default_for`] and reports [`Guessed`](Self::Guessed). One that reads the
/// placement from the file or device reports [`Stated`](Self::Stated).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Origin {
    /// The format, the device or the caller stated it.
    Stated,
    /// A count became a map through [`ChannelMap::default_for`].
    Guessed,
}

#[cfg(test)]
mod tests;
