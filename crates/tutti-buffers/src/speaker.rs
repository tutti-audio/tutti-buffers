//! [`Speaker`] and [`SpeakerArrangement`].

use crate::{ChannelCount, ChannelIndex, MAX_CHANNELS};
use alloc::vec::Vec;

/// The loudspeaker position that one channel of a bus feeds.
///
/// A *bus* is a group of channels that move together, such as a plugin's main output; a
/// [`SpeakerArrangement`] lists one speaker per channel. The variants are the positions that
/// more than one plugin or file format names.
///
/// # Unknown positions
///
/// Formats keep adding speaker positions. A position this enum has no variant for is carried as
/// [`Unknown`](Self::Unknown) with the format's own value, so the channel keeps its place in an
/// arrangement. Dropping it would renumber the channels after it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Speaker {
    /// Front left — channel 0 of any stereo or surround arrangement.
    FrontLeft,
    /// Front right — channel 1 of any stereo or surround arrangement.
    FrontRight,
    /// Front centre, the dialogue channel of a film mix.
    FrontCenter,
    /// The `.1` — a band-limited effects channel, not a placed speaker.
    LowFrequency,
    /// Rear left, behind the listener.
    BackLeft,
    /// Rear right, behind the listener.
    BackRight,
    /// Front left-of-centre, between `FrontLeft` and `FrontCenter`.
    FrontLeftOfCenter,
    /// Front right-of-centre, between `FrontCenter` and `FrontRight`.
    FrontRightOfCenter,
    /// Rear centre — the single rear surround speaker of a 6.1 arrangement.
    BackCenter,
    /// Side left, level with the listener rather than behind.
    SideLeft,
    /// Side right, level with the listener rather than behind.
    SideRight,
    /// Overhead centre, directly above the listener.
    TopCenter,
    /// Overhead front left — the height layer of a 7.1.4 or similar arrangement.
    TopFrontLeft,
    /// Overhead front centre.
    TopFrontCenter,
    /// Overhead front right.
    TopFrontRight,
    /// Overhead rear left.
    TopBackLeft,
    /// Overhead rear centre.
    TopBackCenter,
    /// Overhead rear right.
    TopBackRight,
    /// Overhead side left, level with the listener in plan.
    TopSideLeft,
    /// Overhead side right, level with the listener in plan.
    TopSideRight,
    /// A second low-frequency effects channel, as in 10.2 and 22.2: the `.2`. Like
    /// [`LowFrequency`](Self::LowFrequency), a subwoofer feed rather than a placed speaker.
    LowFrequency2,
    /// Front left wide, outside [`FrontLeft`](Self::FrontLeft) toward the side, as in 7.1.4 wide
    /// and 9.1.6 layouts.
    FrontLeftWide,
    /// Front right wide, outside [`FrontRight`](Self::FrontRight) toward the side.
    FrontRightWide,
    /// A position this enum has no variant for. The payload is the format's own value for
    /// it, meaningful only to the format that produced it.
    Unknown(u16),
    /// A channel that feeds no speaker: one input of an audio interface, one track of a
    /// multitrack file, an effect's numbered output. Unlike [`Unknown`](Self::Unknown), it is
    /// known to have no position. A remix copies it to the same channel index and does not pass
    /// it through a surround matrix.
    Unassigned,
}

impl Speaker {
    /// Returns whether this is a low-frequency effects channel: the ".1" of 5.1
    /// ([`LowFrequency`](Self::LowFrequency)) or the second of 10.2
    /// ([`LowFrequency2`](Self::LowFrequency2)).
    ///
    /// It is a subwoofer feed, not a placed speaker, so downmix and panning code usually treats
    /// it separately.
    #[must_use]
    pub const fn is_lfe(self) -> bool {
        matches!(self, Self::LowFrequency | Self::LowFrequency2)
    }

    /// Returns whether this channel is deliberately speaker-less
    /// ([`Unassigned`](Self::Unassigned)).
    #[must_use]
    pub const fn is_unassigned(self) -> bool {
        matches!(self, Self::Unassigned)
    }

    /// Returns the speaker that stands in for this one in the other surround convention:
    /// [`BackLeft`](Self::BackLeft) for [`SideLeft`](Self::SideLeft) and so on, both ways.
    /// Returns `None` for every other speaker.
    ///
    /// Formats disagree on whether a surround pair is "side" or "back" (see
    /// [`SoundSystem::Quad`](crate::SoundSystem::Quad)).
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

    /// Returns whether this speaker is on the listener's left: one of the eight
    /// left speakers a [`mirror`](Self::mirror) pairs with a right one.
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

    /// Returns whether this speaker is on the listener's right: the
    /// [`mirror`](Self::mirror) of a left one.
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

    /// Returns the speaker at the mirror image of this one across the
    /// listener's median plane: its left/right partner at the same depth and
    /// height (`FrontLeft` for `FrontRight`, `TopSideRight` for `TopSideLeft`).
    ///
    /// `None` for a speaker on the median plane (the centres and
    /// [`TopCenter`](Self::TopCenter)), for the two LFEs, which are not placed, and
    /// for [`Unknown`](Self::Unknown) and [`Unassigned`](Self::Unassigned).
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

/// The error from [`SpeakerArrangement::new`]: the speaker list repeats a named speaker or has
/// more than [`MAX_CHANNELS`] entries.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum SpeakerArrangementError {
    /// A named speaker appears more than once. [`Speaker::Unassigned`] and
    /// each distinct [`Speaker::Unknown`] may repeat; any other speaker feeds
    /// one channel.
    #[error("{0:?} feeds more than one channel")]
    Duplicate(Speaker),
    /// The list is wider than an arrangement holds, [`MAX_CHANNELS`].
    #[error(
        "{width} channels is wider than an arrangement holds ({})",
        MAX_CHANNELS
    )]
    TooWide {
        /// How many channels the refused list has.
        width: usize,
    },
}

/// The speaker each channel of a bus feeds, in channel order, with no named speaker used twice
/// and at most [`MAX_CHANNELS`] channels. The name is VST3's.
///
/// `as_slice()[i]` is the speaker of channel `i`, and the channel count is the slice length.
/// [`Speaker::Unassigned`] and each distinct [`Speaker::Unknown`] may repeat. For channels that
/// feed no speaker, or more than [`MAX_CHANNELS`] of them, use
/// [`ChannelMap::Discrete`](crate::ChannelMap::Discrete).
///
/// ```
/// use tutti_buffers::{ChannelIndex, Speaker, SpeakerArrangement, SpeakerArrangementError};
///
/// let stereo = SpeakerArrangement::new([Speaker::FrontLeft, Speaker::FrontRight]).unwrap();
/// assert_eq!(stereo.index_of(Speaker::FrontRight).map(ChannelIndex::get), Some(1));
/// assert_eq!(
///     SpeakerArrangement::new([Speaker::FrontLeft, Speaker::FrontLeft]),
///     Err(SpeakerArrangementError::Duplicate(Speaker::FrontLeft)),
/// );
/// assert_eq!(
///     SpeakerArrangement::new([Speaker::Unassigned; 65]),
///     Err(SpeakerArrangementError::TooWide { width: 65 }),
/// );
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

    /// One channel at the front centre: a mono source.
    pub const MONO: Self = {
        let mut list = [Speaker::Unassigned; MAX_CHANNELS];
        list[0] = Speaker::FrontCenter;
        Self { len: 1, list }
    };

    /// A stereo pair: front left, front right.
    pub const STEREO: Self = {
        let mut list = [Speaker::Unassigned; MAX_CHANNELS];
        list[0] = Speaker::FrontLeft;
        list[1] = Speaker::FrontRight;
        Self { len: 2, list }
    };

    /// The speakers of an ordered list.
    ///
    /// Takes any iterator so a decode loop can feed it directly.
    ///
    /// # Errors
    ///
    /// [`SpeakerArrangementError::Duplicate`] when a named speaker appears twice, and
    /// [`SpeakerArrangementError::TooWide`] past [`MAX_CHANNELS`].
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

    /// Builds an arrangement from the speaker list a file or plugin reports, without failing on
    /// a repeated speaker.
    ///
    /// A named speaker that appears again becomes [`Speaker::Unassigned`] in each later slot, so
    /// every other channel keeps its place. Returns `None` if there are more than
    /// [`MAX_CHANNELS`] speakers; use [`ChannelMap::Discrete`](crate::ChannelMap::Discrete) for
    /// such a bus. [`new`](Self::new) is the strict form that returns an error for a repeat.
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

    /// The speaker each channel feeds, in channel order.
    #[must_use]
    pub fn as_slice(&self) -> &[Speaker] {
        &self.list[..usize::from(self.len)]
    }

    /// Every channel index, in order.
    fn indices(&self) -> impl Iterator<Item = ChannelIndex> + use<> {
        ChannelCount::from_count(u16::from(self.len)).indices()
    }

    /// The channel count: the length of the list.
    #[must_use]
    pub const fn channels(&self) -> ChannelCount {
        ChannelCount::from_count(self.len as u16)
    }

    /// Returns the index of the channel that feeds `speaker`, or `None` if none does.
    #[must_use]
    pub fn index_of(&self, speaker: Speaker) -> Option<ChannelIndex> {
        self.indices().find(|i| self.as_slice()[i.get()] == speaker)
    }

    /// Returns the index of the low-frequency effects channel, the `.1`
    /// ([`Speaker::LowFrequency`]), or `None` if there is none. The second LFE of a 10.2 or 22.2
    /// arrangement is `index_of(Speaker::LowFrequency2)`.
    #[must_use]
    pub fn lfe_index(&self) -> Option<ChannelIndex> {
        self.index_of(Speaker::LowFrequency)
    }

    /// Whether no position is [`Unknown`](Speaker::Unknown).
    ///
    /// A caller that intends to *route* by speaker needs this: an
    /// [`Unknown`](Speaker::Unknown) channel keeps its slot, but nothing can be
    /// said about where it should go. An [`Unassigned`](Speaker::Unassigned)
    /// channel counts as named: it is known to feed no speaker.
    #[must_use]
    pub fn is_fully_named(&self) -> bool {
        !self
            .as_slice()
            .iter()
            .any(|p| matches!(p, Speaker::Unknown(_)))
    }

    /// Whether the list is not empty and every channel is
    /// [`Unassigned`](Speaker::Unassigned).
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
