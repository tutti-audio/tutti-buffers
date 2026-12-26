//! [`ChannelMap`], what a signal's channels are, and the [`Origin`] of a map.

use crate::sound_system::system_for;
use crate::{AmbisonicFormat, ChannelCount, SoundSystem, SpeakerArrangement};

/// What each channel of a signal is: a speaker, part of a surround recording, or just a number.
///
/// A [`ChannelCount`] alone cannot say. Four channels may be four speakers or an ambisonic signal
/// (a recording of sound from all directions). Six may be 5.1 surround or six microphone inputs.
///
/// # Which variant
///
/// - [`Speakers`](Self::Speakers): each channel plays on a speaker.
/// - [`Ambisonic`](Self::Ambisonic): the channels encode directions.
/// - [`Discrete`](Self::Discrete): the channels are only numbered, as on an audio interface.
///
/// # Examples
///
/// If all you have is a count, [`default_for`](Self::default_for) picks the usual meaning:
///
/// ```
/// use tutti_buffers::{ChannelCount, ChannelMap, SoundSystem};
///
/// let six = ChannelMap::default_for(ChannelCount::from(6));
/// assert_eq!(six, ChannelMap::from(SoundSystem::Surround51));
/// assert_eq!(six.channels().count(), 6);
///
/// let many = ChannelMap::default_for(ChannelCount::from(24));
/// assert_eq!(many, ChannelMap::Discrete(ChannelCount::from(24)));
/// ```
///
/// When you guess like this, record it as [`Origin::Guessed`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[expect(
    clippy::large_enum_variant,
    reason = "the speaker list is inline so a map is Copy and never allocates; a few hundred bytes copied on the control side"
)]
pub enum ChannelMap {
    /// One speaker per channel.
    Speakers(SpeakerArrangement),
    /// An ambisonic signal.
    Ambisonic(AmbisonicFormat),
    /// Numbered channels with no speakers, any number of them.
    Discrete(ChannelCount),
}

impl ChannelMap {
    /// No channels.
    pub const EMPTY: Self = Self::Discrete(ChannelCount::EMPTY);

    /// One channel, at the front centre.
    pub const MONO: Self = Self::Speakers(SpeakerArrangement::MONO);

    /// Front left and front right.
    pub const STEREO: Self = Self::Speakers(SpeakerArrangement::STEREO);

    /// Returns the number of channels.
    #[must_use]
    pub const fn channels(&self) -> ChannelCount {
        match self {
            Self::Speakers(s) => s.channels(),
            Self::Ambisonic(f) => f.channels(),
            Self::Discrete(count) => *count,
        }
    }

    /// Returns the usual map for a channel count, when nothing else is known.
    ///
    /// 1, 2, 4, 6, 8 and 12 channels become mono, stereo, quad, 5.1, 7.1 and 7.1.4. Other counts are
    /// [`Discrete`](Self::Discrete). Four is taken to be quad, not ambisonic.
    ///
    /// # Examples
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

/// Whether a channel map was read from a source or guessed from the channel count.
///
/// # Examples
///
/// ```
/// use tutti_buffers::{AudioBuf, ChannelCount, Origin};
/// use tutti_units::SampleRate;
///
/// let audio = AudioBuf::<f32>::new(ChannelCount::STEREO, SampleRate::HZ_48000);
/// assert_eq!(audio.origin(), Origin::Guessed);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Origin {
    /// The file, the device or the caller said what the channels are.
    Stated,
    /// The map comes from [`ChannelMap::default_for`].
    Guessed,
}

#[cfg(test)]
mod tests;
