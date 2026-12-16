//! `convert`, `interleave_into` and `deinterleave_from`: figures and mismatch errors.

use tutti_buffers::{BufferError, ChannelCount, TryFromChannelCountError, convert};
use tutti_buffers::{Planes, PlanesBuf, PlanesMut};
use tutti_units::{ClippedSamples, Samples};

const ST: ChannelCount = ChannelCount::STEREO;

#[test]
fn convert_applies_the_sample_rule_to_every_sample() {
    let src = [0.5f32, -1.0, 2.0, f32::NAN, 0.0, -2.0];
    let mut dst = [7i16; 6];
    convert(&src, &mut dst).unwrap();
    assert_eq!(dst, [16384, -32768, 32767, 0, 0, -32768]);
}

#[test]
fn convert_int_to_float_and_back_restores_the_integers() {
    let pcm = [i16::MIN, -1, 0, 1, 12345, i16::MAX];
    let mut f = [0.0f32; 6];
    let mut back = [0i16; 6];
    convert(&pcm, &mut f).unwrap();
    assert_eq!(f[0], -1.0);
    convert(&f, &mut back).unwrap();
    assert_eq!(back, pcm);
}

/// A width mismatch cannot arise in a conversion of slices, which is elementwise; the length is
/// the one thing to refuse.
#[test]
fn convert_refuses_a_length_mismatch_instead_of_copying_short() {
    let src = [0.5f32; 6];
    let mut dst = [7i16; 4];
    let err = convert(&src, &mut dst).unwrap_err();
    assert_eq!(
        err,
        BufferError::LengthMismatch {
            src: Samples::new(6),
            dst: Samples::new(4)
        }
    );
    assert_eq!(dst, [7; 4]);
}

#[test]
fn interleave_places_frame_i_channel_c_at_i_times_stride_plus_c() {
    let block = [1i16, 2, 3, 4, 5, 6];
    let mut out = [0i16; 6];
    Planes::new(&block, ChannelCount::from(3))
        .unwrap()
        .interleave_into(&mut out)
        .unwrap();
    assert_eq!(out, [1, 3, 5, 2, 4, 6]);
}

#[test]
fn deinterleave_places_frame_i_channel_c_in_plane_c_at_i() {
    let src = [1.0f64, 3.0, 5.0, 2.0, 4.0, 6.0];
    let mut block = [0.0f64; 6];
    PlanesMut::new(&mut block, ChannelCount::from(3))
        .unwrap()
        .deinterleave_from(&src)
        .unwrap();
    assert_eq!(block, [1.0, 2.0, 3.0, 4.0, 5.0, 6.0]);
}

#[test]
fn interleave_of_a_slice_writes_only_that_slice() {
    let block = [1i32, 2, 3, 4, 5, 6, 7, 8];
    let p = Planes::new(&block, ST).unwrap().slice(1..3);
    let mut out = [0i32; 4];
    p.interleave_into(&mut out).unwrap();
    assert_eq!(out, [2, 6, 3, 7]);
}

/// The planes give the width and the frames; a slice of another length is the one refusal, and
/// a length that is no whole number of frames is refused too, not floored.
#[test]
fn interleave_refuses_a_wrong_slice_length_and_writes_nothing() {
    let block = [1.0f32; 6];
    let planes = Planes::new(&block, ST).unwrap();
    for len in [4, 5, 7] {
        let mut out = vec![9.0f32; len];
        assert_eq!(
            planes.interleave_into(&mut out),
            Err(BufferError::LengthMismatch {
                src: Samples::new(6),
                dst: Samples::new(len)
            })
        );
        assert!(out.iter().all(|&v| v == 9.0));
    }
}

#[test]
fn deinterleave_refuses_a_wrong_slice_length_and_writes_nothing() {
    let mut block = [9.0f32; 4];
    for len in [2, 3, 5, 6] {
        let src = vec![1.0f32; len];
        assert_eq!(
            PlanesMut::new(&mut block, ST)
                .unwrap()
                .deinterleave_from(&src),
            Err(BufferError::LengthMismatch {
                src: Samples::new(len),
                dst: Samples::new(4)
            })
        );
    }
    assert_eq!(block, [9.0; 4]);
}

#[test]
fn interleave_then_deinterleave_returns_the_planes() {
    let planes = [0.1f32, 0.2, 0.3, -0.1, -0.2, -0.3];
    let mut flat = [0.0f32; 6];
    Planes::new(&planes, ST)
        .unwrap()
        .interleave_into(&mut flat)
        .unwrap();
    let mut back = [0.0f32; 6];
    PlanesMut::new(&mut back, ST)
        .unwrap()
        .deinterleave_from(&flat)
        .unwrap();
    assert_eq!(back, planes);
}

#[test]
fn buffer_errors_say_what_was_refused() {
    let e = BufferError::PartialFrame { len: 5, width: ST };
    assert!(e.to_string().contains("5 samples") && e.to_string().contains("Stereo"));
    let e = BufferError::from(TryFromChannelCountError(70_000));
    assert!(e.to_string().contains("70000"));
}

/// Planes the caller sized take the strict path: every sample is overwritten, so a reused
/// buffer keeps nothing from its last use.
#[test]
fn deinterleave_fills_planes_the_caller_sized_and_overwrites_stale_samples() {
    let buf = [1.0f32, -1.0, 2.0, -2.0, 3.0, -3.0];
    let mut planes = PlanesBuf::from_channels(&[vec![99.0f32; 3], vec![99.0f32; 3]]).unwrap();
    planes.as_planes_mut().deinterleave_from(&buf).unwrap();
    assert_eq!(planes.to_channels(), [[1.0, 2.0, 3.0], [-1.0, -2.0, -3.0]]);
}

/// A source too short for the table is refused and the table left as it was: the planes give the
/// width, so the slice is the one thing that can be wrong.
#[test]
fn deinterleave_refuses_a_wider_table_and_leaves_it_untouched() {
    let buf = [1.0f32, 2.0];
    let mut planes =
        PlanesBuf::from_channels(&[vec![99.0f32], vec![99.0f32], vec![99.0f32]]).unwrap();
    assert_eq!(
        planes.as_planes_mut().deinterleave_from(&buf),
        Err(BufferError::LengthMismatch {
            src: Samples::new(2),
            dst: Samples::new(3)
        })
    );
    assert_eq!(planes.to_channels(), [[99.0], [99.0], [99.0]]);
}

/// Format and layout change in one pass, by the rule in `Sample`.
#[test]
fn interleave_converts_the_format_in_the_same_pass() {
    let planes =
        PlanesBuf::from_channels(&[vec![16384i16, 0, -32768], vec![8192, -16384, 0]]).unwrap();
    let mut out = [9.0f32; 6];
    planes.as_planes().interleave_into(&mut out).unwrap();
    assert_eq!(out, [0.5, 0.25, 0.0, -0.5, -1.0, 0.0]);
}

#[test]
fn deinterleave_converts_the_format_in_the_same_pass() {
    let src = [0.5f32, -1.0, 2.0, f32::NAN];
    let mut planes = PlanesBuf::<i16>::zero(ST, Samples::new(2));
    planes.as_planes_mut().deinterleave_from(&src).unwrap();
    assert_eq!(planes.to_channels(), [[16384, 32767], [-32768, 0]]);
}

#[test]
fn interleave_inverts_deinterleave_at_every_width() {
    for width in 1u16..=8 {
        let layout = ChannelCount::from(width);
        let data: Vec<f32> = (0..usize::from(width) * 37).map(|i| i as f32).collect();
        let mut planes = PlanesBuf::<f32>::zero(layout, Samples::new(37));
        planes.as_planes_mut().deinterleave_from(&data).unwrap();
        let mut back = vec![f32::NAN; data.len()];
        planes.as_planes().interleave_into(&mut back).unwrap();
        assert_eq!(back, data, "width {width}");
    }
}

/// More planes than a layout holds are refused with the layout's own error,
/// carrying the refused count.
#[test]
fn planes_past_a_layout_carry_the_layout_error_and_the_refused_count() {
    use std::error::Error;
    let planes = vec![Vec::<f32>::new(); usize::from(u16::MAX) + 1];
    let refused = PlanesBuf::from_channels(&planes).unwrap_err();
    assert_eq!(
        refused,
        BufferError::Layout(TryFromChannelCountError(u64::from(u16::MAX) + 1))
    );
    // `transparent` forwards `source()` to the layout error's own, which has none.
    assert!(refused.source().is_none());
    assert!(refused.to_string().contains("65536"));
}

#[test]
fn convert_one_channel_follows_the_sample_rule() {
    let src = [i16::MIN, 0, i16::MAX];
    let mut wide = [9.0f32; 3];
    convert(&src, &mut wide).unwrap();
    assert_eq!(wide, [-1.0, 0.0, 32767.0 / 32768.0]);
    // float to integer is x * 2^15, rounded half to even: 0.5 / 2^15 is a half, rounds to 0.
    let half = [0.5f32 / 32768.0, 1.5 / 32768.0, 2.5 / 32768.0];
    let mut narrow = [7i16; 3];
    convert(&half, &mut narrow).unwrap();
    assert_eq!(narrow, [0, 2, 2]);
}

fn clips_into_i16(src: &[f32]) -> (u64, Vec<i16>) {
    let mut dst = vec![0i16; src.len()];
    let clipped = convert(src, &mut dst).unwrap();
    (clipped.get(), dst)
}

#[test]
fn plus_one_and_above_clip_into_i16() {
    let (clipped, dst) = clips_into_i16(&[1.0, 1.5, f32::INFINITY, 1.0e30]);
    assert_eq!(clipped, 4);
    assert_eq!(dst, [i16::MAX; 4]);
}

#[test]
fn minus_one_is_min_and_not_a_clip_but_below_it_is() {
    let (clipped, dst) = clips_into_i16(&[-1.0, -1.0 - 1.0 / 32768.0, f32::NEG_INFINITY]);
    assert_eq!(clipped, 2);
    assert_eq!(dst, [i16::MIN; 3]);
}

#[test]
fn the_top_step_below_one_does_not_clip() {
    let (clipped, dst) = clips_into_i16(&[32767.0 / 32768.0, 0.0, -0.5]);
    assert_eq!(clipped, 0);
    assert_eq!(dst, [32767, 0, -16384]);
}

#[test]
fn nan_reads_as_zero_and_is_not_a_clip() {
    let (clipped, dst) = clips_into_i16(&[f32::NAN]);
    assert_eq!((clipped, dst), (0, vec![0]));
}

#[test]
fn a_narrowing_that_rounds_past_max_is_a_clip_and_a_float_target_never_is() {
    let src = [i16::MAX, 0];
    let mut narrow = [0i8; 2];
    let clipped = convert(&src, &mut narrow).unwrap();
    assert_eq!((clipped, narrow), (ClippedSamples::new(1), [i8::MAX, 0]));

    let loud = [4.0f32, f32::NAN];
    let mut wide = [0.0f64; 2];
    let clipped = convert(&loud, &mut wide).unwrap();
    assert_eq!(clipped, ClippedSamples::ZERO);
    assert_eq!(wide[0], 4.0);
}
