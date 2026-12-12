mod wave {
    use super::super::*;
    use crate::I24;
    use crate::{Bed, Speaker};

    const STEREO: ChannelLayout = ChannelLayout::STEREO;

    /// `append` of an interleaved block puts frame `i`, channel `c` at
    /// `channel(c)[i]` and advances the length by the block's frames.
    #[test]
    fn append_deinterleaves_frame_major_samples() {
        let mut w = Wave::<f32>::new(ChannelLayout::STEREO, SampleRate::HZ_48000);
        w.append(Interleaved::new(&[1.0, 2.0, 3.0, 4.0], STEREO).unwrap())
            .unwrap();
        assert_eq!(w.len(), Samples::new(2));
        assert_eq!(w.channel(0).samples(), &[1.0, 3.0]);
        assert_eq!(w.channel(1).samples(), &[2.0, 4.0]);
        assert_eq!((w.at(0, 1), w.at(1, 0)), (3.0, 2.0));
    }

    /// Interleaving a wave's planes and appending the result to a new wave is the
    /// identity, for a format that is not the default.
    #[test]
    fn interleave_then_append_is_identity() {
        let samples: Vec<i16> = (0..30).map(|i| (i * 977 - 12_000) as i16).collect();
        let wave = Wave::from_interleaved(
            SampleRate::HZ_48000,
            Interleaved::new(&samples, ChannelLayout::from(3u16)).unwrap(),
        );
        assert_eq!(wave.layout(), ChannelLayout::from(3u16));
        let mut flat = vec![0i16; samples.len()];
        crate::InterleavedMut::new(&mut flat, wave.layout())
            .unwrap()
            .interleave_from(wave.planes())
            .unwrap();
        assert_eq!(flat, samples);
    }

    /// A block of another width than the wave's is refused and appends nothing.
    #[test]
    fn append_refuses_a_block_of_the_wrong_width() {
        let mut w = Wave::<f32>::new(ChannelLayout::STEREO, SampleRate::HZ_48000);
        let mono = Interleaved::new(&[0.5, 0.25], ChannelLayout::MONO).unwrap();
        assert_eq!(
            w.append(mono),
            Err(BufferError::WidthMismatch {
                src: ChannelLayout::MONO,
                dst: STEREO,
            })
        );
        assert!(w.is_empty());
        assert!(w.channel(0).is_empty());
    }

    /// `append_planes` of a different width is refused too.
    #[test]
    fn append_planes_refuses_the_wrong_width() {
        let mut w = Wave::<f32>::new(ChannelLayout::STEREO, SampleRate::HZ_48000);
        let one = [0.5f32];
        let table = [&one[..]];
        assert!(w.append_planes(Planes::new(&table).unwrap()).is_err());
        assert!(w.is_empty());
    }

    #[test]
    fn zero_rounds_the_duration_to_the_nearest_frame() {
        let w = Wave::<f32>::zero(
            ChannelLayout::MONO,
            SampleRate::new(2.0).unwrap(),
            Seconds::new(0.75),
        );
        assert_eq!(w.len(), Samples::new(2));
        assert!(w.channel(0).iter().all(|&s| s == 0.0));
    }

    /// A wave of an integer format holds that format's silence and values as they
    /// are: nothing converts on the way in.
    #[test]
    fn a_wave_holds_its_format_unconverted() {
        let silent = Wave::<I24>::zero(
            ChannelLayout::STEREO,
            SampleRate::HZ_48000,
            Seconds::new(0.0),
        );
        assert!(silent.is_empty());
        let mut w = Wave::<I24>::new(ChannelLayout::MONO, SampleRate::HZ_48000);
        w.append(
            Interleaved::new(
                &[I24::of(-8_388_608), I24::of(8_388_607)],
                ChannelLayout::MONO,
            )
            .unwrap(),
        )
        .unwrap();
        assert_eq!(w.channel(0).samples(), &[I24::MIN, I24::MAX]);
    }

    /// `channel_mut` writes through to the wave and `planes` reads it back.
    #[test]
    fn channel_mut_writes_through() {
        let mut w = Wave::<f32>::from_mono(SampleRate::HZ_48000, Mono::new(&[0.0, 0.0, 0.0]));
        w.channel_mut(0).samples_mut()[1] = 0.75;
        w.set(0, 2, -0.5);
        assert_eq!(w.planes().plane(0).samples(), &[0.0, 0.75, -0.5]);
    }

    /// A wave built from a count takes `ChannelSet::default_for` and says it
    /// guessed, and one built from a topology keeps it, one channel per speaker,
    /// as stated.
    #[test]
    fn a_count_takes_the_default_layout_and_a_topology_is_kept_as_stated() {
        for n in [1u16, 2, 4, 6, 8, 12] {
            let w = Wave::<f32>::new(ChannelLayout::from(n), SampleRate::HZ_48000);
            assert_eq!(
                w.topology(),
                ChannelSet::default_for(ChannelLayout::from(n)).topology(),
                "{n}"
            );
            assert_eq!(w.placement(), Placement::Default, "{n}");
        }
        for n in [3u16, 5, 7, 16] {
            assert_eq!(
                Wave::<f32>::new(ChannelLayout::from(n), SampleRate::HZ_48000)
                    .topology()
                    .unwrap()
                    .positions()
                    .unwrap(),
                vec![Speaker::Unassigned; usize::from(n)],
                "{n}"
            );
        }
        assert!(
            Wave::<f32>::new(ChannelLayout::EMPTY, SampleRate::HZ_48000)
                .topology()
                .unwrap()
                .positions()
                .unwrap()
                .is_empty()
        );
        assert_eq!(
            Wave::from_mono(SampleRate::HZ_48000, Mono::new(&[0.5f32]))
                .topology()
                .unwrap()
                .positions()
                .unwrap(),
            [Speaker::FrontCenter]
        );
        let quad = Wave::<f32>::with_topology(crate::Bed::Quad.topology(), SampleRate::HZ_48000);
        assert_eq!(quad.layout(), ChannelLayout::QUAD);
        assert_eq!(quad.topology(), Some(crate::Bed::Quad.topology()));
        assert_eq!(quad.placement(), Placement::Stated);
    }

    /// A wave wider than a topology holds keeps its width and has no topology, from
    /// a count and from an explicit placement.
    #[test]
    fn a_wide_wave_keeps_its_width_and_has_no_topology() {
        let w = Wave::<f32>::new(ChannelLayout::from(20u16), SampleRate::HZ_48000);
        assert_eq!(w.layout(), ChannelLayout::from(20u16));
        assert_eq!((w.topology(), w.placement()), (None, Placement::Default));
        let stated = Wave::<f32>::with_placement(
            ChannelSet::unassigned(ChannelLayout::from(40u16)),
            Placement::Stated,
            SampleRate::HZ_48000,
        );
        assert_eq!(
            (stated.layout(), stated.topology()),
            (ChannelLayout::from(40u16), None)
        );
        assert_eq!(stated.placement(), Placement::Stated);
        assert_ne!(
            w,
            Wave::<f32>::new(ChannelLayout::from(21u16), SampleRate::HZ_48000)
        );
    }

    /// A wave with no channels has no planes and refuses every block.
    #[test]
    fn a_wave_without_channels_has_empty_planes() {
        let mut w = Wave::<f32>::new(ChannelLayout::EMPTY, SampleRate::HZ_48000);
        assert_eq!(w.planes().frames(), Samples::ZERO);
        assert!(w.planes_mut().is_empty());
        assert!(
            w.append(Interleaved::new(&[0.0], ChannelLayout::MONO).unwrap())
                .is_err()
        );
    }

    #[test]
    fn duration_is_frames_over_rate() {
        let w = Wave::<f32>::zero(
            ChannelLayout::MONO,
            SampleRate::new(4.0).unwrap(),
            Seconds::new(1.5),
        );
        assert_eq!(w.duration(), Seconds::new(1.5));
    }

    /// Widening an `f32` wave is exact: every sample is `x as f64`, with the same
    /// rate, topology and placement.
    #[test]
    fn widening_an_f32_wave_is_every_sample_as_f64() {
        let mut w32 = Wave::with_topology(crate::Bed::Quad.topology(), SampleRate::HZ_44100);
        w32.append(
            Interleaved::new(
                &[
                    0.1f32,
                    -0.2,
                    0.3,
                    f32::MIN_POSITIVE,
                    1.0e-3,
                    2.0,
                    -3.5,
                    1.0 / 3.0,
                ],
                ChannelLayout::from(4u16),
            )
            .unwrap(),
        )
        .unwrap();
        let w64 = Wave::<f64>::from(&w32);
        assert_eq!(w64.sample_rate(), w32.sample_rate());
        assert_eq!(w64.topology(), w32.topology());
        assert_eq!(w64.placement(), w32.placement());
        assert_eq!(w64.len(), w32.len());
        for c in 0..4 {
            for i in 0..2 {
                assert_eq!(w64.at(c, i), f64::from(w32.at(c, i)));
            }
        }
    }

    /// Mapping a wave applies `f` to every sample and keeps the rate, topology,
    /// placement and length; a cast narrows exactly as the cast does.
    #[test]
    fn mapping_an_f64_wave_with_a_cast_is_every_sample_cast() {
        let mut w64 = Wave::<f64>::with_topology(crate::Bed::Quad.topology(), SampleRate::HZ_48000);
        w64.append(
            Interleaved::new(
                &[0.1f64, -0.2, 1.0 / 3.0, 1.0e-30, 5.5, 7.25, -1.0e10, 0.0],
                ChannelLayout::from(4u16),
            )
            .unwrap(),
        )
        .unwrap();
        let w32 = w64.map(|x| x as f32);
        assert_eq!(w32.sample_rate(), w64.sample_rate());
        assert_eq!(w32.topology(), w64.topology());
        assert_eq!(w32.placement(), w64.placement());
        assert_eq!(w32.len(), w64.len());
        for c in 0..4 {
            for i in 0..2 {
                assert_eq!(w32.at(c, i), w64.at(c, i) as f32);
            }
        }
    }

    /// Equality is samples, rate and speakers: the same wave with its topology
    /// stated or the default for its width is equal, and a different sample, rate or speaker is not.
    #[test]
    fn equality_ignores_where_the_topology_came_from() {
        let stated = || Wave::with_topology(Bed::Mono.topology(), SampleRate::HZ_48000);
        let default = || Wave::<f32>::new(ChannelLayout::MONO, SampleRate::HZ_48000);
        let fill = |mut w: Wave<f32>, v: f32| {
            w.append(Interleaved::new(&[v, 0.5], ChannelLayout::MONO).unwrap())
                .unwrap();
            w
        };
        let (a, b) = (fill(stated(), 0.25), fill(default(), 0.25));
        assert_ne!(a.placement(), b.placement());
        assert_eq!(a, b);
        assert_ne!(a, fill(default(), 0.75), "a sample differs");
        let mut other_rate = Wave::<f32>::new(ChannelLayout::MONO, SampleRate::HZ_44100);
        other_rate
            .append(Interleaved::new(&[0.25, 0.5], ChannelLayout::MONO).unwrap())
            .unwrap();
        assert_ne!(a, other_rate, "the rate differs");
    }

    /// A gain of half an amplitude (in decibels) halves every sample of every channel and leaves
    /// the length, rate and topology alone.
    #[test]
    fn apply_gain_scales_every_sample_by_the_amplitude() {
        let mut w = Wave::from_interleaved(
            SampleRate::HZ_48000,
            Interleaved::new(&[1.0f64, -0.5, 0.25, 0.75], STEREO).unwrap(),
        );
        w.apply_gain(tutti_units::Db::from_amplitude(
            tutti_units::Amplitude::new(0.5),
        ));
        assert_eq!(w.channel(0).samples(), &[0.5, 0.125]);
        assert_eq!(w.channel(1).samples(), &[-0.25, 0.375]);
        assert_eq!(w.len(), Samples::new(2));
    }

    /// A reservation the allocator cannot give is an error and leaves the wave as it was; one it
    /// can give is room for that many more frames.
    #[test]
    fn try_reserve_reports_what_no_allocator_can_give() {
        let mut w = Wave::<f32>::new(ChannelLayout::STEREO, SampleRate::HZ_48000);
        assert!(w.try_reserve(Samples::new(usize::MAX / 2)).is_err());
        assert!(w.is_empty());
        w.try_reserve(Samples::new(64)).unwrap();
        assert!(w.is_empty());
    }
}

mod any_wave {
    use super::super::*;
    use crate::{ChannelLayout, I24, Interleaved};

    fn stereo<S: Sample>(frames: &[S]) -> Wave<S> {
        Wave::from_interleaved(
            SampleRate::HZ_48000,
            Interleaved::new(frames, ChannelLayout::STEREO).unwrap(),
        )
    }

    /// Every variant reports the format of the sample it holds.
    #[test]
    fn format_is_the_samples_format_for_every_variant() {
        macro_rules! check {
        ($($t:ty),*) => {$(
            let any = AnyWave::from(Wave::<$t>::new(ChannelLayout::MONO, SampleRate::HZ_48000));
            assert_eq!(any.format(), <$t as Sample>::FORMAT);
        )*};
    }
        check!(i8, i16, I24, i32, u8, u16, u32, f32, f64);
    }

    /// The shared accessors answer the wrapped wave's.
    #[test]
    fn accessors_answer_the_wrapped_wave() {
        let wave = stereo(&[0.5f32, -0.5, 0.25, -0.25]);
        let any = AnyWave::from(wave.clone());
        assert_eq!(any.layout(), ChannelLayout::STEREO);
        assert_eq!(any.frames(), Samples::new(2));
        assert_eq!(any.sample_rate(), SampleRate::HZ_48000);
        assert_eq!(any.channel_set(), wave.channel_set());
    }

    /// Converting to the held format keeps every sample exactly, and so do the rate and speakers.
    #[test]
    fn into_wave_at_the_held_format_is_the_identity() {
        let wave = stereo(&[i16::MIN, -1, 0, i16::MAX]);
        assert_eq!(AnyWave::from(wave.clone()).into_wave::<i16>(), wave);
    }

    /// Converting to the held format moves the wave: its planes are the same allocation.
    #[test]
    fn into_wave_at_the_held_format_moves_the_planes() {
        let wave = stereo(&[i16::MIN, -1, 0, i16::MAX]);
        let before = wave.channel(0).samples().as_ptr();
        let back = AnyWave::from(wave).into_wave::<i16>();
        assert_eq!(back.channel(0).samples().as_ptr(), before);
    }

    /// A narrowing conversion follows `Sample`'s rule: scale by `2^(n-1)`, round half to even, clip.
    #[test]
    fn into_wave_narrows_by_the_sample_rule() {
        let any = AnyWave::from(stereo(&[1.0f32, -1.0, 0.5, 2.0]));
        let narrow = any.into_wave::<i16>();
        assert_eq!(narrow.channel(0).samples(), &[i16::MAX, 16_384]);
        assert_eq!(narrow.channel(1).samples(), &[i16::MIN, i16::MAX]);
        assert_eq!(narrow.sample_rate(), SampleRate::HZ_48000);
    }

    /// Widening an integer is exact: the value shifts left by the width difference.
    #[test]
    fn into_wave_widens_integers_exactly() {
        let wide = AnyWave::from(stereo(&[0x1234i16, -2])).into_wave::<i32>();
        assert_eq!(wide.channel(0).samples(), &[0x1234_0000]);
        assert_eq!(wide.channel(1).samples(), &[-0x2_0000]);
    }

    /// The exact take names the format held and the format asked for.
    #[test]
    fn a_wrong_exact_take_names_both_formats() {
        let any = AnyWave::from(stereo(&[0.0f32, 0.0]));
        let err = Wave::<i16>::try_from(any.clone()).unwrap_err();
        assert_eq!(
            err,
            TryFromAnyWaveError {
                expected: SampleFormat::I16,
                found: SampleFormat::F32
            }
        );
        assert_eq!(Wave::<f32>::try_from(any).unwrap().len(), Samples::new(1));
    }
}
