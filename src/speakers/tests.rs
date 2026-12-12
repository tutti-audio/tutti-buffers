mod speaker {

    use super::super::*;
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

mod topology {

    use super::super::*;
    use crate::{AmbisonicNormalization, AmbisonicOrder, AmbisonicOrdering, Bed};

    fn topology(list: &[Speaker]) -> ChannelTopology {
        ChannelTopology::new(list.iter().copied()).unwrap()
    }

    /// The width is the list's length, and is never stored separately.
    #[test]
    fn the_width_is_derived_from_the_position_count() {
        let t = topology(&[Speaker::FrontLeft, Speaker::FrontRight]);
        assert_eq!(t.width(), ChannelLayout::STEREO);
        assert_eq!(t.positions().unwrap().len(), 2);
    }

    /// An ambisonic set's width is (order + 1)², from its format alone.
    #[test]
    fn an_ambisonic_width_is_derived_from_its_order() {
        for (order, width) in [(0u8, 1u16), (1, 4), (2, 9), (3, 16)] {
            let t =
                ChannelTopology::from(AmbisonicFormat::ambix(AmbisonicOrder::new(order).unwrap()));
            assert_eq!(t.width().count(), usize::from(width));
            assert_eq!(t.positions(), None);
        }
    }

    /// An empty topology is a real answer (a disabled bus), not a failure.
    #[test]
    fn an_empty_topology_is_an_empty_width() {
        let t = topology(&[]);
        assert_eq!(t.width(), ChannelLayout::EMPTY);
        assert_eq!(t.lfe_index(), None);
    }

    /// A named speaker twice is refused with the speaker; `Unassigned` and each
    /// distinct `Unknown` repeat freely, and the same `Unknown` twice is one
    /// position twice.
    #[test]
    fn a_named_speaker_may_not_repeat_and_unassigned_may() {
        use Speaker::*;
        assert_eq!(
            Speakers::new([FrontLeft, FrontRight, FrontLeft]),
            Err(TopologyError::Duplicate(FrontLeft))
        );
        assert_eq!(
            Speakers::new([LowFrequency, LowFrequency]),
            Err(TopologyError::Duplicate(LowFrequency))
        );
        assert!(Speakers::new([Unassigned; 16]).is_ok());
        assert!(Speakers::new([Unknown(1), Unknown(2), FrontLeft, Unknown(1)]).is_ok());
    }

    /// At a format boundary a repeated named speaker becomes `Unassigned` in
    /// its later slot and the rest of the map keeps its speakers and slots.
    #[test]
    fn a_format_boundary_unassigns_a_repeat_and_keeps_the_rest() {
        use Speaker::*;
        let s = Speakers::from_format([FrontLeft, FrontRight, FrontLeft, FrontCenter, FrontRight])
            .unwrap();
        assert_eq!(
            s.as_slice(),
            &[FrontLeft, FrontRight, Unassigned, FrontCenter, Unassigned]
        );
        let clean = Speakers::from_format([FrontLeft, Unassigned, Unknown(7), Unassigned]).unwrap();
        assert_eq!(
            clean.as_slice(),
            &[FrontLeft, Unassigned, Unknown(7), Unassigned]
        );
    }

    /// A topology holds sixteen channels: `new` and the serde path build a list
    /// of 16 and refuse 17 with its width, and a format boundary reports a 17-wide
    /// map as no topology rather than truncating it.
    #[test]
    fn a_topology_holds_sixteen_speakers_and_refuses_more() {
        let sixteen = [Speaker::Unassigned; 16];
        let seventeen = [Speaker::Unassigned; 17];
        assert_eq!(Speakers::new(sixteen).unwrap().len(), 16);
        assert_eq!(
            ChannelTopology::new(sixteen).ok(),
            ChannelTopology::unassigned(ChannelLayout::from(16u16))
        );
        let refused = TopologyError::TooWide { width: 17 };
        assert_eq!(Speakers::new(seventeen), Err(refused));
        assert_eq!(ChannelTopology::new(seventeen), Err(refused));
        assert_eq!(
            Speakers::try_from(seventeen.to_vec()),
            Err(refused),
            "the wire path agrees with `new`"
        );
        assert_eq!(
            Speakers::new([Speaker::Unassigned; 40]),
            Err(TopologyError::TooWide { width: 40 })
        );
        assert_eq!(Speakers::from_format(sixteen).map(|s| s.len()), Some(16));
        assert_eq!(Speakers::from_format(seventeen), None);
        assert_eq!(Speakers::from_format([Speaker::FrontLeft; 17]), None);
    }

    /// The slots past the length do not leak into equality or hash: a list is
    /// the same however it was built.
    #[test]
    fn spare_slots_are_canonical() {
        use Speaker::*;
        let a = topology(&[FrontRight, FrontLeft]);
        assert_ne!(a, topology(&[FrontRight, FrontLeft, Unassigned]));
        assert_eq!(topology(&[]), ChannelTopology::EMPTY);
        assert_eq!(
            ChannelTopology::unassigned(ChannelLayout::STEREO),
            ChannelTopology::new([Unassigned, Unassigned]).ok()
        );
        assert_eq!(topology(&[FrontCenter]), ChannelTopology::MONO);
        assert_eq!(topology(&[FrontLeft, FrontRight]), ChannelTopology::STEREO);
        let mut hashes = std::collections::HashSet::new();
        hashes.insert(a);
        assert!(hashes.contains(&topology(&[FrontRight, FrontLeft])));
    }

    /// An ambisonic format is at most third order, so none is wider than a
    /// topology holds; every bed fits too.
    #[test]
    fn no_ambisonic_format_or_bed_is_wider_than_a_topology() {
        for order in 0..=3u8 {
            let format = AmbisonicFormat::ambix(AmbisonicOrder::new(order).unwrap());
            assert!(ChannelTopology::from(format).width().count() <= MAX_CHANNELS);
        }
        assert!(AmbisonicOrder::new(4).is_none());
        for bed in Bed::ALL {
            assert_eq!(bed.topology().width(), bed.width());
        }
    }

    /// A width past [`MAX_CHANNELS`] has no topology from the width-only
    /// constructor, and sixteen is the widest that has one.
    #[test]
    fn a_width_past_the_cap_has_no_topology() {
        for width in [17u16, 32, u16::MAX] {
            let w = ChannelLayout::from(width);
            assert_eq!(ChannelTopology::unassigned(w), None, "{width}");
            assert_eq!(Speakers::unassigned(w), None, "{width}");
        }
        let sixteen = ChannelLayout::from(16u16);
        assert_eq!(
            ChannelTopology::unassigned(sixteen).unwrap().width(),
            sixteen
        );
    }

    /// The default 5.1 puts the LFE at index 3, pinned as an absolute index
    /// (the number the downmix skips) rather than through `lfe_index` alone.
    #[test]
    fn the_default_51_order_puts_lfe_at_index_three() {
        let t = crate::Bed::Surround51.topology();
        assert_eq!(
            t.positions().unwrap(),
            &[
                Speaker::FrontLeft,
                Speaker::FrontRight,
                Speaker::FrontCenter,
                Speaker::LowFrequency,
                Speaker::SideLeft,
                Speaker::SideRight,
            ]
        );
        assert_eq!(t.lfe_index().map(ChannelIndex::get), Some(3));
    }

    /// 7.1 extends 5.1 without moving its prefix; 7.1.4 extends 7.1 with the
    /// four heights.
    #[test]
    fn the_default_orders_extend_each_other() {
        let five = crate::Bed::Surround51.topology();
        let seven = crate::Bed::Surround71.topology();
        let atmos = crate::Bed::Surround714.topology();
        assert_eq!(&seven.positions().unwrap()[..6], five.positions().unwrap());
        assert_eq!(
            &seven.positions().unwrap()[6..],
            &[Speaker::BackLeft, Speaker::BackRight]
        );
        assert_eq!(&atmos.positions().unwrap()[..8], seven.positions().unwrap());
        assert_eq!(
            &atmos.positions().unwrap()[8..],
            &[
                Speaker::TopFrontLeft,
                Speaker::TopFrontRight,
                Speaker::TopBackLeft,
                Speaker::TopBackRight
            ]
        );
    }

    /// Unassigned channels are explicit: the right count, named, and not any
    /// placed speaker.
    #[test]
    fn unassigned_channels_are_counted_named_and_unplaced() {
        let d = ChannelTopology::unassigned(ChannelLayout::from(6u16)).unwrap();
        assert_eq!(d.width().count(), 6);
        assert!(d.is_unassigned() && d.is_fully_named());
        assert_eq!(d.index_of(Speaker::FrontCenter), None);
        assert!(!Bed::Surround51.topology().is_unassigned());
        assert!(
            !ChannelTopology::unassigned(ChannelLayout::EMPTY)
                .unwrap()
                .is_unassigned()
        );
        assert!(!topology(&[Speaker::Unassigned, Speaker::Unknown(1)]).is_unassigned());
        assert!(!topology(&[Speaker::Unassigned, Speaker::Unknown(1)]).is_fully_named());
    }

    /// An unknown position keeps its slot instead of collapsing the list.
    #[test]
    fn an_unknown_position_holds_its_channel_slot() {
        let t = topology(&[
            Speaker::FrontLeft,
            Speaker::Unknown(4242),
            Speaker::FrontRight,
        ]);
        assert_eq!(t.width(), ChannelLayout::from(3u16));
        assert_eq!(
            t.index_of(Speaker::FrontRight).map(ChannelIndex::get),
            Some(2),
            "the channel after an unknown one must keep its own index"
        );
        assert!(!t.is_fully_named());
    }

    /// An ambisonic set has no speaker lookups, no LFE, and nothing unknown.
    #[test]
    fn an_ambisonic_set_answers_no_speaker_question() {
        let t = ChannelTopology::from(AmbisonicFormat::new(
            AmbisonicOrder::new(1).unwrap(),
            AmbisonicOrdering::Acn,
            AmbisonicNormalization::N3d,
        ));
        assert_eq!(t.index_of(Speaker::FrontLeft), None);
        assert_eq!(t.lfe_index(), None);
        assert!(t.is_fully_named() && !t.is_unassigned());
        assert_eq!(
            t.ambisonic().unwrap().normalization(),
            AmbisonicNormalization::N3d
        );
        assert_eq!(topology(&[Speaker::FrontLeft]).ambisonic(), None);
    }

    /// A speaker this bus does not carry is absent, not index 0.
    #[test]
    fn a_missing_speaker_has_no_index() {
        let t = Bed::Stereo.topology();
        assert_eq!(t.index_of(Speaker::LowFrequency), None);
        assert_eq!(
            t.index_of(Speaker::FrontLeft).map(ChannelIndex::get),
            Some(0)
        );
    }

    /// A topology survives a serde round trip, including an unknown position
    /// and an ambisonic set, and a document naming a speaker twice is refused.
    ///
    /// It is a wire path: a topology crosses a process boundary.
    #[cfg(feature = "serde")]
    #[test]
    fn a_topology_survives_a_serde_round_trip_and_refuses_a_duplicate() {
        let original = topology(&[
            Speaker::FrontLeft,
            Speaker::Unknown(4242),
            Speaker::LowFrequency,
        ]);
        crate::contract::check_round_trip(
            &original,
            r#"{"Speakers":["FrontLeft",{"Unknown":4242},"LowFrequency"]}"#,
        );
        crate::contract::check_round_trip(
            &ChannelTopology::from(AmbisonicFormat::ambix(AmbisonicOrder::new(1).unwrap())),
            r#"{"Ambisonic":{"order":1,"ordering":"Acn","normalization":"Sn3d"}}"#,
        );
        assert!(
            serde_json::from_str::<ChannelTopology>(r#"{"Speakers":["FrontLeft","FrontLeft"]}"#)
                .is_err()
        );
    }

    /// The wire path agrees with `new`: sixteen speakers decode and seventeen are
    /// refused, and the wire form is the list.
    #[cfg(feature = "serde")]
    #[test]
    fn the_wire_path_refuses_a_seventeenth_speaker() {
        let sixteen = format!("[{}]", vec!["\"Unassigned\""; 16].join(","));
        let seventeen = format!("[{}]", vec!["\"Unassigned\""; 17].join(","));
        let decoded: Speakers = serde_json::from_str(&sixteen).unwrap();
        assert_eq!(decoded.len(), 16);
        assert_eq!(serde_json::to_string(&decoded).unwrap(), sixteen);
        let refused = serde_json::from_str::<Speakers>(&seventeen).unwrap_err();
        assert!(refused.to_string().contains("17 channels"), "{refused}");
    }
}

mod channel_set {

    use super::super::*;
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
            assert_eq!(t.width().count(), usize::from(width));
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

mod bed {

    use super::super::*;

    /// A BS.2051 loudspeaker label's nominal position, from Table 1: the layer
    /// letter gives the elevation (`M` 0, `U` +30, `B` -30) and the signed
    /// number the azimuth in degrees.
    fn table_1(label: &str) -> Direction {
        let layer = label.as_bytes()[0];
        let sign = match label.as_bytes()[1] {
            b'+' => 1.0,
            b'-' => -1.0,
            other => panic!("label {label} has sign {other}"),
        };
        let azimuth: f64 = label[2..].parse().expect("an azimuth in degrees");
        let elevation = match layer {
            b'M' => 0.0,
            b'U' => 30.0,
            b'B' => -30.0,
            other => panic!("label {label} has layer {other}"),
        };
        Direction::new(
            Azimuth::new(sign * azimuth),
            Elevation::new(elevation).unwrap(),
        )
    }

    /// Every row of every bed is at the nominal figure of its own label.
    #[test]
    fn every_row_is_at_its_labels_table_1_figure() {
        for bed in Bed::ALL {
            for row in bed.rows() {
                match row.direction {
                    Some(figure) => assert_eq!(
                        figure,
                        table_1(row.label),
                        "{bed:?} {:?} labelled {}",
                        row.speaker,
                        row.label
                    ),
                    None => assert_eq!(row.label, "LFE1", "{bed:?} {:?}", row.speaker),
                }
            }
        }
    }

    /// The rows read as BS.2051's systems, written out per bed from Tables 3, 4,
    /// 5, 6, 12 and this crate's convention: the speaker and its label, in channel
    /// order.
    #[test]
    fn each_bed_is_its_systems_loudspeaker_list() {
        use Speaker::*;
        let spec: [(Bed, &[(Speaker, &str)]); 11] = [
            (Bed::Mono, &[(FrontCenter, "M+000")]),
            (Bed::Stereo, &[(FrontLeft, "M+030"), (FrontRight, "M-030")]),
            (
                Bed::Quad,
                &[
                    (FrontLeft, "M+045"),
                    (FrontRight, "M-045"),
                    (BackLeft, "M+135"),
                    (BackRight, "M-135"),
                ],
            ),
            (
                Bed::Surround50,
                &[
                    (FrontLeft, "M+030"),
                    (FrontRight, "M-030"),
                    (FrontCenter, "M+000"),
                    (SideLeft, "M+110"),
                    (SideRight, "M-110"),
                ],
            ),
            (
                Bed::Surround51,
                &[
                    (FrontLeft, "M+030"),
                    (FrontRight, "M-030"),
                    (FrontCenter, "M+000"),
                    (LowFrequency, "LFE1"),
                    (SideLeft, "M+110"),
                    (SideRight, "M-110"),
                ],
            ),
            (
                Bed::Surround70,
                &[
                    (FrontLeft, "M+030"),
                    (FrontRight, "M-030"),
                    (FrontCenter, "M+000"),
                    (SideLeft, "M+090"),
                    (SideRight, "M-090"),
                    (BackLeft, "M+135"),
                    (BackRight, "M-135"),
                ],
            ),
            (
                Bed::Surround71,
                &[
                    (FrontLeft, "M+030"),
                    (FrontRight, "M-030"),
                    (FrontCenter, "M+000"),
                    (LowFrequency, "LFE1"),
                    (SideLeft, "M+090"),
                    (SideRight, "M-090"),
                    (BackLeft, "M+135"),
                    (BackRight, "M-135"),
                ],
            ),
            (
                Bed::Surround512,
                &[
                    (FrontLeft, "M+030"),
                    (FrontRight, "M-030"),
                    (FrontCenter, "M+000"),
                    (LowFrequency, "LFE1"),
                    (SideLeft, "M+110"),
                    (SideRight, "M-110"),
                    (TopFrontLeft, "U+030"),
                    (TopFrontRight, "U-030"),
                ],
            ),
            (
                Bed::Surround514,
                &[
                    (FrontLeft, "M+030"),
                    (FrontRight, "M-030"),
                    (FrontCenter, "M+000"),
                    (LowFrequency, "LFE1"),
                    (SideLeft, "M+110"),
                    (SideRight, "M-110"),
                    (TopFrontLeft, "U+030"),
                    (TopFrontRight, "U-030"),
                    (TopBackLeft, "U+110"),
                    (TopBackRight, "U-110"),
                ],
            ),
            (
                Bed::Surround712,
                &[
                    (FrontLeft, "M+030"),
                    (FrontRight, "M-030"),
                    (FrontCenter, "M+000"),
                    (LowFrequency, "LFE1"),
                    (SideLeft, "M+090"),
                    (SideRight, "M-090"),
                    (BackLeft, "M+135"),
                    (BackRight, "M-135"),
                    (TopFrontLeft, "U+045"),
                    (TopFrontRight, "U-045"),
                ],
            ),
            (
                Bed::Surround714,
                &[
                    (FrontLeft, "M+030"),
                    (FrontRight, "M-030"),
                    (FrontCenter, "M+000"),
                    (LowFrequency, "LFE1"),
                    (SideLeft, "M+090"),
                    (SideRight, "M-090"),
                    (BackLeft, "M+135"),
                    (BackRight, "M-135"),
                    (TopFrontLeft, "U+045"),
                    (TopFrontRight, "U-045"),
                    (TopBackLeft, "U+135"),
                    (TopBackRight, "U-135"),
                ],
            ),
        ];
        assert_eq!(spec.map(|(bed, _)| bed), Bed::ALL);
        for (bed, list) in spec {
            let rows: Vec<(Speaker, &str)> =
                bed.rows().iter().map(|r| (r.speaker, r.label)).collect();
            assert_eq!(rows, list, "{bed:?}");
            let speakers: Vec<Speaker> = list.iter().map(|&(s, _)| s).collect();
            assert_eq!(bed.topology().positions().unwrap(), speakers, "{bed:?}");
            assert_eq!(bed.width().count(), list.len());
        }
    }

    /// The same speaker sits at two angles in two beds, which is why positions
    /// are per bed.
    #[test]
    fn the_surround_pair_is_110_in_five_one_and_90_in_seven_one() {
        let az = |bed: Bed, speaker| bed.direction(speaker).unwrap().azimuth.get();
        assert_eq!(az(Bed::Surround51, Speaker::SideLeft), 110.0);
        assert_eq!(az(Bed::Surround71, Speaker::SideLeft), 90.0);
        assert_eq!(az(Bed::Surround71, Speaker::BackLeft), 135.0);
        assert_eq!(az(Bed::Surround71, Speaker::SideRight), -90.0);
        assert_eq!(az(Bed::Surround514, Speaker::TopBackLeft), 110.0);
        assert_eq!(az(Bed::Surround714, Speaker::TopBackLeft), 135.0);
        assert_eq!(az(Bed::Surround512, Speaker::TopFrontLeft), 30.0);
        assert_eq!(az(Bed::Surround712, Speaker::TopFrontLeft), 45.0);
        assert_eq!(az(Bed::Quad, Speaker::FrontLeft), 45.0);
        assert_eq!(az(Bed::Quad, Speaker::BackRight), -135.0);
        assert_eq!(az(Bed::Mono, Speaker::FrontCenter), 0.0);
    }

    /// The heights are at +30 and nothing is below the plane.
    #[test]
    fn the_upper_layer_is_at_thirty_degrees_of_elevation() {
        let top = Bed::Surround714.direction(Speaker::TopFrontLeft).unwrap();
        assert_eq!(top.elevation.get(), 30.0);
        let floor = Bed::Surround714.direction(Speaker::FrontLeft).unwrap();
        assert_eq!(floor.elevation.get(), 0.0);
    }

    /// The LFE has no direction, and neither has a speaker the bed lacks.
    #[test]
    fn the_lfe_and_an_absent_speaker_have_no_direction() {
        assert_eq!(Bed::Surround51.direction(Speaker::LowFrequency), None);
        assert_eq!(Bed::Surround51.label(Speaker::LowFrequency), Some("LFE1"));
        assert_eq!(Bed::Stereo.direction(Speaker::FrontCenter), None);
        assert_eq!(Bed::Stereo.label(Speaker::FrontCenter), None);
        assert_eq!(Bed::Quad.direction(Speaker::SideLeft), None);
        assert_eq!(Bed::Surround50.direction(Speaker::LowFrequency), None);
    }

    /// A bed's own topology is that bed, and a plugin's or file's other spelling
    /// of a quad or 5.1 is the same bed.
    #[test]
    fn a_topology_is_a_bed_up_to_a_side_back_counterpart() {
        use Speaker::*;
        for bed in Bed::ALL {
            assert_eq!(Bed::from_topology(&bed.topology()), Some(bed));
        }
        let t = |list: &[Speaker]| ChannelTopology::new(list.iter().copied()).unwrap();
        assert_eq!(
            Bed::from_topology(&t(&[FrontLeft, FrontRight, SideLeft, SideRight])),
            Some(Bed::Quad)
        );
        assert_eq!(
            Bed::from_topology(&t(&[FrontLeft, FrontRight, BackLeft, BackRight])),
            Some(Bed::Quad)
        );
        assert_eq!(
            Bed::from_topology(&t(&[
                FrontLeft,
                FrontRight,
                FrontCenter,
                LowFrequency,
                BackLeft,
                BackRight
            ])),
            Some(Bed::Surround51)
        );
    }

    /// The match is of the speaker set: WAVE's 7.1 order (the backs before the
    /// sides) is the 7.1 bed, and so is a reordered stereo pair.
    #[test]
    fn a_bed_is_matched_whatever_the_order() {
        use Speaker::*;
        let wav_order = ChannelTopology::new([
            FrontLeft,
            FrontRight,
            FrontCenter,
            LowFrequency,
            BackLeft,
            BackRight,
            SideLeft,
            SideRight,
        ])
        .unwrap();
        assert_eq!(Bed::from_topology(&wav_order), Some(Bed::Surround71));
        let swapped = ChannelTopology::new([FrontRight, FrontLeft]).unwrap();
        assert_eq!(Bed::from_topology(&swapped), Some(Bed::Stereo));
    }

    /// A quad or a 5.1 written with both spellings of its surround pair (a back
    /// left and a side right) is still that bed: each channel is one row's own
    /// spelling or its counterpart, once.
    #[test]
    fn mixed_spellings_of_a_pair_match_the_bed() {
        use Speaker::*;
        let t = |list: &[Speaker]| ChannelTopology::new(list.iter().copied()).unwrap();
        assert_eq!(
            Bed::from_topology(&t(&[FrontLeft, FrontRight, BackLeft, SideRight])),
            Some(Bed::Quad)
        );
        assert_eq!(
            Bed::from_topology(&t(&[FrontLeft, FrontRight, SideLeft, BackRight])),
            Some(Bed::Quad)
        );
        assert_eq!(
            Bed::from_topology(&t(&[
                FrontLeft,
                FrontRight,
                FrontCenter,
                LowFrequency,
                BackLeft,
                SideRight
            ])),
            Some(Bed::Surround51)
        );
    }

    /// One channel never stands for two rows: a back is no side where the bed
    /// has both pairs, and a counterpart fills only a row the topology lacks.
    #[test]
    fn a_speaker_is_taken_once() {
        use Speaker::*;
        let two_backs = ChannelTopology::new([
            FrontLeft,
            FrontRight,
            FrontCenter,
            LowFrequency,
            BackLeft,
            BackRight,
            Unassigned,
            Unassigned,
        ])
        .unwrap();
        assert_eq!(Bed::from_topology(&two_backs), None);
        // A side and a back for the quad's one back pair: the back row is taken twice.
        let twice = ChannelTopology::new([FrontLeft, FrontRight, BackLeft, SideLeft]).unwrap();
        assert_eq!(Bed::from_topology(&twice), None);
        assert_eq!(
            Bed::from_topology(&ChannelTopology::unassigned(ChannelLayout::STEREO).unwrap()),
            None
        );
        let ambisonic = ChannelTopology::from(crate::AmbisonicFormat::ambix(
            crate::AmbisonicOrder::new(1).unwrap(),
        ));
        assert_eq!(Bed::from_topology(&ambisonic), None);
    }
}
