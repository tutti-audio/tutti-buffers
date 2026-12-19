mod speaker {

    use super::super::*;
    use crate::SoundSystem;

    /// Every named speaker except `Unknown`, which carries a payload.
    const NAMED: [Speaker; 24] = [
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
        Speaker::LowFrequency2,
        Speaker::FrontLeftWide,
        Speaker::FrontRightWide,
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
        assert_eq!(paired, 16, "eight left/right pairs");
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
        assert_eq!(lefts, 8, "eight left speakers");
        assert!(!Speaker::Unknown(3).is_left() && !Speaker::Unknown(3).is_right());
    }

    /// Wherever a system places a left speaker, its azimuth is positive (this crate's
    /// convention: 90 is left), and a right one's negative.
    #[test]
    fn a_bed_places_sided_speakers_at_the_azimuth_sign_of_their_side() {
        let mut checked = 0;
        for system in SoundSystem::ALL {
            for s in NAMED {
                let Some(d) = system.direction(s) else {
                    continue;
                };
                if s.is_left() {
                    assert!(
                        d.azimuth.get() > 0.0,
                        "{system:?}: {s:?} at {:?}",
                        d.azimuth
                    );
                    checked += 1;
                } else if s.is_right() {
                    assert!(
                        d.azimuth.get() < 0.0,
                        "{system:?}: {s:?} at {:?}",
                        d.azimuth
                    );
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
            Speaker::LowFrequency2,
            Speaker::BackCenter,
            Speaker::TopCenter,
            Speaker::TopFrontCenter,
            Speaker::TopBackCenter,
            Speaker::Unassigned,
        ] {
            assert_eq!(s.mirror(), None, "{s:?}");
        }
    }

    /// Wherever a system places both a speaker and its mirror, they sit at
    /// opposite azimuths and the same elevation: the mirror is the reflection
    /// the system table draws.
    #[test]
    fn a_bed_places_a_speaker_and_its_mirror_at_opposite_azimuths() {
        let mut checked = 0;
        for system in SoundSystem::ALL {
            for s in NAMED {
                let (Some(m), Some(d)) = (s.mirror(), system.direction(s)) else {
                    continue;
                };
                let Some(dm) = system.direction(m) else {
                    continue;
                };
                assert_eq!(
                    dm.azimuth.get(),
                    -d.azimuth.get(),
                    "{system:?}: {s:?} / {m:?}"
                );
                assert_eq!(
                    dm.elevation.get(),
                    d.elevation.get(),
                    "{system:?}: {s:?} / {m:?}"
                );
                checked += 1;
            }
        }
        assert!(checked >= 20, "only {checked} placed pairs");
    }

    /// `lfe_index` names the `.1` even when the second LFE comes first.
    #[test]
    fn the_lfe_index_is_the_first_lfe_not_the_second() {
        use Speaker::*;
        let ten_two =
            SpeakerArrangement::new([LowFrequency2, FrontLeft, FrontRight, LowFrequency]).unwrap();
        assert_eq!(ten_two.lfe_index().map(ChannelIndex::get), Some(3));
        assert_eq!(
            ten_two.index_of(LowFrequency2).map(ChannelIndex::get),
            Some(0)
        );
        let no_first = SpeakerArrangement::new([FrontLeft, FrontRight, LowFrequency2]).unwrap();
        assert_eq!(no_first.lfe_index(), None);
    }

    /// Only the two LFEs answer `is_lfe`.
    #[test]
    fn only_the_lfes_are_lfe() {
        assert!(Speaker::LowFrequency.is_lfe());
        assert!(Speaker::LowFrequency2.is_lfe());
        assert_eq!(NAMED.iter().filter(|s| s.is_lfe()).count(), 2);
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

mod arrangement {

    use super::super::*;
    use crate::{AmbisonicFormat, AmbisonicOrder, SoundSystem};

    fn arrangement(list: &[Speaker]) -> SpeakerArrangement {
        SpeakerArrangement::new(list.iter().copied()).unwrap()
    }

    /// The count is the list's length, and is never stored separately.
    #[test]
    fn the_count_is_derived_from_the_position_count() {
        let a = arrangement(&[Speaker::FrontLeft, Speaker::FrontRight]);
        assert_eq!(a.channels(), ChannelCount::STEREO);
        assert_eq!(a.as_slice().len(), 2);
    }

    /// An empty arrangement is a real answer (a disabled bus), not a failure.
    #[test]
    fn an_empty_arrangement_is_an_empty_count() {
        let a = arrangement(&[]);
        assert_eq!(a.channels(), ChannelCount::EMPTY);
        assert_eq!(a.lfe_index(), None);
    }

    /// A named speaker twice is refused with the speaker; `Unassigned` and each
    /// distinct `Unknown` repeat freely, and the same `Unknown` twice is one
    /// position twice.
    #[test]
    fn a_named_speaker_may_not_repeat_and_unassigned_may() {
        use Speaker::*;
        assert_eq!(
            SpeakerArrangement::new([FrontLeft, FrontRight, FrontLeft]),
            Err(SpeakerArrangementError::Duplicate(FrontLeft))
        );
        assert_eq!(
            SpeakerArrangement::new([LowFrequency, LowFrequency]),
            Err(SpeakerArrangementError::Duplicate(LowFrequency))
        );
        assert!(SpeakerArrangement::new([Unassigned; 16]).is_ok());
        assert!(SpeakerArrangement::new([Unknown(1), Unknown(2), FrontLeft, Unknown(1)]).is_ok());
    }

    /// At a format boundary a repeated named speaker becomes `Unassigned` in
    /// its later slot and the rest of the map keeps its speakers and slots.
    #[test]
    fn a_format_boundary_unassigns_a_repeat_and_keeps_the_rest() {
        use Speaker::*;
        let s = SpeakerArrangement::from_format([
            FrontLeft,
            FrontRight,
            FrontLeft,
            FrontCenter,
            FrontRight,
        ])
        .unwrap();
        assert_eq!(
            s.as_slice(),
            &[FrontLeft, FrontRight, Unassigned, FrontCenter, Unassigned]
        );
        let clean =
            SpeakerArrangement::from_format([FrontLeft, Unassigned, Unknown(7), Unassigned])
                .unwrap();
        assert_eq!(
            clean.as_slice(),
            &[FrontLeft, Unassigned, Unknown(7), Unassigned]
        );
    }

    /// An arrangement holds sixty-four channels: `new` and the serde path build a list
    /// of 64 and refuse 65 with its count, and a format boundary reports a 65-wide
    /// map as no arrangement rather than truncating it.
    #[test]
    fn an_arrangement_holds_sixty_four_speakers_and_refuses_more() {
        let sixty_four = [Speaker::Unassigned; 64];
        let sixty_five = [Speaker::Unassigned; 65];
        assert_eq!(
            SpeakerArrangement::new(sixty_four)
                .unwrap()
                .channels()
                .count(),
            64
        );
        let refused = SpeakerArrangementError::TooWide { width: 65 };
        assert_eq!(SpeakerArrangement::new(sixty_five), Err(refused));
        assert_eq!(
            SpeakerArrangement::try_from(sixty_five.to_vec()),
            Err(refused),
            "the wire path agrees with `new`"
        );
        assert_eq!(
            SpeakerArrangement::new([Speaker::Unassigned; 100]),
            Err(SpeakerArrangementError::TooWide { width: 100 })
        );
        assert_eq!(
            SpeakerArrangement::from_format(sixty_four).map(|s| s.channels().count()),
            Some(64)
        );
        assert_eq!(SpeakerArrangement::from_format(sixty_five), None);
        assert_eq!(
            SpeakerArrangement::from_format([Speaker::FrontLeft; 65]),
            None
        );
    }

    /// The slots past the length do not leak into equality or hash: a list is
    /// the same however it was built.
    #[test]
    fn spare_slots_are_canonical() {
        use Speaker::*;
        let a = arrangement(&[FrontRight, FrontLeft]);
        assert_ne!(a, arrangement(&[FrontRight, FrontLeft, Unassigned]));
        assert_eq!(arrangement(&[]), SpeakerArrangement::EMPTY);
        assert_eq!(arrangement(&[FrontCenter]), SpeakerArrangement::MONO);
        assert_eq!(
            arrangement(&[FrontLeft, FrontRight]),
            SpeakerArrangement::STEREO
        );
        let mut hashes = std::collections::HashSet::new();
        hashes.insert(a);
        assert!(hashes.contains(&arrangement(&[FrontRight, FrontLeft])));
    }

    /// An ambisonic format is at most seventh order, so none is wider than an
    /// arrangement holds, and the seventh is exactly as wide.
    #[test]
    fn no_ambisonic_format_is_wider_than_an_arrangement() {
        for order in 0..=7u8 {
            let format = AmbisonicFormat::ambix(AmbisonicOrder::new(order).unwrap());
            assert!(format.channels().count() <= MAX_CHANNELS);
        }
        assert_eq!(AmbisonicOrder::MAX.channels().count(), MAX_CHANNELS);
        assert!(AmbisonicOrder::new(8).is_none());
    }

    /// The default 5.1 puts the LFE at index 3, pinned as an absolute index
    /// (the number a downmix skips) rather than through `lfe_index` alone.
    #[test]
    fn the_default_51_order_puts_lfe_at_index_three() {
        let a = SoundSystem::Surround51.arrangement();
        assert_eq!(
            a.as_slice(),
            &[
                Speaker::FrontLeft,
                Speaker::FrontRight,
                Speaker::FrontCenter,
                Speaker::LowFrequency,
                Speaker::SideLeft,
                Speaker::SideRight,
            ]
        );
        assert_eq!(a.lfe_index().map(ChannelIndex::get), Some(3));
    }

    /// 7.1 extends 5.1 without moving its prefix; 7.1.4 extends 7.1 with the
    /// four heights.
    #[test]
    fn the_default_orders_extend_each_other() {
        let five = SoundSystem::Surround51.arrangement();
        let seven = SoundSystem::Surround71.arrangement();
        let atmos = SoundSystem::Surround714.arrangement();
        assert_eq!(&seven.as_slice()[..6], five.as_slice());
        assert_eq!(
            &seven.as_slice()[6..],
            &[Speaker::BackLeft, Speaker::BackRight]
        );
        assert_eq!(&atmos.as_slice()[..8], seven.as_slice());
        assert_eq!(
            &atmos.as_slice()[8..],
            &[
                Speaker::TopFrontLeft,
                Speaker::TopFrontRight,
                Speaker::TopBackLeft,
                Speaker::TopBackRight
            ]
        );
    }

    /// An unassigned list is counted, named, and not any placed speaker.
    #[test]
    fn unassigned_channels_are_counted_named_and_unplaced() {
        let d = arrangement(&[Speaker::Unassigned; 6]);
        assert_eq!(d.channels().count(), 6);
        assert!(d.is_unassigned() && d.is_fully_named());
        assert_eq!(d.index_of(Speaker::FrontCenter), None);
        assert!(!SoundSystem::Surround51.arrangement().is_unassigned());
        assert!(!SpeakerArrangement::EMPTY.is_unassigned());
        assert!(!arrangement(&[Speaker::Unassigned, Speaker::Unknown(1)]).is_unassigned());
        assert!(!arrangement(&[Speaker::Unassigned, Speaker::Unknown(1)]).is_fully_named());
    }

    /// An unknown position keeps its slot instead of collapsing the list.
    #[test]
    fn an_unknown_position_holds_its_channel_slot() {
        let a = arrangement(&[
            Speaker::FrontLeft,
            Speaker::Unknown(4242),
            Speaker::FrontRight,
        ]);
        assert_eq!(a.channels(), ChannelCount::from(3));
        assert_eq!(
            a.index_of(Speaker::FrontRight).map(ChannelIndex::get),
            Some(2),
            "the channel after an unknown one must keep its own index"
        );
        assert!(!a.is_fully_named());
    }

    /// A speaker this bus does not carry is absent, not index 0.
    #[test]
    fn a_missing_speaker_has_no_index() {
        let a = SoundSystem::Stereo.arrangement();
        assert_eq!(a.index_of(Speaker::LowFrequency), None);
        assert_eq!(
            a.index_of(Speaker::FrontLeft).map(ChannelIndex::get),
            Some(0)
        );
    }

    /// The wire form is the list: it round-trips, including an unknown position, and a
    /// document naming a speaker twice is refused.
    #[cfg(feature = "serde")]
    #[test]
    fn an_arrangement_survives_a_serde_round_trip_and_refuses_a_duplicate() {
        let original = arrangement(&[
            Speaker::FrontLeft,
            Speaker::Unknown(4242),
            Speaker::LowFrequency,
        ]);
        crate::contract::check_round_trip(
            &original,
            r#"["FrontLeft",{"Unknown":4242},"LowFrequency"]"#,
        );
        assert!(
            serde_json::from_str::<SpeakerArrangement>(r#"["FrontLeft","FrontLeft"]"#).is_err()
        );
    }

    /// The wire path agrees with `new`: sixty-four speakers decode and sixty-five are
    /// refused, and the wire form is the list.
    #[cfg(feature = "serde")]
    #[test]
    fn the_wire_path_refuses_a_sixty_fifth_speaker() {
        let sixty_four = format!("[{}]", vec!["\"Unassigned\""; 64].join(","));
        let sixty_five = format!("[{}]", vec!["\"Unassigned\""; 65].join(","));
        let decoded: SpeakerArrangement = serde_json::from_str(&sixty_four).unwrap();
        assert_eq!(decoded.channels().count(), 64);
        assert_eq!(serde_json::to_string(&decoded).unwrap(), sixty_four);
        let refused = serde_json::from_str::<SpeakerArrangement>(&sixty_five).unwrap_err();
        assert!(refused.to_string().contains("65 channels"), "{refused}");
    }
}
