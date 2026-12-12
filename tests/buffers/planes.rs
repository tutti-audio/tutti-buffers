//! `Planes` and `PlanesMut`: construction errors, strides, slices, channel ranges, disjointness.

use tutti_buffers::{BufferError, Planes, PlanesMut};
use tutti_buffers::{ChannelCount, PlanesBuf};
use tutti_units::Samples;

const ST: ChannelCount = ChannelCount::STEREO;

#[test]
fn planes_refuse_no_channels_as_a_zero_width() {
    assert_eq!(
        Planes::<f32>::new(&[], ChannelCount::EMPTY, Samples::ZERO).unwrap_err(),
        BufferError::ZeroWidth
    );
    assert_eq!(
        PlanesMut::<f32>::new(&mut [], ChannelCount::EMPTY, Samples::ZERO).unwrap_err(),
        BufferError::ZeroWidth
    );
}

/// `new` takes exactly the samples the planes span; `with_stride` at least them, and views no
/// more than them.
#[test]
fn planes_refuse_a_block_that_is_not_the_size_they_span() {
    let block = [0.0f32; 7];
    let frames = Samples::new(3);
    let short = BufferError::PlanesLen { len: 5, needed: 6 };
    assert_eq!(Planes::new(&block[..5], ST, frames).unwrap_err(), short);
    assert_eq!(
        Planes::new(&block, ST, frames).unwrap_err(),
        BufferError::PlanesLen { len: 7, needed: 6 },
        "a block too long is not truncated"
    );
    let mut owned = block;
    assert_eq!(
        PlanesMut::new(&mut owned[..5], ST, frames).unwrap_err(),
        short
    );
    // Two planes of three frames five apart span 5 + 3 samples.
    let five = Samples::new(5);
    assert_eq!(
        Planes::with_stride(&block, ST, frames, five).unwrap_err(),
        BufferError::PlanesLen { len: 7, needed: 8 }
    );
    let wide = [0.0f32; 9];
    let view = Planes::with_stride(&wide, ST, frames, five).unwrap();
    assert_eq!((view.stride(), view.frames()), (five, frames));
    assert_eq!(
        PlanesMut::with_stride(&mut owned, ST, frames, five).unwrap_err(),
        BufferError::PlanesLen { len: 7, needed: 8 }
    );
}

#[test]
fn planes_refuse_a_stride_below_the_frame_count() {
    let block = [0.0f32; 16];
    let refused = BufferError::Stride {
        stride: Samples::new(2),
        frames: Samples::new(3),
    };
    assert_eq!(
        Planes::with_stride(&block, ST, Samples::new(3), Samples::new(2)).unwrap_err(),
        refused
    );
    let mut owned = block;
    assert_eq!(
        PlanesMut::with_stride(&mut owned, ST, Samples::new(3), Samples::new(2)).unwrap_err(),
        refused
    );
}

/// Plane `c` starts `c * stride` samples in, whatever lies between the planes is no part of
/// any plane, and a slice of frames keeps the stride.
#[test]
fn planes_at_a_stride_skip_the_padding_between_them() {
    let block = [1, 2, 3, 99, 99, 4, 5, 6, 99, 99, 7, 8, 9];
    let p = Planes::with_stride(
        &block,
        ChannelCount::from(3u16),
        Samples::new(3),
        Samples::new(5),
    )
    .unwrap();
    assert_eq!(p.plane(0).samples(), &[1, 2, 3]);
    assert_eq!(p.plane(1).samples(), &[4, 5, 6]);
    assert_eq!(p.plane(2).samples(), &[7, 8, 9]);
    let w = p.slice(Samples::new(1)..Samples::new(3));
    assert_eq!(w.stride(), Samples::new(5));
    assert_eq!(w.plane(2).samples(), &[8, 9]);
    let (a, b) = p.split_at(Samples::new(1));
    assert_eq!(
        (a.plane(1).samples(), b.plane(1).samples()),
        (&[4][..], &[5, 6][..])
    );
    let collected: Vec<_> = p.iter().map(|m| m.samples().to_vec()).collect();
    assert_eq!(collected, [[1, 2, 3], [4, 5, 6], [7, 8, 9]]);
}

#[test]
fn planes_report_width_as_the_plane_count_and_length_in_frames() {
    let data = [0.0f32; 18];
    let p = Planes::new(&data, ChannelCount::from(3u16), Samples::new(6)).unwrap();
    assert_eq!(p.channels(), ChannelCount::from(3u16));
    assert_eq!(p.frames(), Samples::new(6));
    assert_eq!(p.stride(), Samples::new(6));
    assert!(!p.is_empty());
    assert_eq!(p.iter().count(), 3);
}

#[test]
fn a_plane_of_zero_frames_is_a_valid_empty_view() {
    let p = Planes::<f32>::new(&[], ST, Samples::ZERO).unwrap();
    assert!(p.is_empty());
    assert_eq!(p.frames(), Samples::ZERO);
    assert_eq!(p.iter().count(), 2);
}

#[test]
fn planes_slice_applies_one_frame_range_to_every_plane() {
    let data = [0i32, 1, 2, 3, 4, 10, 11, 12, 13, 14];
    let p = Planes::new(&data, ST, Samples::new(5)).unwrap();
    let w = p.slice(Samples::new(1)..Samples::new(4));
    assert_eq!(w.frames(), Samples::new(3));
    assert_eq!(w.plane(0).samples(), &[1, 2, 3]);
    assert_eq!(w.plane(1).samples(), &[11, 12, 13]);
    let ww = w.slice(Samples::new(1)..Samples::new(2));
    assert_eq!(
        ww.plane(1).samples(),
        &[12],
        "a slice of a slice is relative"
    );
}

#[test]
#[should_panic]
fn planes_slice_past_the_end_panics() {
    let l = [0.0f32; 3];
    let _ = Planes::new(&l, ChannelCount::MONO, Samples::new(3))
        .unwrap()
        .slice(Samples::new(0)..Samples::new(4));
}

#[test]
fn planes_mut_yields_disjoint_writable_planes_that_land_in_their_own_run() {
    let mut data = [0.0f32; 9];
    {
        let mut p = PlanesMut::new(&mut data, ChannelCount::from(3u16), Samples::new(3)).unwrap();
        assert_eq!(p.channels(), ChannelCount::from(3u16));
        assert_eq!(p.frames(), Samples::new(3));
        // All three are live at once, which only holds if they are disjoint.
        let mut all: Vec<_> = p.iter_mut().collect();
        for (i, plane) in all.iter_mut().enumerate() {
            plane.samples_mut().fill(i as f32 + 1.0);
        }
        drop(all);
        p.plane_mut(1).samples_mut()[2] = 9.0;
        assert_eq!(p.plane(1).samples(), &[2.0, 2.0, 9.0]);
    }
    assert_eq!(data, [1.0, 1.0, 1.0, 2.0, 2.0, 9.0, 3.0, 3.0, 3.0]);
}

/// Writes through planes at a stride leave the padding alone and reach the right planes from
/// either end of the iteration.
#[test]
fn planes_mut_at_a_stride_write_only_the_planes() {
    let mut block = [0i16; 10];
    {
        let mut p = PlanesMut::with_stride(
            &mut block,
            ChannelCount::QUAD,
            Samples::new(1),
            Samples::new(3),
        )
        .unwrap();
        let mut it = p.iter_mut();
        assert_eq!(it.len(), 4);
        it.next_back().unwrap().samples_mut().fill(4);
        it.next().unwrap().samples_mut().fill(1);
        it.next_back().unwrap().samples_mut().fill(3);
        it.next().unwrap().samples_mut().fill(2);
        assert!(it.next().is_none() && it.next_back().is_none());
    }
    assert_eq!(block, [1, 0, 0, 2, 0, 0, 3, 0, 0, 4]);
}

/// A slice narrows every plane: writes land only inside it, and `plane`,
/// `plane_mut` and `as_planes` see the slice, not the whole plane.
#[test]
fn planes_mut_slice_writes_only_its_frames_on_every_plane() {
    let mut data = [0.0f32; 12];
    {
        let mut out = PlanesMut::new(&mut data, ST, Samples::new(6)).unwrap();
        let mut w = out.slice_mut(Samples::new(2)..Samples::new(5));
        assert_eq!(w.frames(), Samples::new(3));
        w.plane_mut(0).samples_mut().fill(1.0);
        let mut inner = w.slice_mut(Samples::new(1)..Samples::new(2));
        inner.plane_mut(1).samples_mut().fill(2.0);
        assert_eq!(w.plane(1).samples(), &[0.0, 2.0, 0.0]);
    }
    assert_eq!(
        data,
        [0.0, 0.0, 1.0, 1.0, 1.0, 0.0, 0.0, 0.0, 0.0, 2.0, 0.0, 0.0]
    );
}

/// An in-place kernel reads the current frame of another channel while it
/// writes: `as_planes` reads what is there now.
#[test]
fn planes_mut_reads_as_planes_of_its_current_contents() {
    let mut data = [1.0f32, 2.0, 3.0, 4.0];
    let mut out = PlanesMut::new(&mut data, ST, Samples::new(2)).unwrap();
    out.plane_mut(0).samples_mut()[1] = 9.0;
    let read = out.as_planes();
    assert_eq!(read.channels(), out.channels());
    assert_eq!(read.plane(0).samples(), &[1.0, 9.0]);
    assert_eq!(
        read.slice(Samples::new(1)..Samples::new(2))
            .plane(1)
            .samples(),
        &[4.0]
    );
}

#[test]
#[should_panic(expected = "out of bounds")]
fn planes_mut_slice_past_the_end_panics() {
    let mut l = [0.0f32; 2];
    let mut out = PlanesMut::new(&mut l, ChannelCount::MONO, Samples::new(2)).unwrap();
    let _ = out.slice_mut(Samples::new(1)..Samples::new(3));
}

/// A channel range is the planes of one bus within a block of several, at the block's stride;
/// the buffer's frame range narrows to a block shorter than the room it was laid out with.
#[test]
fn a_channel_range_views_one_bus_of_a_block() {
    // Three buses of 2, 1 and 3 channels, six channels of room for four frames each.
    let mut buf = PlanesBuf::<i16>::zero(ChannelCount::from(6u16), Samples::new(4));
    for (c, mut plane) in buf.as_planes_mut().iter_mut().enumerate() {
        plane.samples_mut().fill(c as i16);
    }
    let all = buf.as_planes();
    let bus = all.slice_channels(2..3);
    assert_eq!(
        (bus.channels(), bus.plane(0).samples()),
        (ChannelCount::MONO, &[2, 2, 2, 2][..])
    );
    let wide = all
        .slice_channels(3..6)
        .slice(Samples::new(0)..Samples::new(2));
    assert_eq!(wide.channels(), ChannelCount::from(3u16));
    assert_eq!(wide.plane(2).samples(), &[5, 5]);
    assert_eq!(all.slice_channels(0..0).channels(), ChannelCount::EMPTY);
    assert!(all.get_slice_channels(4..7).is_none());
    let reversed = core::ops::Range { start: 5, end: 2 };
    assert!(all.get_slice_channels(reversed).is_none());
}

#[test]
#[should_panic(expected = "out of bounds")]
fn a_channel_range_past_the_width_panics() {
    let data = [0.0f32; 4];
    let _ = Planes::new(&data, ST, Samples::new(2))
        .unwrap()
        .slice_channels(1..3);
}

/// The two sides of a channel split write at once, each only its own channels.
#[test]
fn split_channels_mut_gives_two_disjoint_buses() {
    for at in 0..=4usize {
        let mut data = [0i16; 12];
        {
            let mut p = PlanesMut::new(&mut data, ChannelCount::QUAD, Samples::new(3)).unwrap();
            let (mut a, mut b) = p.split_channels_mut(at);
            assert_eq!((a.channels().count(), b.channels().count()), (at, 4 - at));
            for mut plane in a.iter_mut() {
                plane.samples_mut().fill(1);
            }
            for mut plane in b.iter_mut() {
                plane.samples_mut().fill(2);
            }
        }
        let want: Vec<i16> = (0..12).map(|i| if i / 3 < at { 1 } else { 2 }).collect();
        assert_eq!(data.to_vec(), want, "split at {at}");
    }
}

#[test]
fn slice_channels_mut_writes_only_those_channels() {
    let mut data = [0i16; 8];
    {
        let mut p = PlanesMut::new(&mut data, ChannelCount::QUAD, Samples::new(2)).unwrap();
        p.slice_channels_mut(1..3).silence();
        for mut plane in p.slice_channels_mut(1..3).iter_mut() {
            plane.samples_mut().fill(7);
        }
    }
    assert_eq!(data, [0, 0, 7, 7, 7, 7, 0, 0]);
}

#[test]
fn the_default_planes_is_the_empty_view_with_no_channel() {
    let empty = Planes::<f32>::default();
    assert_eq!(empty.channels().count(), 0);
    assert_eq!(empty.channels(), ChannelCount::EMPTY);
    assert_eq!(empty.frames(), Samples::new(0));
    assert!(empty.get_plane(0).is_none());
}

#[test]
fn the_default_planes_mut_is_the_empty_view_with_no_channel() {
    let mut empty = PlanesMut::<f32>::default();
    assert_eq!(empty.channels().count(), 0);
    assert_eq!(empty.channels(), ChannelCount::EMPTY);
    assert_eq!(empty.frames(), Samples::new(0));
    assert!(empty.get_plane(0).is_none());
    assert!(empty.get_plane_mut(0).is_none());
    assert!(empty.iter_mut().next().is_none());
}
