//! [`Speaker`] and [`SpeakerArrangement`].

use crate::{ChannelCount, ChannelIndex, MAX_CHANNELS};
use alloc::vec::Vec;

/// The loudspeaker that a channel plays on, such as front left.
///
/// A [`SpeakerArrangement`] lists one per channel. The variants are the positions that more than one
/// plugin or file format names.
///
/// # Examples
///
/// ```
/// use tutti_buffers::Speaker;
///
/// assert_eq!(Speaker::FrontLeft.mirror(), Some(Speaker::FrontRight));
/// assert!(Speaker::LowFrequency.is_lfe());
/// ```
///
/// # Unknown positions
///
/// Formats keep adding speakers. One with no variant here is [`Unknown`](Self::Unknown) with the
/// format's own number, so that its channel keeps its place. Dropping it would renumber the
/// channels after it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Speaker {
    /// Front left: channel 0 of stereo and surround.
    FrontLeft,
    /// Front right: channel 1 of stereo and surround.
    FrontRight,
    /// Front centre, where film speech usually plays.
    FrontCenter,
    /// The low-frequency effects channel, the ".1" of 5.1. It feeds a subwoofer.
    LowFrequency,
    /// Behind the listener, on the left.
    BackLeft,
    /// Behind the listener, on the right.
    BackRight,
    /// Between front left and front centre.
    FrontLeftOfCenter,
    /// Between front centre and front right.
    FrontRightOfCenter,
    /// Directly behind, as in 6.1.
    BackCenter,
    /// Level with the listener, on the left.
    SideLeft,
    /// Level with the listener, on the right.
    SideRight,
    /// Directly overhead.
    TopCenter,
    /// Overhead, front left, as in 7.1.4.
    TopFrontLeft,
    /// Overhead, front centre.
    TopFrontCenter,
    /// Overhead, front right.
    TopFrontRight,
    /// Overhead, rear left.
    TopBackLeft,
    /// Overhead, rear centre.
    TopBackCenter,
    /// Overhead, rear right.
    TopBackRight,
    /// Overhead, level with the listener, on the left.
    TopSideLeft,
    /// Overhead, level with the listener, on the right.
    TopSideRight,
    /// A second low-frequency effects channel, as in 10.2 and 22.2.
    LowFrequency2,
    /// Further to the side than front left, as in 9.1.6.
    FrontLeftWide,
    /// Further to the side than front right.
    FrontRightWide,
    /// A position with no variant here. The number is meaningful only to the format that gave it.
    Unknown(u16),
    /// A channel that plays on no speaker, such as one input of an audio interface.
    ///
    /// Unlike [`Unknown`](Self::Unknown), it is known to have no position. A *remix* (mixing to another
    /// speaker layout) copies it to the same channel and does not mix it into surround.
    Unassigned,
}

impl Speaker {
    /// Returns `true` for either low-frequency effects channel.
    ///
    /// These feed a subwoofer, so downmixing and panning code usually treats them apart.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_buffers::Speaker;
    ///
    /// assert!(Speaker::LowFrequency2.is_lfe());
    /// assert!(!Speaker::FrontCenter.is_lfe());
    /// ```
    #[must_use]
    pub const fn is_lfe(self) -> bool {
        matches!(self, Self::LowFrequency | Self::LowFrequency2)
    }

    /// Returns `true` for [`Unassigned`](Self::Unassigned).
    ///
    /// # Examples
    ///
    /// An unassigned channel and an unknown one differ:
    ///
    /// ```
    /// use tutti_buffers::Speaker;
    ///
    /// assert!(Speaker::Unassigned.is_unassigned());
    /// assert!(!Speaker::Unknown(40).is_unassigned());
    /// ```
    #[must_use]
    pub const fn is_unassigned(self) -> bool {
        matches!(self, Self::Unassigned)
    }

    /// Returns the "back" speaker for a "side" one, and the other way round.
    ///
    /// Formats disagree on what to call the surround pair; see [`SoundSystem::Quad`](crate::SoundSystem::Quad).
    /// Other speakers give `None`.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_buffers::Speaker;
    ///
    /// assert_eq!(Speaker::SideLeft.counterpart(), Some(Speaker::BackLeft));
    /// assert_eq!(Speaker::FrontLeft.counterpart(), None);
    /// ```
    #[must_use]
    pub const fn counterpart(self) -> Option<Self> {
        match self {
            Self::SideLeft => Some(Self::BackLeft),
            Self::SideRight => Some(Self::BackRight),
            Self::BackLeft => Some(Self::SideLeft),
            Self::BackRight => Some(Self::SideRight),
            _ => None,
        }
    }

    /// Returns `true` for a speaker on the listener's left.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_buffers::Speaker;
    ///
    /// assert!(Speaker::TopSideLeft.is_left() && !Speaker::FrontCenter.is_left());
    /// ```
    #[must_use]
    pub const fn is_left(self) -> bool {
        matches!(
            self,
            Self::FrontLeft
                | Self::BackLeft
                | Self::FrontLeftOfCenter
                | Self::SideLeft
                | Self::TopFrontLeft
                | Self::TopBackLeft
                | Self::TopSideLeft
                | Self::FrontLeftWide
        )
    }

    /// Returns `true` for a speaker on the listener's right.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_buffers::Speaker;
    ///
    /// assert!(Speaker::BackRight.is_right() && !Speaker::BackCenter.is_right());
    /// ```
    #[must_use]
    pub const fn is_right(self) -> bool {
        matches!(
            self,
            Self::FrontRight
                | Self::BackRight
                | Self::FrontRightOfCenter
                | Self::SideRight
                | Self::TopFrontRight
                | Self::TopBackRight
                | Self::TopSideRight
                | Self::FrontRightWide
        )
    }

    /// Returns the matching speaker on the other side of the listener.
    ///
    /// Returns `None` for centre speakers, the low-frequency channels, `Unknown` and `Unassigned`.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_buffers::Speaker;
    ///
    /// assert_eq!(Speaker::TopSideRight.mirror(), Some(Speaker::TopSideLeft));
    /// assert_eq!(Speaker::FrontCenter.mirror(), None);
    /// ```
    #[must_use]
    pub const fn mirror(self) -> Option<Self> {
        match self {
            Self::FrontLeft => Some(Self::FrontRight),
            Self::FrontRight => Some(Self::FrontLeft),
            Self::BackLeft => Some(Self::BackRight),
            Self::BackRight => Some(Self::BackLeft),
            Self::FrontLeftOfCenter => Some(Self::FrontRightOfCenter),
            Self::FrontRightOfCenter => Some(Self::FrontLeftOfCenter),
            Self::SideLeft => Some(Self::SideRight),
            Self::SideRight => Some(Self::SideLeft),
            Self::TopFrontLeft => Some(Self::TopFrontRight),
            Self::TopFrontRight => Some(Self::TopFrontLeft),
            Self::TopBackLeft => Some(Self::TopBackRight),
            Self::TopBackRight => Some(Self::TopBackLeft),
            Self::TopSideLeft => Some(Self::TopSideRight),
            Self::TopSideRight => Some(Self::TopSideLeft),
            Self::FrontLeftWide => Some(Self::FrontRightWide),
            Self::FrontRightWide => Some(Self::FrontLeftWide),
            Self::FrontCenter
            | Self::LowFrequency
            | Self::LowFrequency2
            | Self::BackCenter
            | Self::TopCenter
            | Self::TopFrontCenter
            | Self::TopBackCenter
            | Self::Unknown(_)
            | Self::Unassigned => None,
        }
    }
}

/// The error from [`SpeakerArrangement::new`].
///
/// # Examples
///
/// ```
/// use tutti_buffers::{Speaker, SpeakerArrangement, SpeakerArrangementError};
///
/// assert_eq!(
///     SpeakerArrangement::new([Speaker::FrontLeft, Speaker::FrontLeft]),
///     Err(SpeakerArrangementError::Duplicate(Speaker::FrontLeft)),
/// );
/// assert_eq!(
///     SpeakerArrangement::new([Speaker::Unassigned; 65]),
///     Err(SpeakerArrangementError::TooWide { width: 65 }),
/// );
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum SpeakerArrangementError {
    /// A named speaker is listed twice. Only `Unassigned` and `Unknown` may repeat.
    #[error("{0:?} feeds more than one channel")]
    Duplicate(Speaker),
    /// There are more than [`MAX_CHANNELS`] channels.
    #[error(
        "{width} channels is wider than an arrangement holds ({})",
        MAX_CHANNELS
    )]
    TooWide {
        /// The number of channels in the refused list.
        width: usize,
    },
}

/// The speaker of each channel, in channel order. VST3 uses the same name.
///
/// A named speaker appears at most once, and there are at most [`MAX_CHANNELS`] channels. For more
/// channels, or ones with no speakers, use [`ChannelMap::Discrete`](crate::ChannelMap::Discrete).
///
/// # Examples
///
/// ```
/// use tutti_buffers::{ChannelIndex, Speaker, SpeakerArrangement};
///
/// let stereo = SpeakerArrangement::new([Speaker::FrontLeft, Speaker::FrontRight]).unwrap();
/// assert_eq!(stereo.index_of(Speaker::FrontRight).map(ChannelIndex::get), Some(1));
/// assert_eq!(stereo.as_slice()[0], Speaker::FrontLeft);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(try_from = "Vec<Speaker>", into = "Vec<Speaker>")
)]
pub struct SpeakerArrangement {
    len: u8,
    list: [Speaker; MAX_CHANNELS],
}

impl SpeakerArrangement {
    /// No channels.
    pub const EMPTY: Self = Self {
        len: 0,
        list: [Speaker::Unassigned; MAX_CHANNELS],
    };

    /// One channel, at the front centre.
    pub const MONO: Self = {
        let mut list = [Speaker::Unassigned; MAX_CHANNELS];
        list[0] = Speaker::FrontCenter;
        Self { len: 1, list }
    };

    /// Front left and front right.
    pub const STEREO: Self = {
        let mut list = [Speaker::Unassigned; MAX_CHANNELS];
        list[0] = Speaker::FrontLeft;
        list[1] = Speaker::FrontRight;
        Self { len: 2, list }
    };

    /// Creates an arrangement from speakers in channel order.
    ///
    /// # Errors
    ///
    /// - [`SpeakerArrangementError::Duplicate`] if a named speaker is listed twice.
    /// - [`SpeakerArrangementError::TooWide`] for more than [`MAX_CHANNELS`] speakers.
    ///
    /// # Examples
    ///
    /// One speaker cannot be two channels:
    ///
    /// ```
    /// use tutti_buffers::{Speaker, SpeakerArrangement, SpeakerArrangementError};
    ///
    /// assert!(SpeakerArrangement::new([Speaker::FrontLeft, Speaker::FrontRight]).is_ok());
    /// assert_eq!(
    ///     SpeakerArrangement::new([Speaker::FrontLeft, Speaker::FrontLeft]),
    ///     Err(SpeakerArrangementError::Duplicate(Speaker::FrontLeft))
    /// );
    /// ```
    pub fn new(list: impl IntoIterator<Item = Speaker>) -> Result<Self, SpeakerArrangementError> {
        let mut out = Self::EMPTY;
        let mut list = list.into_iter();
        while let Some(speaker) = list.next() {
            if out.is_full() {
                return Err(SpeakerArrangementError::TooWide {
                    width: MAX_CHANNELS + 1 + list.count(),
                });
            }
            if !matches!(speaker, Speaker::Unassigned | Speaker::Unknown(_))
                && out.as_slice().contains(&speaker)
            {
                return Err(SpeakerArrangementError::Duplicate(speaker));
            }
            out.push(speaker);
        }
        Ok(out)
    }

    /// Creates an arrangement from a list that a file or plugin reports, accepting repeats.
    ///
    /// A speaker's second and later uses become [`Speaker::Unassigned`], so other channels keep their
    /// places. Returns `None` for more than [`MAX_CHANNELS`] speakers.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_buffers::{Speaker, SpeakerArrangement};
    ///
    /// let odd = SpeakerArrangement::from_format([Speaker::FrontLeft, Speaker::FrontLeft]).unwrap();
    /// assert_eq!(odd.as_slice(), [Speaker::FrontLeft, Speaker::Unassigned]);
    /// ```
    #[must_use]
    pub fn from_format(list: impl IntoIterator<Item = Speaker>) -> Option<Self> {
        let mut out = Self::EMPTY;
        for speaker in list {
            if out.is_full() {
                return None;
            }
            let repeated = !matches!(speaker, Speaker::Unassigned | Speaker::Unknown(_))
                && out.as_slice().contains(&speaker);
            out.push(if repeated {
                Speaker::Unassigned
            } else {
                speaker
            });
        }
        Some(out)
    }

    const fn is_full(&self) -> bool {
        self.len as usize == MAX_CHANNELS
    }

    // The caller has checked there is room.
    fn push(&mut self, speaker: Speaker) {
        self.list[usize::from(self.len)] = speaker;
        self.len += 1;
    }

    /// Returns the speakers, one per channel.
    #[must_use]
    pub fn as_slice(&self) -> &[Speaker] {
        &self.list[..usize::from(self.len)]
    }

    /// Every channel index, in order.
    fn indices(&self) -> impl Iterator<Item = ChannelIndex> + use<> {
        ChannelCount::from_count(u16::from(self.len)).indices()
    }

    /// Returns the number of channels.
    #[must_use]
    pub const fn channels(&self) -> ChannelCount {
        ChannelCount::from_count(self.len as u16)
    }

    /// Returns the channel that plays on `speaker`, or `None` if none does.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_buffers::{Speaker, SpeakerArrangement};
    ///
    /// let stereo = SpeakerArrangement::STEREO;
    /// assert_eq!(stereo.index_of(Speaker::FrontRight).map(|i| i.get()), Some(1));
    /// assert_eq!(stereo.index_of(Speaker::FrontCenter), None);
    /// ```
    #[must_use]
    pub fn index_of(&self, speaker: Speaker) -> Option<ChannelIndex> {
        self.indices().find(|i| self.as_slice()[i.get()] == speaker)
    }

    /// Returns the channel of the ".1" ([`Speaker::LowFrequency`]), or `None`.
    ///
    /// For a second one, ask [`index_of`](Self::index_of) for [`Speaker::LowFrequency2`].
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_buffers::{ChannelIndex, SoundSystem};
    ///
    /// let lfe = SoundSystem::Surround51.arrangement().lfe_index();
    /// assert_eq!(lfe.map(ChannelIndex::get), Some(3));
    /// ```
    #[must_use]
    pub fn lfe_index(&self) -> Option<ChannelIndex> {
        self.index_of(Speaker::LowFrequency)
    }

    /// Returns `true` if no channel is [`Unknown`](Speaker::Unknown).
    ///
    /// Check this before routing by speaker. [`Unassigned`](Speaker::Unassigned) counts as known.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_buffers::{Speaker, SpeakerArrangement};
    ///
    /// let odd = SpeakerArrangement::new([Speaker::Unknown(40)]).unwrap();
    /// assert!(!odd.is_fully_named());
    /// ```
    #[must_use]
    pub fn is_fully_named(&self) -> bool {
        !self
            .as_slice()
            .iter()
            .any(|p| matches!(p, Speaker::Unknown(_)))
    }

    /// Returns `true` if there are channels and every one is [`Unassigned`](Speaker::Unassigned).
    ///
    /// # Examples
    ///
    /// An empty arrangement is not unassigned:
    ///
    /// ```
    /// use tutti_buffers::{Speaker, SpeakerArrangement};
    ///
    /// assert!(SpeakerArrangement::new([Speaker::Unassigned; 2]).unwrap().is_unassigned());
    /// assert!(!SpeakerArrangement::EMPTY.is_unassigned());
    /// ```
    #[must_use]
    pub fn is_unassigned(&self) -> bool {
        self.len > 0 && self.as_slice().iter().all(|p| p.is_unassigned())
    }
}

impl TryFrom<Vec<Speaker>> for SpeakerArrangement {
    type Error = SpeakerArrangementError;

    fn try_from(list: Vec<Speaker>) -> Result<Self, SpeakerArrangementError> {
        Self::new(list)
    }
}

impl From<SpeakerArrangement> for Vec<Speaker> {
    fn from(speakers: SpeakerArrangement) -> Self {
        speakers.as_slice().to_vec()
    }
}

#[cfg(test)]
mod tests;
