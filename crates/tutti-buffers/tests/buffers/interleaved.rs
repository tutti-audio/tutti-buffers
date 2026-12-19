//! The views' construction errors, counts and sub-views.

use tutti_buffers::ChannelCount;
use tutti_buffers::{BufferError, I24, Interleaved, InterleavedMut, Sample};
use tutti_units::Samples;

/// No channels is a width: it holds no samples, so empty data is zero frames and any data is
/// not whole frames.
#[test]
fn interleaved_of_no_channels_holds_empty_data_and_refuses_the_rest() {
    let view = Interleaved::<f32>::new(&[], ChannelCount::EMPTY).unwrap();
    assert_eq!(view.frames(), Samples::ZERO);
    assert!(view.is_empty());
    assert_eq!(view.iter().count(), 0);
    assert_eq!(view.get_frame(0), None);
    let mut none: [f32; 0] = [];
    let mut view = InterleavedMut::new(&mut none, ChannelCount::EMPTY).unwrap();
    assert_eq!(view.frames(), Samples::ZERO);
    assert_eq!(view.iter_mut().count(), 0);
    assert_eq!(view.get_frame_mut(0), None);

    let data = [0.0f32; 4];
    let refused = BufferError::PartialFrame {
        len: 4,
        width: ChannelCount::EMPTY,
    };
    assert_eq!(
        Interleaved::new(&data, ChannelCount::EMPTY).unwrap_err(),
        refused
    );
    let mut data = [0.0f32; 4];
    assert_eq!(
        InterleavedMut::new(&mut data, ChannelCount::EMPTY).unwrap_err(),
        refused
    );
}

#[test]
fn interleaved_refuses_a_length_that_is_not_whole_frames_and_does_not_truncate() {
    let data = [0.0f32; 5];
    assert_eq!(
        Interleaved::new(&data, ChannelCount::STEREO).unwrap_err(),
        BufferError::PartialFrame {
            len: 5,
            width: ChannelCount::STEREO
        }
    );
    let mut data = [0i16; 7];
    assert_eq!(
        InterleavedMut::new(&mut data, ChannelCount::from(3)).unwrap_err(),
        BufferError::PartialFrame {
            len: 7,
            width: ChannelCount::from(3)
        }
    );
}

#[test]
fn interleaved_counts_frames_not_samples() {
    let data = [0.0f32; 12];
    let buf = Interleaved::new(&data, ChannelCount::from(3)).unwrap();
    assert_eq!(buf.frames(), Samples::new(4));
    assert_eq!(buf.channels().count(), 3);
    assert_eq!(buf.samples().len(), 12);
    assert_eq!(buf.channels(), ChannelCount::from(3));
    assert!(!buf.is_empty());
}

#[test]
fn an_empty_slice_is_a_valid_empty_interleaved_view() {
    let buf = Interleaved::<f32>::new(&[], ChannelCount::STEREO).unwrap();
    assert!(buf.is_empty());
    assert_eq!(buf.frames(), Samples::ZERO);
    assert_eq!(buf.iter().count(), 0);
}

#[test]
fn interleaved_slice_is_denominated_in_frames() {
    let data: Vec<i16> = (0..12).collect();
    let buf = Interleaved::new(&data, ChannelCount::from(3)).unwrap();
    let w = buf.slice(1..3);
    assert_eq!(w.frames(), Samples::new(2));
    assert_eq!(w.samples(), &[3, 4, 5, 6, 7, 8]);
    assert_eq!(w.channels(), buf.channels());
}

#[test]
fn interleaved_frame_and_iter_yield_stride_long_frames() {
    let data = [1.0f32, 2.0, 3.0, 4.0, 5.0, 6.0];
    let buf = Interleaved::new(&data, ChannelCount::STEREO).unwrap();
    assert_eq!(buf.frame(2), &[5.0, 6.0]);
    let frames: Vec<&[f32]> = buf.iter().collect();
    assert_eq!(frames, [&[1.0, 2.0][..], &[3.0, 4.0], &[5.0, 6.0]]);
}

#[test]
#[should_panic]
fn interleaved_frame_past_the_end_panics() {
    let data = [0.0f32; 4];
    let _ = Interleaved::new(&data, ChannelCount::STEREO)
        .unwrap()
        .frame(2);
}

#[test]
fn interleaved_mut_writes_frames_slices_and_reborrows() {
    let mut data = [0i32; 8];
    let mut buf = InterleavedMut::new(&mut data, ChannelCount::from(4)).unwrap();
    buf.frame_mut(1).copy_from_slice(&[1, 2, 3, 4]);
    {
        let mut w = buf.slice_mut(0..1);
        assert_eq!(w.frames(), Samples::new(1));
        w.frame_mut(0).fill(9);
    }
    for f in buf.reborrow().iter_mut() {
        f[3] += 100;
    }
    assert_eq!(
        buf.as_interleaved().samples(),
        &[9, 9, 9, 109, 1, 2, 3, 104]
    );
    assert_eq!(buf.samples_mut().len(), 8);
}

#[test]
fn interleaved_views_hold_every_storage_format() {
    let d = [I24::new(1).unwrap(), I24::new(-2).unwrap()];
    assert_eq!(
        Interleaved::new(&d, ChannelCount::MONO).unwrap().frames(),
        Samples::new(2)
    );
    let d = [0.5f64; 4];
    assert_eq!(
        Interleaved::new(&d, ChannelCount::STEREO).unwrap().frames(),
        Samples::new(2)
    );
    assert_eq!(<i8 as Sample>::SILENCE, 0);
}
