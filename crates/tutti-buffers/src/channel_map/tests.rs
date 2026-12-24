mod channel_map {

    use super::super::*;
    use crate::{
        AmbisonicNormalization, AmbisonicOrder, AmbisonicOrdering, MAX_CHANNELS, SoundSystem,
        Speaker,
    };

    /// The count is total: a speaker list's length, `(order + 1)²`, or the discrete count.
    #[test]
    fn the_count_is_derived_from_whichever_arm() {
        assert_eq!(ChannelMap::STEREO.channels(), ChannelCount::STEREO);
        assert_eq!(ChannelMap::MONO.channels(), ChannelCount::MONO);
        assert_eq!(ChannelMap::EMPTY.channels(), ChannelCount::EMPTY);
        for (order, count) in [(0u8, 1usize), (1, 4), (2, 9), (3, 16), (7, 64)] {
            let format = AmbisonicFormat::new(
                AmbisonicOrder::new(order).unwrap(),
                AmbisonicOrdering::Acn,
                AmbisonicNormalization::N3d,
            )
            .unwrap();
            assert_eq!(ChannelMap::from(format).channels().count(), count);
        }
        let [zero, second] = [0, 2].map(|order| AmbisonicOrder::new(order).unwrap());
        let horizontal = AmbisonicFormat::fuma_mixed(second, zero).unwrap();
        assert_eq!(ChannelMap::from(horizontal).channels().count(), 5);
        for count in [3u16, 24, u16::MAX] {
            let count = ChannelCount::from(count);
            assert_eq!(ChannelMap::Discrete(count).channels(), count);
        }
    }

    /// The count-to-map function: 1 mono, 2 stereo, 4 quad, 6 5.1, 8 7.1, 12 7.1.4, every other
    /// count discrete, at any width.
    #[test]
    fn default_for_maps_the_six_counts_and_leaves_the_rest_discrete() {
        for (count, system) in [
            (1u16, SoundSystem::Mono),
            (2, SoundSystem::Stereo),
            (4, SoundSystem::Quad),
            (6, SoundSystem::Surround51),
            (8, SoundSystem::Surround71),
            (12, SoundSystem::Surround714),
        ] {
            let map = ChannelMap::default_for(ChannelCount::from(count));
            assert_eq!(map, ChannelMap::from(system), "count {count}");
            assert_eq!(map.channels().count(), usize::from(count));
        }
        for count in [0u16, 3, 5, 7, 9, 10, 11, 13, 16, 17, 32, u16::MAX] {
            let count = ChannelCount::from(count);
            assert_eq!(
                ChannelMap::default_for(count),
                ChannelMap::Discrete(count),
                "{count:?}"
            );
        }
    }

    /// The named constants are the arrangements they say.
    #[test]
    fn the_named_maps_are_their_speakers() {
        assert_eq!(
            ChannelMap::MONO,
            ChannelMap::Speakers(SpeakerArrangement::new([Speaker::FrontCenter]).unwrap())
        );
        assert_eq!(
            ChannelMap::from(SoundSystem::Stereo),
            ChannelMap::STEREO,
            "a stereo pair is the stereo system"
        );
        assert!(MAX_CHANNELS >= SoundSystem::Surround714.channels().count());
    }

    /// The wire form round-trips each arm, and refuses a speaker named twice.
    #[cfg(feature = "serde")]
    #[test]
    fn the_wire_form_round_trips_every_arm_and_refuses_a_duplicate() {
        crate::contract::check_round_trip(
            &ChannelMap::Speakers(
                SpeakerArrangement::new([
                    Speaker::FrontLeft,
                    Speaker::Unknown(4242),
                    Speaker::LowFrequency,
                ])
                .unwrap(),
            ),
            r#"{"Speakers":["FrontLeft",{"Unknown":4242},"LowFrequency"]}"#,
        );
        crate::contract::check_round_trip(
            &ChannelMap::from(AmbisonicFormat::ambix(AmbisonicOrder::new(1).unwrap())),
            r#"{"Ambisonic":{"order":1,"ordering":"Acn","normalization":"Sn3d","vertical_order":1}}"#,
        );
        crate::contract::check_round_trip(
            &ChannelMap::Discrete(ChannelCount::from(24)),
            r#"{"Discrete":24}"#,
        );
        assert!(
            serde_json::from_str::<ChannelMap>(r#"{"Speakers":["FrontLeft","FrontLeft"]}"#)
                .is_err()
        );
    }
}
