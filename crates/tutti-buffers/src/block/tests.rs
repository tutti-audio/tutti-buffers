mod block {
    use super::super::*;
    use crate::ChannelCount;

    /// The one-channel view of all of `data`.
    fn mono<S: Sample>(data: &[S]) -> Planes<'_, S> {
        Planes::new(data, ChannelCount::MONO).expect("one plane")
    }

    /// The writable one-channel view of all of `data`.
    fn mono_mut<S: Sample>(data: &mut [S]) -> PlanesMut<'_, S> {
        PlanesMut::new(data, ChannelCount::MONO).expect("one plane")
    }

    /// A block is the arm of the float width it was made at, whichever the width.
    #[test]
    fn by_width_names_the_arm_of_the_width_it_was_made_at() {
        fn width<S: Float>() -> FloatWidth {
            let mut block = Block::<S>::new(Planes::default(), PlanesMut::default()).unwrap();
            block.by_width().width()
        }
        assert_eq!(width::<f32>(), FloatWidth::F32);
        assert_eq!(width::<f64>(), FloatWidth::F64);
    }

    /// Views with channels at different frame counts are refused, the input's count as the
    /// source and the output's as the destination, whichever is the longer.
    #[test]
    fn views_of_different_lengths_are_refused_with_both_counts() {
        let short = [0.0f32; 3];
        let mut out = [0.0f32; 4];
        let refused = Block::new(mono(&short), mono_mut(&mut out))
            .expect_err("3 input frames against 4 output frames");
        assert_eq!(
            refused,
            BufferError::LengthMismatch {
                src: Samples::new(3),
                dst: Samples::new(4)
            }
        );
        let src = [0.0f32; 4];
        let mut long = [0.0f32; 5];
        let refused = Block::new(mono(&src), mono_mut(&mut long))
            .expect_err("4 input frames against 5 output frames");
        assert_eq!(
            refused,
            BufferError::LengthMismatch {
                src: Samples::new(4),
                dst: Samples::new(5)
            }
        );
        assert_eq!(
            refused.to_string(),
            format!(
                "the source holds {} and the destination {}",
                Samples::new(4),
                Samples::new(5)
            )
        );
    }

    /// With no channel on either side the block keeps its own frame count: a
    /// processor with no audio still learns the block length.
    #[test]
    fn a_block_with_no_audio_keeps_its_frame_count() {
        let mut block = Block::<f32>::empty(Samples::new(512));
        assert_eq!(block.frames(), Samples::new(512));
        assert_eq!(block.input().channels(), ChannelCount::EMPTY);
        assert_eq!(block.output().channels(), ChannelCount::EMPTY);
    }

    /// An empty side takes the frame count of the other: the output's when the input is empty,
    /// the input's when the output is.
    #[test]
    fn an_empty_side_takes_the_other_sides_length() {
        let mut out = [0.0f32; 7];
        let block =
            Block::new(Planes::default(), mono_mut(&mut out)).expect("no input is any length");
        assert_eq!(block.frames(), Samples::new(7));
        assert_eq!(block.input().channels(), ChannelCount::EMPTY);
        let src = [0.0f32; 5];
        let block = Block::new(mono(&src), PlanesMut::default()).expect("no output is any length");
        assert_eq!(block.frames(), Samples::new(5));
    }

    /// Through `split`, a processor writes the output from the input: a gain of 2
    /// lands in every output sample.
    #[test]
    fn split_writes_the_output_from_the_input() {
        let src = [0.25f32, -0.5, 1.0];
        let mut out = [0.0f32; 3];
        let mut block = Block::new(mono(&src), mono_mut(&mut out)).expect("equal lengths");
        let (input, mut output) = block.split();
        for (o, i) in output.plane_mut(0).iter_mut().zip(input.plane(0).iter()) {
            *o = 2.0 * i;
        }
        assert_eq!(out, [0.5, -1.0, 2.0]);
    }

    /// A node-style function over `&mut Block<'_, S>`: it writes through
    /// `output()` twice, each reborrow ending before the next.
    fn write_twice<S: Sample>(io: &mut Block<'_, S>, first: S, second: S) {
        for plane in io.output().iter_mut() {
            plane.fill(first);
        }
        let mut out = io.output();
        out.slice_mut(2..4)
            .iter_mut()
            .for_each(|plane| plane.fill(second));
    }

    /// A block over a per-block local table takes `&mut Block<'_, S>`, and
    /// two successive reborrows of its output both land in the audio.
    #[test]
    fn a_block_over_a_local_table_is_writable_twice_through_one_lifetime() {
        let src = [0.0f32; 4];
        let mut out = [0.0f32; 8];
        {
            let mut io = Block::new(
                mono(&src),
                PlanesMut::new(&mut out, ChannelCount::STEREO).expect("two planes"),
            )
            .expect("equal frame counts");
            write_twice(&mut io, 1.0, 2.0);
        }
        assert_eq!(out, [1.0, 1.0, 2.0, 2.0, 1.0, 1.0, 2.0, 2.0]);
    }
}

mod max_block {

    use super::super::*;

    /// **A block holds from one frame to `u32::MAX`**; `of` panics outside it.
    #[test]
    fn a_block_holds_from_one_frame_to_u32_max() {
        assert_eq!(MaxBlock::new(Samples::new(1)).map(MaxBlock::get), Some(1));
        assert_eq!(MaxBlock::new(Samples::new(0)), None);
        assert_eq!(
            MaxBlock::try_from(Samples::new(0)),
            Err(TryFromMaxBlockError(Samples::new(0)))
        );
        assert_eq!(
            Samples::from(MaxBlock::new(Samples::new(64)).unwrap()),
            Samples::new(64)
        );
        assert_eq!(MaxBlock::MAX.get_u32(), u32::MAX);
        assert_eq!(MaxBlock::new(Samples::new(64)).unwrap().get_u32(), 64);
        // `usize` holds `u32::MAX + 1` only where it is wider than 32 bits.
        if let Some(over) = (u32::MAX as usize).checked_add(1).map(Samples::new) {
            assert_eq!(MaxBlock::new(over), None);
            assert_eq!(MaxBlock::try_from(over), Err(TryFromMaxBlockError(over)));
        }
    }
}

mod checks {
    use super::super::*;
    use crate::ChannelCount;

    const FRAMES: usize = 8;

    fn width(channels: usize) -> ChannelCount {
        ChannelCount::try_from(channels).expect("a channel count")
    }

    fn mono_mut<S: Sample>(data: &mut [S]) -> PlanesMut<'_, S> {
        PlanesMut::new(data, ChannelCount::MONO).expect("one plane")
    }

    /// `check` over a block of `channels_in` planes in and `channels_out` planes out.
    fn on_block(
        channels_in: usize,
        channels_out: usize,
        check: impl FnOnce(&Block<'_, f32>) -> Result<(), BlockMismatch>,
    ) -> Result<(), BlockMismatch> {
        let input = vec![0.0f32; FRAMES * channels_in];
        let mut output = vec![0.0f32; FRAMES * channels_out];
        let block = Block::new(
            Planes::new(&input, width(channels_in)).expect("input planes"),
            PlanesMut::new(&mut output, width(channels_out)).expect("output planes"),
        )
        .expect("a block");
        check(&block)
    }

    /// A block of the widths a processor takes passes; another width on either side names it.
    #[test]
    fn a_block_of_other_channels_names_the_side_and_the_counts() {
        let check = |block: &Block<'_, f32>| block.check_channels(width(3), width(3));
        assert_eq!(on_block(3, 3, check), Ok(()));
        assert_eq!(
            on_block(2, 3, check),
            Err(BlockMismatch::Input {
                expected: width(3),
                found: width(2)
            })
        );
        assert_eq!(
            on_block(3, 4, check),
            Err(BlockMismatch::Output {
                expected: width(3),
                found: width(4)
            })
        );
    }

    /// The input is checked before the output: a block wrong on both sides names the input.
    #[test]
    fn the_input_is_checked_before_the_output() {
        assert_eq!(
            on_block(1, 1, |block| block.check_channels(width(2), width(2))),
            Err(BlockMismatch::Input {
                expected: width(2),
                found: width(1)
            })
        );
    }

    /// `check_output` looks at the output alone: a mixdown takes any input, past sixteen channels
    /// too.
    #[test]
    fn a_mixdown_checks_only_the_output() {
        for input in [1, 2, 3, 20, 40] {
            assert_eq!(
                on_block(input, 2, |block| block.check_output(width(2))),
                Ok(()),
                "{input} channels in"
            );
            assert_eq!(
                on_block(input, 1, |block| block.check_output(width(2))),
                Err(BlockMismatch::Output {
                    expected: width(2),
                    found: width(1)
                }),
                "{input} channels in"
            );
        }
    }

    /// An instrument has no input: a block with an empty input is the width it takes, and a
    /// processor that takes an input refuses it.
    #[test]
    fn an_empty_side_is_a_width_of_its_own() {
        let mut output = [0.0f32; 8];
        let block = Block::new(
            Planes::default(),
            PlanesMut::new(&mut output, ChannelCount::STEREO).expect("output planes"),
        )
        .expect("a block");
        assert_eq!(
            block.check_channels(ChannelCount::EMPTY, ChannelCount::STEREO),
            Ok(())
        );
        assert_eq!(
            block.check_channels(ChannelCount::MONO, ChannelCount::STEREO),
            Err(BlockMismatch::Input {
                expected: ChannelCount::MONO,
                found: ChannelCount::EMPTY
            })
        );
    }

    /// A view read beside the block passes at the block's frame count and is named at another.
    #[test]
    fn a_view_beside_the_block_must_have_its_frames() {
        let longer = vec![0.0f32; FRAMES + 1];
        assert_eq!(
            on_block(1, 1, |block| block.check_frames(
                &Planes::new(&longer, ChannelCount::MONO).expect("a view")
            )),
            Err(BlockMismatch::Frames {
                expected: Samples::new(FRAMES),
                found: Samples::new(FRAMES + 1),
            })
        );
        let same = vec![0.0f32; FRAMES];
        assert_eq!(
            on_block(1, 1, |block| block.check_frames(
                &Planes::new(&same, ChannelCount::MONO).expect("a view")
            )),
            Ok(())
        );
    }

    /// Equal mismatches are one key; another side or another count is another key.
    #[test]
    fn mismatches_key_a_set_by_side_and_counts() {
        let input = BlockMismatch::Input {
            expected: width(2),
            found: width(6),
        };
        let output = BlockMismatch::Output {
            expected: width(2),
            found: width(6),
        };
        let other = BlockMismatch::Input {
            expected: width(2),
            found: width(1),
        };
        let keys: std::collections::HashSet<BlockMismatch> =
            [input, input, output, other].into_iter().collect();
        assert_eq!(keys, [input, output, other].into());
        assert_eq!(keys.len(), 3);
    }

    /// The message names both counts, so a log line says what the processor wanted.
    #[test]
    fn the_message_names_both_counts() {
        let err = BlockMismatch::Output {
            expected: width(2),
            found: width(6),
        };
        assert_eq!(
            err.to_string(),
            "the block's output has 6 channels; the processor writes 2"
        );
    }

    /// A sub-block cuts both sides to the range, and a write to it lands at that range of the
    /// output.
    #[test]
    fn a_slice_cuts_both_sides_and_writes_through() {
        let input = [1.0f32, 2.0, 3.0, 4.0, 5.0, 6.0];
        let mut out = [0.0f32; 6];
        {
            let mut block = Block::new(
                Planes::new(&input, ChannelCount::STEREO).unwrap(),
                PlanesMut::new(&mut out, ChannelCount::STEREO).unwrap(),
            )
            .unwrap();
            let mut part = block.slice_mut(1..3);
            assert_eq!(part.frames(), Samples::new(2));
            assert_eq!(part.input().plane(0), [2.0, 3.0]);
            assert_eq!(part.input().plane(1), [5.0, 6.0]);
            part.output().plane_mut(1).fill(7.0);
        }
        assert_eq!(out, [0.0, 0.0, 0.0, 0.0, 7.0, 7.0]);
    }

    /// A side without channels stays empty in a slice, and the frame count is the range's.
    #[test]
    fn a_slice_keeps_an_empty_side_empty() {
        let mut out = [0.0f32; 4];
        let mut block = Block::new(Planes::default(), mono_mut(&mut out)).unwrap();
        let mut part = block.slice_mut(..3);
        assert_eq!(part.frames(), Samples::new(3));
        assert_eq!(part.input().channels(), ChannelCount::EMPTY);
        assert_eq!(part.output().frames(), Samples::new(3));
        let mut empty = Block::<f32>::empty(Samples::new(5));
        let part = empty.slice_mut(2..);
        assert_eq!(part.frames(), Samples::new(3));
        assert_eq!(part.output.channels(), ChannelCount::EMPTY);
    }

    /// A range past the block is `None`, or a panic, never a shorter block.
    #[test]
    fn a_slice_past_the_block_is_refused() {
        let mut out = [0.0f32; 4];
        let mut block = Block::new(Planes::default(), mono_mut(&mut out)).unwrap();
        assert!(block.get_slice_mut(0..5).is_none());
        assert!(
            block
                .get_slice_mut((core::ops::Bound::Included(3), core::ops::Bound::Excluded(2)))
                .is_none()
        );
        assert_eq!(
            block.get_slice_mut(4..).map(|b| b.frames()),
            Some(Samples::new(0))
        );
        let caught = std::panic::catch_unwind(core::panic::AssertUnwindSafe(|| {
            let _ = block.slice_mut(1..9);
        }));
        assert!(caught.is_err());
    }

    /// A view of another sample type is checked against the block's frames.
    #[test]
    fn frames_are_checked_against_a_view_of_another_format() {
        let mut out = [0.0f32; 4];
        let block = Block::new(Planes::default(), mono_mut(&mut out)).unwrap();
        let wrong = [0i16; 3];
        assert_eq!(
            block.check_frames(&Planes::mono(&wrong)),
            Err(BlockMismatch::Frames {
                expected: Samples::new(4),
                found: Samples::new(3)
            })
        );
        let right = [0i16; 4];
        assert_eq!(block.check_frames(&Planes::mono(&right)), Ok(()));
    }

    /// The pair check names the failing case across two formats, the input's channels first.
    #[test]
    fn an_interleaved_pair_is_checked_across_formats() {
        let input = [0.0f32; 8];
        let mut out = [0i16; 8];
        let x = Interleaved::new(&input, width(2)).unwrap();
        let y = InterleavedMut::new(&mut out, width(2)).unwrap();
        assert_eq!(BlockMismatch::check_interleaved(&x, &y, width(2)), Ok(()));
        assert_eq!(
            BlockMismatch::check_interleaved(&x, &y, width(4)),
            Err(BlockMismatch::Input {
                expected: width(4),
                found: width(2)
            })
        );
        let mut mono_out = [0i16; 4];
        let y = InterleavedMut::new(&mut mono_out, width(1)).unwrap();
        assert_eq!(
            BlockMismatch::check_interleaved(&x, &y, width(2)),
            Err(BlockMismatch::Output {
                expected: width(2),
                found: width(1)
            })
        );
        let mut short = [0i16; 6];
        let y = InterleavedMut::new(&mut short, width(2)).unwrap();
        assert_eq!(
            BlockMismatch::check_interleaved(&x, &y, width(2)),
            Err(BlockMismatch::Frames {
                expected: Samples::new(4),
                found: Samples::new(3)
            })
        );
    }
}

#[cfg(feature = "serde")]
mod stream_counts {
    use super::super::*;

    /// A document holds the two counts by field name.
    #[test]
    fn a_document_holds_the_counts_by_field_name() {
        let counts = StreamCounts {
            consumed: Samples::new(6),
            produced: Samples::new(3),
        };
        crate::contract::check_round_trip(&counts, r#"{"consumed":6,"produced":3}"#);
    }
}
