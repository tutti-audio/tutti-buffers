//! [`ChannelSet`]: a signal's channels, their width and, where a topology
//! holds them, their placement.

#[cfg(doc)]
use crate::Bed;
use crate::bed::bed_for;
use crate::{ChannelLayout, ChannelTopology};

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
    /// [`unassigned`](Self::unassigned) channels at any other width, so a fold places each by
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
            Repr::Wide(width) if width.count() as usize <= crate::MAX_CHANNELS => {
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Bed, MAX_CHANNELS};

    /// Up to the cap a width has a topology of that width; past it, none.
    #[test]
    fn a_width_has_a_topology_exactly_up_to_the_cap() {
        for n in [1u16, 2, 6, 8, 12, 16, 17, 24] {
            let width = ChannelLayout::from(n);
            for set in [
                ChannelSet::unassigned(width),
                ChannelSet::default_for(width),
            ] {
                assert_eq!(set.width(), width);
                assert_eq!(set.topology().is_some(), usize::from(n) <= MAX_CHANNELS);
                if let Some(topology) = set.topology() {
                    assert_eq!(topology.width(), width);
                }
            }
        }
        assert!(
            ChannelSet::unassigned(ChannelLayout::from(6u16))
                .topology()
                .is_some_and(|t| t.is_unassigned())
        );
        assert_eq!(
            ChannelSet::default_for(ChannelLayout::from(6u16)).topology(),
            Some(Bed::Surround51.topology())
        );
    }

    /// The wire form round-trips, and refuses a bare width a topology holds.
    #[cfg(feature = "serde")]
    #[test]
    fn the_wire_form_round_trips_and_refuses_a_narrow_bare_width() {
        for set in [
            ChannelSet::from(Bed::Surround51.topology()),
            ChannelSet::unassigned(ChannelLayout::from(24u16)),
        ] {
            let json = serde_json::to_string(&set).unwrap();
            assert_eq!(serde_json::from_str::<ChannelSet>(&json).unwrap(), set);
        }
        assert!(serde_json::from_str::<ChannelSet>(r#"{"Wide":8}"#).is_err());
    }

    /// The count-to-placement map: 1 mono, 2 stereo, 4 quad, 6 5.1, 8 7.1,
    /// 12 7.1.4, every other width unassigned up to the cap, and none past it.
    #[test]
    fn default_for_maps_the_six_widths_and_leaves_the_rest_unassigned() {
        for (width, bed) in [
            (1u16, Bed::Mono),
            (2, Bed::Stereo),
            (4, Bed::Quad),
            (6, Bed::Surround51),
            (8, Bed::Surround71),
            (12, Bed::Surround714),
        ] {
            let t = ChannelSet::default_for(ChannelLayout::from(width))
                .topology()
                .unwrap();
            assert_eq!(t, bed.topology(), "width {width}");
            assert_eq!(t.width().count(), width);
        }
        for width in [0u16, 3, 5, 7, 9, 10, 11, 13, 16] {
            let w = ChannelLayout::from(width);
            assert_eq!(
                ChannelSet::default_for(w).topology().unwrap(),
                ChannelTopology::unassigned(w).unwrap()
            );
        }
        assert!(
            !ChannelSet::default_for(ChannelLayout::EMPTY)
                .topology()
                .unwrap()
                .is_unassigned()
        );
        for width in [17u16, 32, u16::MAX] {
            let w = ChannelLayout::from(width);
            assert_eq!(ChannelSet::default_for(w).topology(), None, "{width}");
            assert_eq!(ChannelSet::default_for(w).width(), w);
        }
        let sixteen = ChannelLayout::from(16u16);
        assert_eq!(
            ChannelSet::default_for(sixteen).topology().unwrap().width(),
            sixteen
        );
    }
}
