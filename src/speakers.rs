//! Where channels sit: a [`Speaker`], an ordered [`Speakers`] list, the [`ChannelTopology`] of speakers
//! or ambisonics, a [`Bed`] (a named standard topology) and a [`ChannelSet`] (a width and its
//! default topology).

use crate::{AmbisonicFormat, ChannelIndex, ChannelLayout, MAX_CHANNELS};
use Speaker::{
    BackLeft, BackRight, FrontCenter, FrontLeft, FrontRight, LowFrequency, SideLeft, SideRight,
    TopBackLeft, TopBackRight, TopFrontLeft, TopFrontRight,
};
use alloc::vec::Vec;
use tutti_units::{Azimuth, Direction, Elevation};

/// Which speaker one channel of a bus feeds.
///
/// # Why an open catalog
///
/// The formats keep adding positions — CLAP's list grew a top-side pair, Apple
/// ships new spatial tags per release — so a closed enum would turn a plugin
/// update into a decode failure. [`Unknown`](Self::Unknown) carries the value
/// verbatim instead.
///
/// That arm is not merely for logging. A topology is **positional**, so an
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
    /// The two spellings of one set of feeds (see [`Bed::Quad`](crate::Bed::Quad)):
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

/// A speaker list a topology cannot hold.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum TopologyError {
    /// A named speaker appears more than once. [`Speaker::Unassigned`] and
    /// each distinct [`Speaker::Unknown`] may repeat; any other speaker feeds
    /// one channel.
    #[error("{0:?} feeds more than one channel")]
    Duplicate(Speaker),
    /// The list is wider than a topology holds, [`MAX_CHANNELS`].
    #[error("{width} channels is wider than a topology holds ({})", MAX_CHANNELS)]
    TooWide {
        /// How many channels the refused list has.
        width: usize,
    },
}

/// The speaker each channel of a bus feeds, in channel order, no named speaker
/// twice, at most [`MAX_CHANNELS`] of them.
///
/// `positions()[i]` is the speaker fed by channel `i`, so the length **is** the
/// channel count: it is derived, never stored beside the list, so the two
/// cannot drift. [`Speaker::Unassigned`] and each distinct
/// [`Speaker::Unknown`] may repeat, so a 16-channel discrete interface is
/// sixteen `Unassigned`. The speakers live inline and the slots past the
/// length are always [`Speaker::Unassigned`], so the derived equality and hash
/// compare the list and nothing else.
///
/// ```
/// use tutti_buffers::{ChannelIndex, Speaker, Speakers, TopologyError};
///
/// let stereo = Speakers::new([Speaker::FrontLeft, Speaker::FrontRight]).unwrap();
/// assert_eq!(stereo.index_of(Speaker::FrontRight).map(ChannelIndex::get), Some(1));
/// assert_eq!(
///     Speakers::new([Speaker::FrontLeft, Speaker::FrontLeft]),
///     Err(TopologyError::Duplicate(Speaker::FrontLeft)),
/// );
/// assert_eq!(
///     Speakers::new([Speaker::Unassigned; 17]),
///     Err(TopologyError::TooWide { width: 17 }),
/// );
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(try_from = "Vec<Speaker>", into = "Vec<Speaker>")
)]
pub struct Speakers {
    len: u8,
    list: [Speaker; MAX_CHANNELS],
}

impl Speakers {
    /// No channels.
    pub const EMPTY: Self = Self {
        len: 0,
        list: [Speaker::Unassigned; MAX_CHANNELS],
    };

    /// The speakers of an ordered list.
    ///
    /// Takes any iterator so a decode loop can feed it directly.
    ///
    /// # Errors
    ///
    /// [`TopologyError::Duplicate`] when a named speaker appears twice, and
    /// [`TopologyError::TooWide`] past [`MAX_CHANNELS`].
    pub fn new(list: impl IntoIterator<Item = Speaker>) -> Result<Self, TopologyError> {
        let mut out = Self::EMPTY;
        let mut list = list.into_iter();
        while let Some(speaker) = list.next() {
            if out.is_full() {
                return Err(TopologyError::TooWide {
                    width: MAX_CHANNELS + 1 + list.count(),
                });
            }
            if !matches!(speaker, Speaker::Unassigned | Speaker::Unknown(_))
                && out.as_slice().contains(&speaker)
            {
                return Err(TopologyError::Duplicate(speaker));
            }
            out.push(speaker);
        }
        Ok(out)
    }

    /// The speakers a format reports, never refusing a repeat: a named speaker
    /// that repeats becomes [`Speaker::Unassigned`] in each slot after its
    /// first. `None` when the format reports more than [`MAX_CHANNELS`]
    /// channels, which no topology holds.
    ///
    /// For a format boundary, which does not get to drop a plugin's whole map
    /// because it names `FrontLeft` twice: every other channel keeps its slot
    /// and its speaker. A bus too wide for a topology is one with no topology,
    /// its width kept by the caller's [`ChannelLayout`].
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

    /// `width` channels that feed no speaker, or `None` past [`MAX_CHANNELS`]: a
    /// wider signal keeps its [`ChannelLayout`] and has no topology.
    #[must_use]
    pub const fn unassigned(width: ChannelLayout) -> Option<Self> {
        let count = width.count();
        if count > MAX_CHANNELS {
            return None;
        }
        Some(Self {
            len: count as u8,
            list: [Speaker::Unassigned; MAX_CHANNELS],
        })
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
        ChannelLayout::from_count(u16::from(self.len)).indices()
    }

    /// The channel count.
    #[must_use]
    pub const fn len(&self) -> usize {
        self.len as usize
    }

    /// Whether there are no channels.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.len == 0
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
        !self.is_empty() && self.as_slice().iter().all(|p| p.is_unassigned())
    }
}

impl TryFrom<Vec<Speaker>> for Speakers {
    type Error = TopologyError;

    fn try_from(list: Vec<Speaker>) -> Result<Self, TopologyError> {
        Self::new(list)
    }
}

impl From<Speakers> for Vec<Speaker> {
    fn from(speakers: Speakers) -> Self {
        speakers.as_slice().to_vec()
    }
}

/// A channel set: speakers, or an ambisonic signal.
///
/// *What* the channels are, as opposed to [`ChannelLayout`]'s *how many*; the
/// [`width`](Self::width) is derived from either arm. At most [`MAX_CHANNELS`]
/// wide (third-order ambisonics is exactly that), and `Copy`, so a port description can hold one per bus. It may be empty (a bus
/// declared with no
/// channels).
///
/// # A width alone is not a placement
///
/// A [`ChannelLayout`] says how many channels, and nothing about what they
/// are: 4 is quad or B-format, 6 is 5.1 or six interface inputs, 12 is 7.1.4
/// or twelve tracks. Only an edge knows, so an edge states a topology, or says
/// it guessed with [`ChannelSet::default_for`](crate::ChannelSet::default_for) and reports a
/// [`Placement`].
///
/// A wider signal keeps its [`ChannelLayout`] and has no topology: a list past
/// [`MAX_CHANNELS`] is refused with [`TopologyError::TooWide`], never truncated,
/// and a width past it has none from [`unassigned`](Self::unassigned) or
/// [`ChannelSet::default_for`](crate::ChannelSet::default_for).
///
/// # Examples
///
/// ```
/// use tutti_buffers::{Bed, ChannelIndex, ChannelLayout, ChannelSet, Speaker};
///
/// let bed = ChannelSet::default_for(ChannelLayout::from(6u16)).topology().unwrap();
/// assert_eq!(bed, Bed::Surround51.topology());
/// assert_eq!(bed.index_of(Speaker::FrontCenter).map(ChannelIndex::get), Some(2));
/// assert_eq!(bed.lfe_index().map(ChannelIndex::get), Some(3));
/// assert_eq!(bed.width().count(), 6);
/// assert!(ChannelSet::default_for(ChannelLayout::from(17u16)).topology().is_none());
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum ChannelTopology {
    /// Speaker feeds, in channel order.
    Speakers(Speakers),
    /// A spherical-harmonic encoding.
    Ambisonic(AmbisonicFormat),
}

impl ChannelTopology {
    /// No channels.
    pub const EMPTY: Self = Self::Speakers(Speakers::EMPTY);

    /// One channel at the front centre: a mono source.
    pub const MONO: Self = {
        let mut list = [Speaker::Unassigned; MAX_CHANNELS];
        list[0] = Speaker::FrontCenter;
        Self::Speakers(Speakers { len: 1, list })
    };

    /// A stereo pair: front left, front right.
    pub const STEREO: Self = {
        let mut list = [Speaker::Unassigned; MAX_CHANNELS];
        list[0] = Speaker::FrontLeft;
        list[1] = Speaker::FrontRight;
        Self::Speakers(Speakers { len: 2, list })
    };

    /// A speaker topology from an ordered list.
    ///
    /// # Errors
    ///
    /// [`TopologyError::Duplicate`] when a named speaker appears twice, and
    /// [`TopologyError::TooWide`] past [`MAX_CHANNELS`].
    pub fn new(list: impl IntoIterator<Item = Speaker>) -> Result<Self, TopologyError> {
        Speakers::new(list).map(Self::Speakers)
    }

    /// The channel count, as a [`ChannelLayout`]: the speaker count, or
    /// `(order + 1)²`.
    #[must_use]
    pub const fn width(&self) -> ChannelLayout {
        match self {
            Self::Speakers(s) => ChannelLayout::from_count(s.len() as u16),
            Self::Ambisonic(f) => f.width(),
        }
    }

    /// The speakers, or `None` for an ambisonic set.
    #[must_use]
    pub const fn speakers(&self) -> Option<&Speakers> {
        match self {
            Self::Speakers(s) => Some(s),
            Self::Ambisonic(_) => None,
        }
    }

    /// The speaker each channel feeds, or `None` for an ambisonic set.
    #[must_use]
    pub fn positions(&self) -> Option<&[Speaker]> {
        self.speakers().map(Speakers::as_slice)
    }

    /// The ambisonic format, or `None` for speakers.
    #[must_use]
    pub const fn ambisonic(&self) -> Option<AmbisonicFormat> {
        match self {
            Self::Speakers(_) => None,
            Self::Ambisonic(f) => Some(*f),
        }
    }

    /// Which channel feeds `speaker`, or `None` if none does (and for an
    /// ambisonic set).
    #[must_use]
    pub fn index_of(&self, speaker: Speaker) -> Option<ChannelIndex> {
        self.speakers()?.index_of(speaker)
    }

    /// The LFE channel's index, if there is one.
    #[must_use]
    pub fn lfe_index(&self) -> Option<ChannelIndex> {
        self.speakers()?.lfe_index()
    }

    /// Whether no position is [`Unknown`](Speaker::Unknown); an ambisonic set
    /// has no positions to be unknown.
    #[must_use]
    pub fn is_fully_named(&self) -> bool {
        self.speakers().is_none_or(Speakers::is_fully_named)
    }

    /// Whether this is speakers, not empty, and every channel is
    /// [`Unassigned`](Speaker::Unassigned).
    #[must_use]
    pub fn is_unassigned(&self) -> bool {
        self.speakers().is_some_and(Speakers::is_unassigned)
    }

    /// `width` channels that feed no speaker, or `None` past [`MAX_CHANNELS`].
    ///
    /// For an edge whose channels are numbered rather than placed (a 16-input
    /// interface, a multitrack file), or a processor that states only a count. A
    /// remix maps them one to one and never through a surround matrix. A signal
    /// wider than [`MAX_CHANNELS`] keeps its width and has no topology.
    #[must_use]
    pub const fn unassigned(width: ChannelLayout) -> Option<Self> {
        match Speakers::unassigned(width) {
            Some(speakers) => Some(Self::Speakers(speakers)),
            None => None,
        }
    }
}

impl From<Speakers> for ChannelTopology {
    fn from(speakers: Speakers) -> Self {
        Self::Speakers(speakers)
    }
}

impl From<AmbisonicFormat> for ChannelTopology {
    fn from(format: AmbisonicFormat) -> Self {
        Self::Ambisonic(format)
    }
}

/// Where a reported topology came from.
///
/// An edge that cannot know a placement (a device, a container that states a
/// count and no placement) calls [`ChannelSet::default_for`](crate::ChannelSet::default_for) and says so with
/// [`Default`](Self::Default); an edge that read it from the format says
/// [`Stated`](Self::Stated).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Placement {
    /// The format, the device or the caller stated it.
    Stated,
    /// A count became a placement through [`ChannelSet::default_for`](crate::ChannelSet::default_for).
    Default,
}

/// A signal's channels: how many, and which speaker each feeds where a
/// [`ChannelTopology`] holds them.
///
/// One value for the two facts, so they cannot disagree. A width up to
/// [`MAX_CHANNELS`](crate::MAX_CHANNELS) always has a topology (built from a width, it is
/// [`ChannelTopology::unassigned`] or [`ChannelSet::default_for`]); a
/// width past it has none, and its channels are read by index.
///
/// # Examples
///
/// ```
/// use tutti_buffers::{Bed, ChannelLayout, ChannelSet};
///
/// let surround = ChannelSet::from(Bed::Surround51.topology());
/// assert_eq!(surround.width(), ChannelLayout::from(6u16));
///
/// let wide = ChannelSet::unassigned(ChannelLayout::from(24u16));
/// assert_eq!(wide.width().count(), 24);
/// assert!(wide.topology().is_none());
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(try_from = "Repr", into = "Repr")
)]
pub struct ChannelSet(Repr);

/// The wire form: a topology, or a bare width past [`MAX_CHANNELS`](crate::MAX_CHANNELS).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
enum Repr {
    /// Placed by a topology: every width up to [`MAX_CHANNELS`](crate::MAX_CHANNELS).
    Placed(ChannelTopology),
    /// Past [`MAX_CHANNELS`](crate::MAX_CHANNELS), where no topology holds the channels.
    Wide(ChannelLayout),
}

impl ChannelSet {
    /// `width` channels that feed no speaker: [`ChannelTopology::unassigned`]
    /// up to [`MAX_CHANNELS`](crate::MAX_CHANNELS), no topology past it.
    #[must_use]
    pub fn unassigned(width: ChannelLayout) -> Self {
        ChannelTopology::unassigned(width).map_or(Self(Repr::Wide(width)), Self::from)
    }

    /// What a bare width is taken to mean at an edge that cannot know (a device, a processor's
    /// outputs, a file whose container states a count and no placement): 1 [`Mono`](Bed::Mono),
    /// 2 [`Stereo`](Bed::Stereo), 4 [`Quad`](Bed::Quad), 6 [`Surround51`](Bed::Surround51),
    /// 8 [`Surround71`](Bed::Surround71), 12 [`Surround714`](Bed::Surround714), and
    /// [`unassigned`](Self::unassigned) channels at any other width, so a remix places each by
    /// index; no topology past [`MAX_CHANNELS`](crate::MAX_CHANNELS).
    ///
    /// The one count-to-placement map: an edge that uses it reports
    /// [`Placement::Default`](crate::Placement::Default), and an edge that knows better states its
    /// own topology instead. The quad is a guess a four-channel device or main output invites
    /// over B-format.
    #[must_use]
    pub fn default_for(width: ChannelLayout) -> Self {
        match bed_for(width) {
            Some(bed) => Self::from(bed.topology()),
            None => Self::unassigned(width),
        }
    }

    /// The channel count.
    #[must_use]
    pub fn width(&self) -> ChannelLayout {
        match &self.0 {
            Repr::Placed(topology) => topology.width(),
            Repr::Wide(width) => *width,
        }
    }

    /// Which speaker each channel feeds, or `None` past [`MAX_CHANNELS`](crate::MAX_CHANNELS).
    /// A topology is `Copy`, so it is returned by value.
    #[must_use]
    pub fn topology(&self) -> Option<ChannelTopology> {
        match self.0 {
            Repr::Placed(topology) => Some(topology),
            Repr::Wide(_) => None,
        }
    }
}

impl From<ChannelTopology> for ChannelSet {
    fn from(topology: ChannelTopology) -> Self {
        Self(Repr::Placed(topology))
    }
}

#[cfg(feature = "serde")]
#[cfg_attr(docsrs, doc(cfg(feature = "serde")))]
impl TryFrom<Repr> for ChannelSet {
    type Error = &'static str;

    fn try_from(repr: Repr) -> Result<Self, Self::Error> {
        match repr {
            Repr::Wide(width) if width.count() <= crate::MAX_CHANNELS => {
                Err("a width with no topology is wider than MAX_CHANNELS")
            }
            repr => Ok(Self(repr)),
        }
    }
}

#[cfg(feature = "serde")]
#[cfg_attr(docsrs, doc(cfg(feature = "serde")))]
impl From<ChannelSet> for Repr {
    fn from(set: ChannelSet) -> Self {
        set.0
    }
}

/// A speaker layout of a known shape, in this crate's channel order.
///
/// # Positions
///
/// A [`Speaker`] names a role, and BS.2051 names a loudspeaker by its nominal
/// angle, so one `Speaker` is two loudspeakers: **`SideLeft` is M+110 in the
/// 5.x beds and M+090 in the 7.x beds, where `BackLeft` is M+135.** The
/// position of a speaker is therefore read per bed: [`direction`](Self::direction)
/// and [`label`](Self::label) answer from the one table in this module, each row
/// naming its BS.2051 label (`M` the middle layer at 0 degrees of elevation, `U`
/// the upper at +30, `B` the bottom at -30; the number is the azimuth, positive to
/// the left). The nominal figures are BS.2051-3's Table 1; the ranges of its
/// Tables 3 to 12 are room tolerances, not figures.
///
/// | Bed | BS.2051 |
/// |---|---|
/// | `Stereo` | system A (0+2+0) |
/// | `Surround50`, `Surround51` | system B (0+5+0) |
/// | `Surround512` | system C (2+5+0) |
/// | `Surround514` | system D (4+5+0) |
/// | `Surround70`, `Surround71` | system I (0+7+0) |
/// | `Surround714` | system J (4+7+0) |
/// | `Mono`, `Quad`, `Surround712` | none: this crate's convention |
///
/// The 5.0 and 7.0 beds are 5.1 and 7.1 without the LFE. The convention for the
/// three that BS.2051 has no system for: mono at 0 degrees, quad at 45 and 135
/// degrees either side, and 7.1.2 as system J without its top back pair (U±135),
/// keeping the top front pair (U±045).
///
/// ```
/// use tutti_buffers::{Bed, Speaker};
///
/// assert_eq!(Bed::Surround51.label(Speaker::SideLeft), Some("M+110"));
/// assert_eq!(Bed::Surround71.label(Speaker::SideLeft), Some("M+090"));
/// assert_eq!(Bed::Surround71.label(Speaker::BackLeft), Some("M+135"));
/// assert_eq!(Bed::Surround71.direction(Speaker::LowFrequency), None);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Bed {
    /// One channel at the front centre.
    Mono,
    /// `FL FR`.
    Stereo,
    /// `FL FR BL BR`.
    Quad,
    /// 5.0: `FL FR FC SL SR`.
    Surround50,
    /// 5.1: `FL FR FC LFE SL SR`.
    Surround51,
    /// 7.0: `FL FR FC SL SR BL BR`.
    Surround70,
    /// 7.1: `FL FR FC LFE SL SR BL BR`.
    Surround71,
    /// 5.1.2: 5.1 then `TFL TFR`.
    Surround512,
    /// 5.1.4: 5.1 then `TFL TFR TBL TBR`.
    Surround514,
    /// 7.1.2: 7.1 then `TFL TFR`.
    Surround712,
    /// 7.1.4: 7.1 then `TFL TFR TBL TBR`.
    Surround714,
}

/// One row of the position table: a speaker of a bed and where BS.2051 puts it.
#[derive(Debug, Clone, Copy)]
struct Row {
    speaker: Speaker,
    /// The BS.2051 loudspeaker label, `M+110`; the LFE's is `LFE1`.
    label: &'static str,
    /// The nominal direction, `None` for the LFE.
    direction: Option<Direction>,
}

/// A row at the azimuth and elevation, in degrees, BS.2051 Table 1 gives it.
const fn at(speaker: Speaker, label: &'static str, azimuth: f64, elevation: f64) -> Row {
    Row {
        speaker,
        label,
        direction: Some(Direction::new(
            Azimuth::new(azimuth),
            Elevation::new(elevation).unwrap(),
        )),
    }
}

const C: Row = at(FrontCenter, "M+000", 0.0, 0.0);
const LFE: Row = Row {
    speaker: LowFrequency,
    label: "LFE1",
    direction: None,
};
const L30: Row = at(FrontLeft, "M+030", 30.0, 0.0);
const R30: Row = at(FrontRight, "M-030", -30.0, 0.0);
const L45: Row = at(FrontLeft, "M+045", 45.0, 0.0);
const R45: Row = at(FrontRight, "M-045", -45.0, 0.0);
const SL110: Row = at(SideLeft, "M+110", 110.0, 0.0);
const SR110: Row = at(SideRight, "M-110", -110.0, 0.0);
const SL90: Row = at(SideLeft, "M+090", 90.0, 0.0);
const SR90: Row = at(SideRight, "M-090", -90.0, 0.0);
const BL135: Row = at(BackLeft, "M+135", 135.0, 0.0);
const BR135: Row = at(BackRight, "M-135", -135.0, 0.0);
const TFL30: Row = at(TopFrontLeft, "U+030", 30.0, 30.0);
const TFR30: Row = at(TopFrontRight, "U-030", -30.0, 30.0);
const TFL45: Row = at(TopFrontLeft, "U+045", 45.0, 30.0);
const TFR45: Row = at(TopFrontRight, "U-045", -45.0, 30.0);
const TBL110: Row = at(TopBackLeft, "U+110", 110.0, 30.0);
const TBR110: Row = at(TopBackRight, "U-110", -110.0, 30.0);
const TBL135: Row = at(TopBackLeft, "U+135", 135.0, 30.0);
const TBR135: Row = at(TopBackRight, "U-135", -135.0, 30.0);

/// Quad's rows take the 45 and 135 degree convention, as no BS.2051 system
/// states a quad.
const QUAD: [Row; 4] = [L45, R45, BL135, BR135];
const MONO: [Row; 1] = [C];
const STEREO: [Row; 2] = [L30, R30];
const S50: [Row; 5] = [L30, R30, C, SL110, SR110];
const S51: [Row; 6] = [L30, R30, C, LFE, SL110, SR110];
const S70: [Row; 7] = [L30, R30, C, SL90, SR90, BL135, BR135];
const S71: [Row; 8] = [L30, R30, C, LFE, SL90, SR90, BL135, BR135];
const S512: [Row; 8] = [L30, R30, C, LFE, SL110, SR110, TFL30, TFR30];
const S514: [Row; 10] = [L30, R30, C, LFE, SL110, SR110, TFL30, TFR30, TBL110, TBR110];
const S712: [Row; 10] = [L30, R30, C, LFE, SL90, SR90, BL135, BR135, TFL45, TFR45];
const S714: [Row; 12] = [
    L30, R30, C, LFE, SL90, SR90, BL135, BR135, TFL45, TFR45, TBL135, TBR135,
];

impl Bed {
    /// Every bed, narrowest first.
    pub const ALL: [Bed; 11] = [
        Self::Mono,
        Self::Stereo,
        Self::Quad,
        Self::Surround50,
        Self::Surround51,
        Self::Surround70,
        Self::Surround71,
        Self::Surround512,
        Self::Surround514,
        Self::Surround712,
        Self::Surround714,
    ];

    fn rows(self) -> &'static [Row] {
        match self {
            Self::Mono => &MONO,
            Self::Stereo => &STEREO,
            Self::Quad => &QUAD,
            Self::Surround50 => &S50,
            Self::Surround51 => &S51,
            Self::Surround70 => &S70,
            Self::Surround71 => &S71,
            Self::Surround512 => &S512,
            Self::Surround514 => &S514,
            Self::Surround712 => &S712,
            Self::Surround714 => &S714,
        }
    }

    fn row(self, speaker: Speaker) -> Option<&'static Row> {
        self.rows().iter().find(|r| r.speaker == speaker)
    }

    /// The speakers of the bed in channel order, as a topology.
    ///
    /// # Panics
    ///
    /// Never: the widest bed is twelve channels, inside [`MAX_CHANNELS`].
    #[must_use]
    pub fn topology(self) -> ChannelTopology {
        let speakers = self.rows().iter().map(|r| r.speaker);
        // The table names no speaker twice (pinned by a test).
        ChannelTopology::Speakers(
            crate::Speakers::from_format(speakers).expect("a bed fits a topology"),
        )
    }

    /// The channel count.
    #[must_use]
    pub fn width(self) -> ChannelLayout {
        ChannelLayout::clamped(self.rows().len())
    }

    /// Where the bed puts `speaker`, or `None` for the LFE (it is not a placed
    /// speaker) and for a speaker the bed does not have.
    ///
    /// Exact to the bed's own spelling: [`Quad`](Self::Quad) has `BackLeft` and
    /// no `SideLeft`, so a caller holding a side/back counterpart of the
    /// bed's list matches it first with [`from_topology`](Self::from_topology).
    #[must_use]
    pub fn direction(self, speaker: Speaker) -> Option<Direction> {
        self.row(speaker)?.direction
    }

    /// The BS.2051 label of `speaker` in this bed (`M+110`, `U-045`; `LFE1` for
    /// the LFE), or `None` for a speaker the bed does not have.
    ///
    /// [`Mono`](Self::Mono), [`Quad`](Self::Quad) and
    /// [`Surround712`](Self::Surround712) are not BS.2051 systems: their labels
    /// name the nominal angle this crate's convention gives the speaker.
    #[must_use]
    pub fn label(self, speaker: Speaker) -> Option<&'static str> {
        self.row(speaker).map(|r| r.label)
    }

    /// The bed a topology is, or `None`.
    ///
    /// Matches the speaker **set**, whatever the order: each channel of the
    /// topology must be one row of the bed, one to one. A channel that is the
    /// [counterpart](Speaker::counterpart) of a row (a side for a back, a back
    /// for a side) stands for it only when it is not itself a row of the bed, so
    /// VST3's and AU's `FL FR SL SR` and WAVE's `FL FR BL BR` are both
    /// [`Quad`](Self::Quad), WAVE's `FL FR FC LFE BL BR` is 5.1, and WAVE's
    /// 7.1 (`FL FR FC LFE BL BR SL SR`, the other order) is
    /// [`Surround71`](Self::Surround71). In the 7.x beds both pairs are rows, so
    /// a back is never taken for a side. An ambisonic set is no bed.
    ///
    /// The answer says nothing of the channel order: the bed's own order is
    /// [`topology`](Self::topology), and what is derived from a bed
    /// ([`direction`](Self::direction), `SpeakerLayout`'s gains from a bed)
    /// follows it. A consumer holding another order maps each channel through
    /// [`index_of`](ChannelTopology::index_of) on the bed's topology.
    ///
    /// ```
    /// use tutti_buffers::{Bed, ChannelTopology, Speaker::*};
    ///
    /// let vst3_quad = ChannelTopology::new([FrontLeft, FrontRight, SideLeft, SideRight]).unwrap();
    /// let wav_quad = ChannelTopology::new([FrontLeft, FrontRight, BackLeft, BackRight]).unwrap();
    /// assert_eq!(Bed::from_topology(&vst3_quad), Some(Bed::Quad));
    /// assert_eq!(Bed::from_topology(&wav_quad), Some(Bed::Quad));
    /// ```
    #[must_use]
    pub fn from_topology(topology: &ChannelTopology) -> Option<Bed> {
        let list = topology.positions()?;
        Self::ALL.into_iter().find(|bed| {
            let rows = bed.rows();
            let mut taken = [false; MAX_CHANNELS];
            rows.len() == list.len()
                && list.iter().all(|&speaker| {
                    let at = |s: Speaker| rows.iter().position(|r| r.speaker == s);
                    let row = at(speaker).or_else(|| speaker.counterpart().and_then(at));
                    row.is_some_and(|i| !core::mem::replace(&mut taken[i], true))
                })
        })
    }
}

/// The bed a bare width is taken to mean at an edge that cannot know (a device, a processor's
/// outputs, a file whose container states a count and no placement): 1 mono, 2 stereo, 4 quad,
/// 6 5.1, 8 7.1, 12 7.1.4, and none at any other width. [`ChannelSet::default_for`] is its
/// reader.
pub(crate) fn bed_for(width: ChannelLayout) -> Option<Bed> {
    match width.count() {
        1 => Some(Bed::Mono),
        2 => Some(Bed::Stereo),
        4 => Some(Bed::Quad),
        6 => Some(Bed::Surround51),
        8 => Some(Bed::Surround71),
        12 => Some(Bed::Surround714),
        _ => None,
    }
}

#[cfg(test)]
mod tests;
