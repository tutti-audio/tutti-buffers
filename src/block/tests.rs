mod block {
    use super::super::*;
    use crate::ChannelCount;

    /// The one-channel view of all of `data`.
    fn mono<S: Sample>(data: &[S]) -> Planes<'_, S> {
        Planes::new(data, ChannelCount::MONO, Samples::new(data.len())).expect("one plane")
    }

    /// The writable one-channel view of all of `data`.
    fn mono_mut<S: Sample>(data: &mut [S]) -> PlanesMut<'_, S> {
        PlanesMut::new(data, ChannelCount::MONO, Samples::new(data.len())).expect("one plane")
    }

    /// A block is the arm of the float width it was made at, whichever the width.
    #[test]
    fn by_width_names_the_arm_of_the_width_it_was_made_at() {
        fn width<S: Float>() -> FloatWidth {
            let mut block = Block::<S>::paired(Planes::default(), PlanesMut::default()).unwrap();
            block.by_width().width()
        }
        assert_eq!(width::<f32>(), FloatWidth::F32);
        assert_eq!(width::<f64>(), FloatWidth::F64);
    }

    /// An input holding fewer frames than the block is refused, naming the input,
    /// the block's count and the input's.
    #[test]
    fn an_input_shorter_than_the_block_is_refused_with_both_counts() {
        let short = [0.0f32; 3];
        let mut out = [0.0f32; 4];
        let refused = Block::new(Samples::new(4), mono(&short), mono_mut(&mut out))
            .expect_err("3 input frames in a 4-frame block");
        assert_eq!(
            refused,
            BufferError::BlockLengthMismatch {
                side: BlockSide::Input,
                block: Samples::new(4),
                found: Samples::new(3)
            }
        );
    }

    /// An output holding more frames than the block is refused too: the block's
    /// frames are never a truncation of a view.
    #[test]
    fn an_output_longer_than_the_block_is_refused() {
        let src = [0.0f32; 4];
        let mut long = [0.0f32; 5];
        let refused = Block::new(Samples::new(4), mono(&src), mono_mut(&mut long))
            .expect_err("5 output frames in a 4-frame block");
        assert_eq!(
            refused,
            BufferError::BlockLengthMismatch {
                side: BlockSide::Output,
                block: Samples::new(4),
                found: Samples::new(5)
            }
        );
    }

    /// With no channel on either side the block keeps its own frame count: a
    /// processor with no audio still learns the block length.
    #[test]
    fn a_block_with_no_audio_keeps_its_frame_count() {
        let block = Block::<f32>::new(Samples::new(512), Planes::default(), PlanesMut::default())
            .expect("empty views fit any block");
        assert_eq!(block.frames(), Samples::new(512));
        let mut block = block;
        assert_eq!(block.output().channels().count(), 0);
    }

    /// An empty input does not excuse the output: an output of another length
    /// than the block is refused.
    #[test]
    fn an_empty_input_still_checks_the_output() {
        let mut out = [0.0f32; 6];
        let refused = Block::new(Samples::new(7), Planes::default(), mono_mut(&mut out))
            .expect_err("6 output frames in a 7-frame block");
        assert_eq!(
            refused,
            BufferError::BlockLengthMismatch {
                side: BlockSide::Output,
                block: Samples::new(7),
                found: Samples::new(6)
            }
        );
    }

    /// With both views off the block's length, the input is the one named, and
    /// the error text says which side.
    #[test]
    fn the_input_is_checked_first_and_named_in_the_text() {
        let src = [0.0f32; 2];
        let mut out = [0.0f32; 3];
        let refused = Block::new(Samples::new(4), mono(&src), mono_mut(&mut out))
            .expect_err("neither view holds 4 frames");
        assert_eq!(
            refused,
            BufferError::BlockLengthMismatch {
                side: BlockSide::Input,
                block: Samples::new(4),
                found: Samples::new(2)
            }
        );
        assert_eq!(
            refused.to_string(),
            format!(
                "the block is {} frames and its input holds {}",
                Samples::new(4),
                Samples::new(2)
            )
        );
    }

    /// An empty input pairs with an output of the block's length.
    #[test]
    fn an_empty_input_takes_any_block_length() {
        let mut out = [0.0f32; 7];
        let block = Block::new(Samples::new(7), Planes::default(), mono_mut(&mut out))
            .expect("no input is any length");
        assert_eq!(block.frames(), Samples::new(7));
        assert_eq!(block.input().channels().count(), 0);
    }

    /// Through `split`, a processor writes the output from the input: a gain of 2
    /// lands in every output sample.
    #[test]
    fn split_writes_the_output_from_the_input() {
        let src = [0.25f32, -0.5, 1.0];
        let mut out = [0.0f32; 3];
        let mut block =
            Block::new(Samples::new(3), mono(&src), mono_mut(&mut out)).expect("equal lengths");
        let (input, mut output) = block.split();
        for (o, i) in output
            .plane_mut(0)
            .samples_mut()
            .iter_mut()
            .zip(input.plane(0).iter())
        {
            *o = 2.0 * i;
        }
        assert_eq!(out, [0.5, -1.0, 2.0]);
    }

    /// A node-style function over `&mut Block<'_, S>`: it writes through
    /// `output()` twice, each reborrow ending before the next.
    fn write_twice<S: Sample>(io: &mut Block<'_, S>, first: S, second: S) {
        for mut plane in io.output().iter_mut() {
            plane.samples_mut().fill(first);
        }
        let mut out = io.output();
        out.slice_mut(Samples::new(2)..Samples::new(4))
            .iter_mut()
            .for_each(|mut plane| plane.samples_mut().fill(second));
    }

    /// A block over a per-block local table takes `&mut Block<'_, S>`, and
    /// two successive reborrows of its output both land in the audio.
    #[test]
    fn a_block_over_a_local_table_is_writable_twice_through_one_lifetime() {
        let src = [0.0f32; 4];
        let mut out = [0.0f32; 8];
        {
            let mut io = Block::new(
                Samples::new(4),
                mono(&src),
                PlanesMut::new(&mut out, ChannelCount::STEREO, Samples::new(4))
                    .expect("two planes"),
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
            Samples::from(MaxBlock::of(Samples::new(64))),
            Samples::new(64)
        );
        assert!(std::panic::catch_unwind(|| MaxBlock::of(Samples::new(0))).is_err());
        assert_eq!(MaxBlock::MAX.get_u32(), u32::MAX);
        assert_eq!(MaxBlock::of(Samples::new(64)).get_u32(), 64);
        // `usize` holds `u32::MAX + 1` only where it is wider than 32 bits.
        if let Some(over) = (u32::MAX as usize).checked_add(1).map(Samples::new) {
            assert_eq!(MaxBlock::new(over), None);
            assert_eq!(MaxBlock::try_from(over), Err(TryFromMaxBlockError(over)));
            assert!(std::panic::catch_unwind(|| MaxBlock::of(over)).is_err());
        }
    }
}
