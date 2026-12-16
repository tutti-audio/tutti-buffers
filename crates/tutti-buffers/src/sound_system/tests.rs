mod sound_system {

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

    /// Every row of every system is at the nominal figure of its own label.
    #[test]
    fn every_row_is_at_its_labels_table_1_figure() {
        for system in SoundSystem::ALL {
            for row in system.rows() {
                match row.direction {
                    Some(figure) => assert_eq!(
                        figure,
                        table_1(row.label),
                        "{system:?} {:?} labelled {}",
                        row.speaker,
                        row.label
                    ),
                    None => assert_eq!(row.label, "LFE1", "{system:?} {:?}", row.speaker),
                }
            }
        }
    }

    /// The rows read as BS.2051's systems, written out per system from Tables 3, 4,
    /// 5, 6, 12 and this crate's convention: the speaker and its label, in channel
    /// order.
    #[test]
    fn each_bed_is_its_systems_loudspeaker_list() {
        use Speaker::*;
        let spec: [(SoundSystem, &[(Speaker, &str)]); 11] = [
            (SoundSystem::Mono, &[(FrontCenter, "M+000")]),
            (
                SoundSystem::Stereo,
                &[(FrontLeft, "M+030"), (FrontRight, "M-030")],
            ),
            (
                SoundSystem::Quad,
                &[
                    (FrontLeft, "M+045"),
                    (FrontRight, "M-045"),
                    (BackLeft, "M+135"),
                    (BackRight, "M-135"),
                ],
            ),
            (
                SoundSystem::Surround50,
                &[
                    (FrontLeft, "M+030"),
                    (FrontRight, "M-030"),
                    (FrontCenter, "M+000"),
                    (SideLeft, "M+110"),
                    (SideRight, "M-110"),
                ],
            ),
            (
                SoundSystem::Surround51,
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
                SoundSystem::Surround70,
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
                SoundSystem::Surround71,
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
                SoundSystem::Surround512,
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
                SoundSystem::Surround514,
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
                SoundSystem::Surround712,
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
                SoundSystem::Surround714,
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
        assert_eq!(spec.map(|(system, _)| system), SoundSystem::ALL);
        for (system, list) in spec {
            let rows: Vec<(Speaker, &str)> =
                system.rows().iter().map(|r| (r.speaker, r.label)).collect();
            assert_eq!(rows, list, "{system:?}");
            let speakers: Vec<Speaker> = list.iter().map(|&(s, _)| s).collect();
            assert_eq!(system.arrangement().as_slice(), speakers, "{system:?}");
            assert_eq!(system.channels().count(), list.len());
        }
    }

    /// The same speaker sits at two angles in two beds, which is why positions
    /// are per system.
    #[test]
    fn the_surround_pair_is_110_in_five_one_and_90_in_seven_one() {
        let az = |system: SoundSystem, speaker| system.direction(speaker).unwrap().azimuth.get();
        assert_eq!(az(SoundSystem::Surround51, Speaker::SideLeft), 110.0);
        assert_eq!(az(SoundSystem::Surround71, Speaker::SideLeft), 90.0);
        assert_eq!(az(SoundSystem::Surround71, Speaker::BackLeft), 135.0);
        assert_eq!(az(SoundSystem::Surround71, Speaker::SideRight), -90.0);
        assert_eq!(az(SoundSystem::Surround514, Speaker::TopBackLeft), 110.0);
        assert_eq!(az(SoundSystem::Surround714, Speaker::TopBackLeft), 135.0);
        assert_eq!(az(SoundSystem::Surround512, Speaker::TopFrontLeft), 30.0);
        assert_eq!(az(SoundSystem::Surround712, Speaker::TopFrontLeft), 45.0);
        assert_eq!(az(SoundSystem::Quad, Speaker::FrontLeft), 45.0);
        assert_eq!(az(SoundSystem::Quad, Speaker::BackRight), -135.0);
        assert_eq!(az(SoundSystem::Mono, Speaker::FrontCenter), 0.0);
    }

    /// The heights are at +30 and nothing is below the plane.
    #[test]
    fn the_upper_layer_is_at_thirty_degrees_of_elevation() {
        let top = SoundSystem::Surround714
            .direction(Speaker::TopFrontLeft)
            .unwrap();
        assert_eq!(top.elevation.get(), 30.0);
        let floor = SoundSystem::Surround714
            .direction(Speaker::FrontLeft)
            .unwrap();
        assert_eq!(floor.elevation.get(), 0.0);
    }

    /// The LFE has no direction, and neither has a speaker the system lacks.
    #[test]
    fn the_lfe_and_an_absent_speaker_have_no_direction() {
        assert_eq!(
            SoundSystem::Surround51.direction(Speaker::LowFrequency),
            None
        );
        assert_eq!(
            SoundSystem::Surround51.label(Speaker::LowFrequency),
            Some("LFE1")
        );
        assert_eq!(SoundSystem::Stereo.direction(Speaker::FrontCenter), None);
        assert_eq!(SoundSystem::Stereo.label(Speaker::FrontCenter), None);
        assert_eq!(SoundSystem::Quad.direction(Speaker::SideLeft), None);
        assert_eq!(
            SoundSystem::Surround50.direction(Speaker::LowFrequency),
            None
        );
    }

    /// A system's own arrangement is that system, and a plugin's or file's other spelling
    /// of a quad or 5.1 is the same system.
    #[test]
    fn an_arrangement_is_a_system_up_to_a_side_back_counterpart() {
        use Speaker::*;
        for system in SoundSystem::ALL {
            assert_eq!(
                SoundSystem::from_arrangement(&system.arrangement()),
                Some(system)
            );
        }
        let t = |list: &[Speaker]| SpeakerArrangement::new(list.iter().copied()).unwrap();
        assert_eq!(
            SoundSystem::from_arrangement(&t(&[FrontLeft, FrontRight, SideLeft, SideRight])),
            Some(SoundSystem::Quad)
        );
        assert_eq!(
            SoundSystem::from_arrangement(&t(&[FrontLeft, FrontRight, BackLeft, BackRight])),
            Some(SoundSystem::Quad)
        );
        assert_eq!(
            SoundSystem::from_arrangement(&t(&[
                FrontLeft,
                FrontRight,
                FrontCenter,
                LowFrequency,
                BackLeft,
                BackRight
            ])),
            Some(SoundSystem::Surround51)
        );
    }

    /// The match is of the speaker set: WAVE's 7.1 order (the backs before the
    /// sides) is the 7.1 system, and so is a reordered stereo pair.
    #[test]
    fn a_bed_is_matched_whatever_the_order() {
        use Speaker::*;
        let wav_order = SpeakerArrangement::new([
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
        assert_eq!(
            SoundSystem::from_arrangement(&wav_order),
            Some(SoundSystem::Surround71)
        );
        let swapped = SpeakerArrangement::new([FrontRight, FrontLeft]).unwrap();
        assert_eq!(
            SoundSystem::from_arrangement(&swapped),
            Some(SoundSystem::Stereo)
        );
    }

    /// A quad or a 5.1 written with both spellings of its surround pair (a back
    /// left and a side right) is still that system: each channel is one row's own
    /// spelling or its counterpart, once.
    #[test]
    fn mixed_spellings_of_a_pair_match_the_bed() {
        use Speaker::*;
        let t = |list: &[Speaker]| SpeakerArrangement::new(list.iter().copied()).unwrap();
        assert_eq!(
            SoundSystem::from_arrangement(&t(&[FrontLeft, FrontRight, BackLeft, SideRight])),
            Some(SoundSystem::Quad)
        );
        assert_eq!(
            SoundSystem::from_arrangement(&t(&[FrontLeft, FrontRight, SideLeft, BackRight])),
            Some(SoundSystem::Quad)
        );
        assert_eq!(
            SoundSystem::from_arrangement(&t(&[
                FrontLeft,
                FrontRight,
                FrontCenter,
                LowFrequency,
                BackLeft,
                SideRight
            ])),
            Some(SoundSystem::Surround51)
        );
    }

    /// One channel never stands for two rows: a back is no side where the system
    /// has both pairs, and a counterpart fills only a row the topology lacks.
    #[test]
    fn a_speaker_is_taken_once() {
        use Speaker::*;
        let two_backs = SpeakerArrangement::new([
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
        assert_eq!(SoundSystem::from_arrangement(&two_backs), None);
        // A side and a back for the quad's one back pair: the back row is taken twice.
        let twice = SpeakerArrangement::new([FrontLeft, FrontRight, BackLeft, SideLeft]).unwrap();
        assert_eq!(SoundSystem::from_arrangement(&twice), None);
        let unassigned = SpeakerArrangement::new([Unassigned, Unassigned]).unwrap();
        assert_eq!(SoundSystem::from_arrangement(&unassigned), None);
    }

    /// Every system fits an arrangement, and its arrangement is as wide as its table.
    #[test]
    fn every_system_fits_an_arrangement_of_its_own_width() {
        for system in SoundSystem::ALL {
            assert_eq!(system.arrangement().channels(), system.channels());
            assert!(system.channels().count() <= MAX_CHANNELS);
        }
    }
}
