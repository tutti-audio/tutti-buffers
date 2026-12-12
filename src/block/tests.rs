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
