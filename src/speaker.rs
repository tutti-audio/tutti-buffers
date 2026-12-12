//! [`Speaker`], one loudspeaker position, and [`SpeakerArrangement`], the ordered list of them a
//! bus's channels feed.

use crate::{ChannelCount, ChannelIndex, MAX_CHANNELS};
use alloc::vec::Vec;

/// Which speaker one channel of a bus feeds.
///
/// # Why an open catalog
///
/// The formats keep adding positions — CLAP's list grew a top-side pair, Apple
/// ships new spatial tags per release — so a closed enum would turn a plugin
/// update into a decode failure. [`Unknown`](Self::Unknown) carries the value
/// verbatim instead.
///
/// That arm is not merely for logging. An arrangement is **positional**, so an
/// unnameable speaker must still occupy its channel's slot: dropping it would
/// renumber every channel after it and silently re-route the tail of the bus.
///
/// The variants are the positions common to more than one format. A
/// format-specific speaker (VST3's proximity pair, AU's matrix-total Lt/Rt)
/// stays `Unknown` until a second format names it too; inventing a shared name
/// for a thing one format means is how a vocabulary stops being shared.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Speaker {
    /// Front left — channel 0 of any stereo or surround bed.
    FrontLeft,
    /// Front right — channel 1 of any stereo or surround bed.
    FrontRight,
    /// Front centre, the dialogue channel in a film bed.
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
    /// Rear centre — the single surround speaker of a 6.1 bed.
    BackCenter,
    /// Side left, level with the listener rather than behind.
    SideLeft,
    /// Side right, level with the listener rather than behind.
    SideRight,
    /// Overhead centre, directly above the listener.
    TopCenter,
    /// Overhead front left — the height layer of an Atmos-style bed.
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
    /// A position this vocabulary does not name, carried verbatim so it keeps
    /// its channel's slot. The payload is the *format's* raw value and is only
    /// meaningful to the format that produced it.
    Unknown(u16),
    /// A channel that feeds no speaker: one input of an interface, one
    /// channel of a multitrack file, an effect's numbered output. It is
    /// *known* to be unplaced, which is what separates it from
    /// [`Unknown`](Self::Unknown) (a position the format named and this
    /// vocabulary cannot). A remix maps unassigned channels one to one by index
    /// and never passes them through a surround matrix. Declared last so the
    /// wire index of every other variant is unchanged.
    Unassigned,
}

impl Speaker {
    /// Returns whether this is the LFE / `.1` channel.
    ///
    /// Worth a predicate rather than an `==` at each call site because the LFE
    /// is the one position with different *handling* rather than a different
    /// place: it is excluded from a consumer downmix, and
    /// it is not a VBAP-panned speaker.
    #[must_use]
    pub const fn is_lfe(self) -> bool {
        matches!(self, Self::LowFrequency)
    }

    /// Returns whether this channel is deliberately speaker-less
    /// ([`Unassigned`](Self::Unassigned)).
    #[must_use]
    pub const fn is_unassigned(self) -> bool {
        matches!(self, Self::Unassigned)
    }

    /// Returns the surround speaker this one is exchanged with: side for back
    /// and back for side (`None` for any other speaker).
    ///
    /// The two spellings of one set of feeds (see [`SoundSystem::Quad`](crate::SoundSystem::Quad)):
    /// a channel remix and an encoder's channel order both let a bed
    /// use either.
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

    /// Returns whether this speaker is on the listener's left: one of the seven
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
        )
    }

    /// Returns the speaker at the mirror image of this one across the
    /// listener's median plane: its left/right partner at the same depth and
    /// height (`FrontLeft` for `FrontRight`, `TopSideRight` for `TopSideLeft`).
    ///
    /// `None` for a speaker on the median plane (the centres and
    /// [`TopCenter`](Self::TopCenter)), for the LFE, which is not placed, and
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
            Self::FrontCenter
            | Self::LowFrequency
            | Self::BackCenter
            | Self::TopCenter
            | Self::TopFrontCenter
            | Self::TopBackCenter
            | Self::Unknown(_)
            | Self::Unassigned => None,
        }
    }
}

/// A speaker list a [`SpeakerArrangement`] cannot hold.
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

/// The speaker each channel of a bus feeds, in channel order, no named speaker
/// twice, at most [`MAX_CHANNELS`] of them.
///
/// The name is VST3's: `SpeakerArrangement`. `as_slice()[i]` is the speaker fed by channel
/// `i`, so the length **is** the channel count: it is derived, never stored beside the list,
/// so the two cannot drift. [`Speaker::Unassigned`] and each distinct [`Speaker::Unknown`]
/// may repeat. The speakers live inline and the slots past the length are always
/// [`Speaker::Unassigned`], so the derived equality and hash compare the list and nothing
/// else. Channels that feed no speaker at all are
/// [`ChannelMap::Discrete`](crate::ChannelMap::Discrete), at any count.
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
///     SpeakerArrangement::new([Speaker::Unassigned; 17]),
///     Err(SpeakerArrangementError::TooWide { width: 17 }),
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

    /// The speakers a format reports, never refusing a repeat: a named speaker
    /// that repeats becomes [`Speaker::Unassigned`] in each slot after its
    /// first. `None` when the format reports more than [`MAX_CHANNELS`]
    /// channels, which no arrangement holds.
    ///
    /// For a format boundary, which does not get to drop a plugin's whole map
    /// because it names `FrontLeft` twice: every other channel keeps its slot
    /// and its speaker. A bus too wide for an arrangement is
    /// [`ChannelMap::Discrete`](crate::ChannelMap::Discrete), its count kept.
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

    /// Which channel feeds `speaker`, or `None` if none does.
    #[must_use]
    pub fn index_of(&self, speaker: Speaker) -> Option<ChannelIndex> {
        self.indices().find(|i| self.as_slice()[i.get()] == speaker)
    }

    /// The LFE channel's index, if there is one.
    ///
    /// Named because it is the lookup with a consequence: the LFE is dropped
    /// from a consumer downmix and is fed by a separate bass-management send
    /// rather than a panner, so "which index is it" is asked by code that will
    /// treat that channel differently.
    #[must_use]
    pub fn lfe_index(&self) -> Option<ChannelIndex> {
        self.indices().find(|i| self.as_slice()[i.get()].is_lfe())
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
