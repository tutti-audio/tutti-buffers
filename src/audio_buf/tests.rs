mod audio_buf {
    use super::super::*;
    use crate::I24;
    use crate::{ChannelMap, Mono, Origin, SoundSystem, Speaker, SpeakerArrangement};

    const STEREO: ChannelCount = ChannelCount::STEREO;

    /// `append` of an interleaved block puts frame `i`, channel `c` at
    /// `channel(c)[i]` and advances the length by the block's frames.
    #[test]
    fn append_deinterleaves_frame_major_samples() {
        let mut w = AudioBuf::<f32>::new(ChannelCount::STEREO, SampleRate::HZ_48000);
        w.append(Interleaved::new(&[1.0, 2.0, 3.0, 4.0], STEREO).unwrap())
            .unwrap();
        assert_eq!(w.frames(), Samples::new(2));
        assert_eq!(w.as_planes().plane(0).samples(), &[1.0, 3.0]);
        assert_eq!(w.as_planes().plane(1).samples(), &[2.0, 4.0]);
        assert_eq!(w.as_planes().plane(1).samples()[0], 2.0);
    }

    /// Interleaving a buffer's planes and appending the result to a new wave is the
    /// identity, for a format that is not the default.
    #[test]
    fn interleave_then_append_is_identity() {
        let samples: Vec<i16> = (0..30).map(|i| (i * 977 - 12_000) as i16).collect();
        let wave = AudioBuf::from_interleaved(
            SampleRate::HZ_48000,
            Interleaved::new(&samples, ChannelCount::from(3u16)).unwrap(),
        );
        assert_eq!(wave.channels(), ChannelCount::from(3u16));
        let mut flat = vec![0i16; samples.len()];
        crate::InterleavedMut::new(&mut flat, wave.channels())
            .unwrap()
            .interleave_from(wave.as_planes())
            .unwrap();
        assert_eq!(flat, samples);
    }

    /// A block of another width than the buffer's is refused and appends nothing.
    #[test]
    fn append_refuses_a_block_of_the_wrong_width() {
        let mut w = AudioBuf::<f32>::new(ChannelCount::STEREO, SampleRate::HZ_48000);
        let mono = Interleaved::new(&[0.5, 0.25], ChannelCount::MONO).unwrap();
        assert_eq!(
            w.append(mono),
            Err(BufferError::WidthMismatch {
                src: ChannelCount::MONO,
                dst: STEREO,
            })
        );
        assert!(w.is_empty());
        assert!(w.as_planes().plane(0).is_empty());
    }

    /// `append_planes` of a different width is refused too.
    #[test]
    fn append_planes_refuses_the_wrong_width() {
        let mut w = AudioBuf::<f32>::new(ChannelCount::STEREO, SampleRate::HZ_48000);
        let one = [0.5f32];
        let mono = Planes::new(&one, ChannelCount::MONO, Samples::new(1)).unwrap();
        assert!(w.append_planes(mono).is_err());
        assert!(w.is_empty());
    }

    #[test]
    fn zero_rounds_the_duration_to_the_nearest_frame() {
        let w = AudioBuf::<f32>::zero(
            ChannelCount::MONO,
            SampleRate::new(2.0).unwrap(),
            Seconds::new(0.75),
        );
        assert_eq!(w.frames(), Samples::new(2));
        assert!(w.as_planes().plane(0).iter().all(|&s| s == 0.0));
    }

    /// A buffer of an integer format holds that format's silence and values as they
    /// are: nothing converts on the way in.
    #[test]
    fn a_wave_holds_its_format_unconverted() {
        let silent = AudioBuf::<I24>::zero(
            ChannelCount::STEREO,
            SampleRate::HZ_48000,
            Seconds::new(0.0),
        );
        assert!(silent.is_empty());
        let mut w = AudioBuf::<I24>::new(ChannelCount::MONO, SampleRate::HZ_48000);
        w.append(
            Interleaved::new(
                &[I24::of(-8_388_608), I24::of(8_388_607)],
                ChannelCount::MONO,
            )
            .unwrap(),
        )
        .unwrap();
        assert_eq!(w.as_planes().plane(0).samples(), &[I24::MIN, I24::MAX]);
    }

    /// `as_planes_mut` writes through to the buffer and `as_planes` reads it back.
    #[test]
    fn the_mutable_planes_write_through() {
        let mut w = AudioBuf::<f32>::from_mono(SampleRate::HZ_48000, Mono::new(&[0.0, 0.0, 0.0]));
        w.as_planes_mut().plane_mut(0).samples_mut()[1] = 0.75;
        w.as_planes_mut().plane_mut(0).samples_mut()[2] = -0.5;
        assert_eq!(w.as_planes().plane(0).samples(), &[0.0, 0.75, -0.5]);
    }

    /// A buffer built from a count takes `ChannelMap::default_for` and says it
    /// guessed, and one built from a spec keeps it, one channel per speaker, as stated.
    #[test]
    fn a_count_takes_the_default_map_and_a_spec_is_kept_as_stated() {
        for n in [1u16, 2, 4, 6, 8, 12, 3, 5, 7, 16, 20, 40] {
            let count = ChannelCount::from(n);
            let w = AudioBuf::<f32>::new(count, SampleRate::HZ_48000);
            assert_eq!(w.spec().channels, ChannelMap::default_for(count), "{n}");
            assert_eq!(w.spec().channels.channels(), count, "{n}");
            assert_eq!(w.channels(), count, "{n}");
            assert_eq!(w.origin(), Origin::Guessed, "{n}");
        }
        assert_eq!(
            AudioBuf::from_mono(SampleRate::HZ_48000, Mono::new(&[0.5f32]))
                .spec()
                .channels,
            ChannelMap::Speakers(SpeakerArrangement::new([Speaker::FrontCenter]).unwrap())
        );
        let quad = AudioBuf::<f32>::with_spec(
            SignalSpec {
                channels: ChannelMap::from(SoundSystem::Quad),
                rate: SampleRate::HZ_48000,
            },
            Origin::Stated,
        );
        assert_eq!(quad.channels(), ChannelCount::QUAD);
        assert_eq!(quad.spec().channels, ChannelMap::from(SoundSystem::Quad));
        assert_eq!(quad.origin(), Origin::Stated);
    }

    /// `from_parts` takes samples and a spec of one width and refuses two.
    #[test]
    fn from_parts_refuses_a_spec_of_another_width() {
        let spec = SignalSpec {
            channels: ChannelMap::STEREO,
            rate: SampleRate::HZ_48000,
        };
        let samples = PlanesBuf::<f32>::zero(ChannelCount::STEREO, Samples::new(3));
        let audio = AudioBuf::from_parts(samples, spec, Origin::Stated).unwrap();
        assert_eq!(audio.frames(), Samples::new(3));
        let (back, back_spec, origin) = audio.into_parts();
        assert_eq!((back_spec, origin), (spec, Origin::Stated));
        assert_eq!(
            AudioBuf::from_parts(
                PlanesBuf::<f32>::zero(ChannelCount::MONO, Samples::new(3)),
                spec,
                Origin::Stated
            )
            .unwrap_err(),
            BufferError::WidthMismatch {
                src: ChannelCount::STEREO,
                dst: ChannelCount::MONO
            }
        );
        assert_eq!(back.frames(), Samples::new(3));
    }

    /// A buffer with no channels has no planes and refuses every block.
    #[test]
    fn a_wave_without_channels_has_empty_planes() {
        let mut w = AudioBuf::<f32>::new(ChannelCount::EMPTY, SampleRate::HZ_48000);
        assert_eq!(w.as_planes().frames(), Samples::ZERO);
        assert!(w.as_planes_mut().is_empty());
        assert!(
            w.append(Interleaved::new(&[0.0], ChannelCount::MONO).unwrap())
                .is_err()
        );
    }

    #[test]
    fn duration_is_frames_over_rate() {
        let w = AudioBuf::<f32>::zero(
            ChannelCount::MONO,
            SampleRate::new(4.0).unwrap(),
            Seconds::new(1.5),
        );
        assert_eq!(w.duration(), Seconds::new(1.5));
    }

    /// A quad buffer whose map was stated.
    fn quad_buf<S: Sample>(rate: SampleRate) -> AudioBuf<S> {
        AudioBuf::with_spec(
            SignalSpec {
                channels: ChannelMap::from(SoundSystem::Quad),
                rate,
            },
            Origin::Stated,
        )
    }

    /// Widening an `f32` wave is exact: every sample is `x as f64`, with the same
    /// spec and origin.
    #[test]
    fn widening_an_f32_wave_is_every_sample_as_f64() {
        let mut w32 = quad_buf::<f32>(SampleRate::HZ_44100);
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
                ChannelCount::from(4u16),
            )
            .unwrap(),
        )
        .unwrap();
        let w64 = AudioBuf::<f64>::from(&w32);
        assert_eq!(w64.spec(), w32.spec());
        assert_eq!(w64.origin(), w32.origin());
        assert_eq!(w64.frames(), w32.frames());
        for c in 0..4 {
            for i in 0..2 {
                assert_eq!(
                    *w64.as_planes().plane(c).frame(Samples::new(i)),
                    f64::from(*w32.as_planes().plane(c).frame(Samples::new(i)))
                );
            }
        }
    }

    /// Mapping a buffer applies `f` to every sample and keeps the spec,
    /// origin and length; a cast narrows exactly as the cast does.
    #[test]
    fn mapping_an_f64_wave_with_a_cast_is_every_sample_cast() {
        let mut w64 = quad_buf::<f64>(SampleRate::HZ_48000);
        w64.append(
            Interleaved::new(
                &[0.1f64, -0.2, 1.0 / 3.0, 1.0e-30, 5.5, 7.25, -1.0e10, 0.0],
                ChannelCount::from(4u16),
            )
            .unwrap(),
        )
        .unwrap();
        let w32 = w64.map(|x| x as f32);
        assert_eq!(w32.spec(), w64.spec());
        assert_eq!(w32.origin(), w64.origin());
        assert_eq!(w32.frames(), w64.frames());
        for c in 0..4 {
            for i in 0..2 {
                assert_eq!(
                    *w32.as_planes().plane(c).frame(Samples::new(i)),
                    *w64.as_planes().plane(c).frame(Samples::new(i)) as f32
                );
            }
        }
    }

    /// Equality is samples and spec: the same buffer with its map
    /// stated or the default for its width is equal, and a different sample, rate or speaker is not.
    #[test]
    fn equality_ignores_where_the_map_came_from() {
        let stated = || {
            AudioBuf::with_spec(
                SignalSpec {
                    channels: ChannelMap::from(SoundSystem::Mono),
                    rate: SampleRate::HZ_48000,
                },
                Origin::Stated,
            )
        };
        let default = || AudioBuf::<f32>::new(ChannelCount::MONO, SampleRate::HZ_48000);
        let fill = |mut w: AudioBuf<f32>, v: f32| {
            w.append(Interleaved::new(&[v, 0.5], ChannelCount::MONO).unwrap())
                .unwrap();
            w
        };
        let (a, b) = (fill(stated(), 0.25), fill(default(), 0.25));
        assert_ne!(a.origin(), b.origin());
        assert_eq!(a, b);
        assert_ne!(a, fill(default(), 0.75), "a sample differs");
        let mut other_rate = AudioBuf::<f32>::new(ChannelCount::MONO, SampleRate::HZ_44100);
        other_rate
            .append(Interleaved::new(&[0.25, 0.5], ChannelCount::MONO).unwrap())
            .unwrap();
        assert_ne!(a, other_rate, "the rate differs");
    }

    /// A gain of half an amplitude (in decibels) halves every sample of every channel and leaves
    /// the length alone.
    #[test]
    fn apply_gain_scales_every_sample_by_the_amplitude() {
        let mut w = AudioBuf::from_interleaved(
            SampleRate::HZ_48000,
            Interleaved::new(&[1.0f64, -0.5, 0.25, 0.75], STEREO).unwrap(),
        );
        w.as_planes_mut()
            .apply_gain(tutti_units::Db::from_amplitude(
                tutti_units::Amplitude::new(0.5),
            ));
        assert_eq!(w.as_planes().plane(0).samples(), &[0.5, 0.125]);
        assert_eq!(w.as_planes().plane(1).samples(), &[-0.25, 0.375]);
        assert_eq!(w.frames(), Samples::new(2));
    }

    /// A reservation the allocator cannot give is an error and leaves the buffer as it was; one it
    /// can give is room for that many more frames.
    #[test]
    fn try_reserve_reports_what_no_allocator_can_give() {
        let mut w = AudioBuf::<f32>::new(ChannelCount::STEREO, SampleRate::HZ_48000);
        assert!(w.try_reserve(Samples::new(usize::MAX / 2)).is_err());
        assert!(w.is_empty());
        w.try_reserve(Samples::new(64)).unwrap();
        assert!(w.is_empty());
    }
}

mod any_audio_buf {
    use super::super::*;
    use crate::{ChannelCount, I24, Interleaved};

    fn stereo<S: Sample>(frames: &[S]) -> AudioBuf<S> {
        AudioBuf::from_interleaved(
            SampleRate::HZ_48000,
            Interleaved::new(frames, ChannelCount::STEREO).unwrap(),
        )
    }

    /// Every variant reports the format of the sample it holds.
    #[test]
    fn format_is_the_samples_format_for_every_variant() {
        macro_rules! check {
        ($($t:ty),*) => {$(
            let any = AnyAudioBuf::from(AudioBuf::<$t>::new(ChannelCount::MONO, SampleRate::HZ_48000));
            assert_eq!(any.format(), <$t as Sample>::FORMAT);
        )*};
    }
        check!(i8, i16, I24, i32, u8, u16, u32, f32, f64);
    }

    /// The shared accessors answer the wrapped buffer's.
    #[test]
    fn accessors_answer_the_wrapped_wave() {
        let wave = stereo(&[0.5f32, -0.5, 0.25, -0.25]);
        let any = AnyAudioBuf::from(wave.clone());
        assert_eq!(any.channels(), ChannelCount::STEREO);
        assert_eq!(any.frames(), Samples::new(2));
        assert_eq!(any.spec().rate, SampleRate::HZ_48000);
        assert_eq!(any.spec(), wave.spec());
    }

    /// Converting to the held format keeps every sample exactly, and so do the rate and speakers.
    #[test]
    fn into_audio_buf_at_the_held_format_is_the_identity() {
        let wave = stereo(&[i16::MIN, -1, 0, i16::MAX]);
        assert_eq!(
            AnyAudioBuf::from(wave.clone()).into_audio_buf::<i16>(),
            wave
        );
    }

    /// Converting to the held format moves the buffer: its planes are the same allocation.
    #[test]
    fn into_audio_buf_at_the_held_format_moves_the_planes() {
        let wave = stereo(&[i16::MIN, -1, 0, i16::MAX]);
        let before = wave.as_planes().plane(0).samples().as_ptr();
        let back = AnyAudioBuf::from(wave).into_audio_buf::<i16>();
        assert_eq!(back.as_planes().plane(0).samples().as_ptr(), before);
    }

    /// A narrowing conversion follows `Sample`'s rule: scale by `2^(n-1)`, round half to even, clip.
    #[test]
    fn into_audio_buf_narrows_by_the_sample_rule() {
        let any = AnyAudioBuf::from(stereo(&[1.0f32, -1.0, 0.5, 2.0]));
        let narrow = any.into_audio_buf::<i16>();
        assert_eq!(narrow.as_planes().plane(0).samples(), &[i16::MAX, 16_384]);
        assert_eq!(narrow.as_planes().plane(1).samples(), &[i16::MIN, i16::MAX]);
        assert_eq!(narrow.spec().rate, SampleRate::HZ_48000);
    }

    /// Widening an integer is exact: the value shifts left by the width difference.
    #[test]
    fn into_audio_buf_widens_integers_exactly() {
        let wide = AnyAudioBuf::from(stereo(&[0x1234i16, -2])).into_audio_buf::<i32>();
        assert_eq!(wide.as_planes().plane(0).samples(), &[0x1234_0000]);
        assert_eq!(wide.as_planes().plane(1).samples(), &[-0x2_0000]);
    }

    /// The exact take names the format held and the format asked for.
    #[test]
    fn a_wrong_exact_take_names_both_formats() {
        let any = AnyAudioBuf::from(stereo(&[0.0f32, 0.0]));
        let err = AudioBuf::<i16>::try_from(any.clone()).unwrap_err();
        assert_eq!(
            err,
            TryFromAnyAudioBufError {
                expected: SampleFormat::I16,
                found: SampleFormat::F32
            }
        );
        assert_eq!(
            AudioBuf::<f32>::try_from(any).unwrap().frames(),
            Samples::new(1)
        );
    }
}
