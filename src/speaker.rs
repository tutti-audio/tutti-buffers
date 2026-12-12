//! [`Speaker`]: which loudspeaker one channel feeds.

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
    /// vocabulary cannot). A fold maps unassigned channels one to one by index
    /// and never passes them through a surround matrix. Declared last so the
    /// wire index of every other variant is unchanged.
    Unassigned,
}

impl Speaker {
    /// Returns whether this is the LFE / `.1` channel.
    ///
    /// Worth a predicate rather than an `==` at each call site because the LFE
    /// is the one position with different *handling* rather than a different
    /// place: it is excluded from a consumer downmix (see `tutti_buffers::Fold`), and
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
    /// a `tutti_buffers::Fold` and an encoder's channel order both let a bed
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Bed;

    /// Every named speaker except `Unknown`, which carries a payload.
    const NAMED: [Speaker; 21] = [
        Speaker::FrontLeft,
        Speaker::FrontRight,
        Speaker::FrontCenter,
        Speaker::LowFrequency,
        Speaker::BackLeft,
        Speaker::BackRight,
        Speaker::FrontLeftOfCenter,
        Speaker::FrontRightOfCenter,
        Speaker::BackCenter,
        Speaker::SideLeft,
        Speaker::SideRight,
        Speaker::TopCenter,
        Speaker::TopFrontLeft,
        Speaker::TopFrontCenter,
        Speaker::TopFrontRight,
        Speaker::TopBackLeft,
        Speaker::TopBackCenter,
        Speaker::TopBackRight,
        Speaker::TopSideLeft,
        Speaker::TopSideRight,
        Speaker::Unassigned,
    ];

    /// The mirror is an involution with no fixed point, and pairs a left with
    /// a right: each paired speaker's name says one side and its partner's the
    /// other, so a pair never crosses depth or height.
    #[test]
    fn the_mirror_pairs_each_left_with_its_right_and_back() {
        let mut paired = 0;
        for s in NAMED {
            let Some(m) = s.mirror() else { continue };
            paired += 1;
            assert_ne!(m, s, "{s:?} is its own mirror");
            assert_eq!(m.mirror(), Some(s), "{s:?} -> {m:?} does not return");
            let (name, partner) = (format!("{s:?}"), format!("{m:?}"));
            let swapped = if name.contains("Left") {
                name.replace("Left", "Right")
            } else {
                name.replace("Right", "Left")
            };
            assert_eq!(swapped, partner, "{s:?} mirrors to {m:?}");
        }
        assert_eq!(paired, 14, "seven left/right pairs");
        assert_eq!(Speaker::Unknown(7).mirror(), None);
    }

    /// A speaker has a mirror exactly when it is on one side, and its mirror is
    /// on the other: the side predicates and the mirror describe one table.
    #[test]
    fn a_speaker_with_a_mirror_is_on_one_side_and_its_mirror_on_the_other() {
        let mut lefts = 0;
        for s in NAMED {
            assert!(!(s.is_left() && s.is_right()), "{s:?} on both sides");
            assert_eq!(
                s.mirror().is_some(),
                s.is_left() || s.is_right(),
                "{s:?}: a mirror iff a side"
            );
            if let Some(m) = s.mirror() {
                assert_eq!(s.is_left(), m.is_right(), "{s:?} / {m:?}");
            }
            lefts += usize::from(s.is_left());
        }
        assert_eq!(lefts, 7, "seven left speakers");
        assert!(!Speaker::Unknown(3).is_left() && !Speaker::Unknown(3).is_right());
    }

    /// Wherever a bed places a left speaker, its azimuth is positive (this crate's
    /// convention: 90 is left), and a right one's negative.
    #[test]
    fn a_bed_places_sided_speakers_at_the_azimuth_sign_of_their_side() {
        let mut checked = 0;
        for bed in Bed::ALL {
            for s in NAMED {
                let Some(d) = bed.direction(s) else { continue };
                if s.is_left() {
                    assert!(d.azimuth.get() > 0.0, "{bed:?}: {s:?} at {:?}", d.azimuth);
                    checked += 1;
                } else if s.is_right() {
                    assert!(d.azimuth.get() < 0.0, "{bed:?}: {s:?} at {:?}", d.azimuth);
                    checked += 1;
                }
            }
        }
        assert!(checked >= 20, "only {checked} placed sided speakers");
    }

    /// On the median plane or unplaced, a speaker has no mirror.
    #[test]
    fn centres_the_lfe_and_unplaced_channels_have_no_mirror() {
        for s in [
            Speaker::FrontCenter,
            Speaker::LowFrequency,
            Speaker::BackCenter,
            Speaker::TopCenter,
            Speaker::TopFrontCenter,
            Speaker::TopBackCenter,
            Speaker::Unassigned,
        ] {
            assert_eq!(s.mirror(), None, "{s:?}");
        }
    }

    /// Wherever a bed places both a speaker and its mirror, they sit at
    /// opposite azimuths and the same elevation: the mirror is the reflection
    /// the bed table draws.
    #[test]
    fn a_bed_places_a_speaker_and_its_mirror_at_opposite_azimuths() {
        let mut checked = 0;
        for bed in Bed::ALL {
            for s in NAMED {
                let (Some(m), Some(d)) = (s.mirror(), bed.direction(s)) else {
                    continue;
                };
                let Some(dm) = bed.direction(m) else { continue };
                assert_eq!(dm.azimuth.get(), -d.azimuth.get(), "{bed:?}: {s:?} / {m:?}");
                assert_eq!(
                    dm.elevation.get(),
                    d.elevation.get(),
                    "{bed:?}: {s:?} / {m:?}"
                );
                checked += 1;
            }
        }
        assert!(checked >= 20, "only {checked} placed pairs");
    }

    /// Only the LFE answers `is_lfe`.
    #[test]
    fn only_the_lfe_is_the_lfe() {
        assert!(Speaker::LowFrequency.is_lfe());
        for other in [
            Speaker::FrontCenter,
            Speaker::TopCenter,
            Speaker::BackCenter,
            Speaker::Unknown(3),
        ] {
            assert!(!other.is_lfe(), "{other:?} must not report as the LFE");
        }
    }

    /// A side and a back speaker exchange with each other, both ways; nothing
    /// else has a counterpart.
    #[test]
    fn side_and_back_are_each_others_counterparts() {
        use Speaker::*;
        for (a, b) in [(SideLeft, BackLeft), (SideRight, BackRight)] {
            assert_eq!(a.counterpart(), Some(b));
            assert_eq!(b.counterpart(), Some(a));
        }
        for sp in [
            FrontLeft,
            FrontRight,
            FrontCenter,
            LowFrequency,
            TopFrontLeft,
            Unassigned,
        ] {
            assert_eq!(sp.counterpart(), None);
        }
    }
}
