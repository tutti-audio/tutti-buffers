//! [`ChannelMap`], what a signal's channels are, and the [`Origin`] of a map an edge reports.

use crate::sound_system::system_for;
use crate::{AmbisonicFormat, ChannelCount, SoundSystem, SpeakerArrangement};

/// What a signal's channels are: speaker feeds, an ambisonic encoding, or numbered channels
/// that feed nothing in particular.
///
/// *What* the channels are, as opposed to [`ChannelCount`]'s *how many*; the
/// [`channels`](Self::channels) is derived from any arm, so the map is total: every count has one.
/// The map is `Copy`, so a port description can hold one per bus.
///
/// # A count alone is not a placement
///
/// A [`ChannelCount`] says how many channels, and nothing about what they are: 4 is quad or
/// B-format, 6 is 5.1 or six interface inputs, 12 is 7.1.4 or twelve tracks. Only an edge
/// knows, so an edge states a map, or says it guessed with
/// [`default_for`](Self::default_for) and reports [`Origin::Guessed`].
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
/// let surround = ChannelMap::default_for(ChannelCount::from(6u16));
/// assert_eq!(surround, ChannelMap::from(SoundSystem::Surround51));
/// assert_eq!(surround.channels().count(), 6);
///
/// let wide = ChannelMap::default_for(ChannelCount::from(24u16));
/// assert_eq!(wide, ChannelMap::Discrete(ChannelCount::from(24u16)));
/// let ChannelMap::Speakers(arrangement) = surround else { unreachable!() };
/// assert_eq!(arrangement.as_slice()[2], Speaker::FrontCenter);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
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

    /// The channel count: the speaker count, `(order + 1)²`, or the discrete count.
    #[must_use]
    pub const fn channels(&self) -> ChannelCount {
        match self {
            Self::Speakers(s) => s.channels(),
            Self::Ambisonic(f) => f.channels(),
            Self::Discrete(count) => *count,
        }
    }

    /// What a bare count is taken to mean at an edge that cannot know (a device, a processor's
    /// outputs, a file whose container states a count and no placement): 1
    /// [`Mono`](SoundSystem::Mono), 2 [`Stereo`](SoundSystem::Stereo), 4
    /// [`Quad`](SoundSystem::Quad), 6 [`Surround51`](SoundSystem::Surround51), 8
    /// [`Surround71`](SoundSystem::Surround71), 12 [`Surround714`](SoundSystem::Surround714),
    /// and [`Discrete`](Self::Discrete) channels at any other count.
    ///
    /// The one count-to-map function: an edge that uses it reports [`Origin::Guessed`], and an
    /// edge that knows better states its own map instead. The quad is a guess a four-channel
    /// device or main output invites over B-format.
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
/// An edge that cannot know a map (a device, a container that states a count and no
/// placement) calls [`ChannelMap::default_for`] and says so with [`Guessed`](Self::Guessed);
/// an edge that read it from the format says [`Stated`](Self::Stated).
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
