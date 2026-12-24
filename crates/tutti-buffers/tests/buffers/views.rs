//! The views' one vocabulary: checked access, named iterators, equality over
//! the frames a view covers, splits, `from_vecs`, conversions between views.

use core::iter::FusedIterator;
use tutti_buffers::{ChannelCount, ChannelIndex};
use tutti_buffers::{
    Interleaved, InterleavedMut, PlaneIter, PlaneIterMut, Planes, PlanesBuf, PlanesMut,
};
use tutti_units::Samples;

/// An owned block of the given channels, all one length.
fn chans<S: tutti_buffers::Sample>(channels: &[&[S]]) -> PlanesBuf<S> {
    PlanesBuf::from_channels(&channels.iter().map(|c| c.to_vec()).collect::<Vec<_>>()).unwrap()
}

const THREE: ChannelCount = ChannelCount::from_count(3);

#[test]
fn a_get_out_of_bounds_is_none_and_one_in_bounds_is_the_element() {
    let data = [1i16, 2, 3, 4, 5, 6];
    let buf = Interleaved::new(&data, THREE).unwrap();
    assert_eq!(buf.get_frame(1), Some(&[4, 5, 6][..]));
    assert_eq!(buf.get_frame(2), None);
    assert_eq!(buf.get_frame(usize::MAX), None, "no overflow");
    assert_eq!(buf.get_slice(1..2).unwrap().samples(), &[4, 5, 6]);
    assert!(buf.get_slice(0..3).is_none());

    let (l, r) = ([1i16, 2], [3i16, 4]);
    let owned = chans(&[&l, &r]);
    let planes = owned.as_planes();
    assert_eq!(planes.get_plane(1).unwrap(), &[3, 4]);
    assert!(planes.get_plane(2).is_none());
    assert!(planes.get_slice(0..3).is_none());
}

#[test]
fn a_get_out_of_bounds_on_a_write_view_is_none() {
    let mut data = [0i16; 6];
    let mut buf = InterleavedMut::new(&mut data, THREE).unwrap();
    assert!(buf.get_frame_mut(1).is_some());
    assert!(buf.get_frame_mut(2).is_none());
    assert!(buf.get_frame(2).is_none());
    assert!(buf.get_slice_mut(1..3).is_none());
    assert!(buf.get_slice(1..3).is_none());

    let mut owned = PlanesBuf::<i16>::zero(ChannelCount::STEREO, Samples::new(2));
    let mut planes = owned.as_planes_mut();
    assert!(planes.get_plane(1).is_some());
    assert!(planes.get_plane(2).is_none());
    assert!(planes.get_plane_mut(1).is_some());
    assert!(planes.get_plane_mut(2).is_none());
    assert!(planes.get_slice(0..3).is_none());
    assert!(planes.get_slice_mut(0..3).is_none());
    assert_eq!(
        planes.get_slice_mut(1..2).unwrap().frames(),
        Samples::new(1)
    );
}

#[test]
#[should_panic(expected = "slice 2..9 is out of bounds for 4 frames")]
fn an_interleaved_slice_panic_names_the_range_in_frames_not_samples() {
    let data = [0.0f32; 8];
    let _ = Interleaved::new(&data, ChannelCount::STEREO)
        .unwrap()
        .slice(2..9);
}

#[test]
#[should_panic(expected = "slice 2..9 is out of bounds for 4 frames")]
fn a_planes_slice_panic_names_the_range_in_frames() {
    let owned = PlanesBuf::<f32>::zero(ChannelCount::STEREO, Samples::new(4));
    let _ = owned.as_planes().slice(2..9);
}

#[test]
#[should_panic(expected = "split at 5 is past the 4 frames")]
fn a_split_past_the_end_panics_in_frames() {
    let data = [0.0f32; 8];
    let _ = Interleaved::new(&data, ChannelCount::STEREO)
        .unwrap()
        .split_at(5);
}

#[test]
#[should_panic(expected = "frame 2 is out of bounds for 2 frames")]
fn an_interleaved_frame_past_the_end_panics() {
    let data = [0.0f32; 4];
    let _ = Interleaved::new(&data, ChannelCount::STEREO)
        .unwrap()
        .frame(2);
}

#[test]
#[should_panic(expected = "channel 2 is out of bounds for 2 channels")]
fn a_plane_past_the_last_panics() {
    let (l, r) = ([0.0f32; 2], [0.0f32; 2]);
    let _ = chans(&[&l, &r]).as_planes().plane(2);
}

#[test]
fn every_view_splits_at_a_frame_into_two_that_cover_it() {
    let data = [1i16, 2, 3, 4, 5, 6];

    let buf = Interleaved::new(&data, THREE).unwrap();
    let (a, b) = buf.split_at(1);
    assert_eq!((a.samples(), b.samples()), (&data[..3], &data[3..]));
    assert_eq!((a.channels(), b.frames()), (THREE, Samples::new(1)));
    let (all, none) = buf.split_at(2);
    assert_eq!((all.frames(), none.is_empty()), (Samples::new(2), true));

    let mut owned = data;
    let mut buf = InterleavedMut::new(&mut owned, THREE).unwrap();
    let (mut a, mut b) = buf.split_at_mut(1);
    a.samples_mut().fill(0);
    b.frame_mut(0).fill(7);
    assert_eq!(owned, [0, 0, 0, 7, 7, 7]);

    let (l, r) = ([1i16, 2, 3], [4i16, 5, 6]);
    let owned = chans(&[&l, &r]);
    let planes = owned.as_planes();
    let (a, b) = planes.split_at(1);
    assert_eq!((a.plane(1), b.plane(1)), (&[4][..], &[5, 6][..]));
    assert_eq!(
        (a.channels(), b.frames()),
        (ChannelCount::STEREO, Samples::new(2))
    );
}

#[test]
fn the_frame_iterators_know_their_length_and_run_from_either_end() {
    let data = [1i16, 2, 3, 4, 5, 6, 7, 8];
    let buf = Interleaved::new(&data, ChannelCount::STEREO).unwrap();
    let mut frames = buf.iter();
    assert_eq!(frames.len(), 4);
    assert_eq!(frames.next(), Some(&[1, 2][..]));
    assert_eq!(frames.len(), 3);
    assert_eq!(frames.next_back(), Some(&[7, 8][..]));
    assert_eq!(frames.len(), 2);
    let rest: Vec<_> = frames.clone().rev().collect();
    assert_eq!(rest, [&[5, 6][..], &[3, 4][..]]);
    assert_eq!(frames.count(), 2, "a clone leaves the original unconsumed");

    let mut owned = data;
    let mut buf = InterleavedMut::new(&mut owned, ChannelCount::STEREO).unwrap();
    let it = buf.iter_mut();
    assert_eq!(it.len(), 4);
    for (i, frame) in it.rev().enumerate() {
        frame.fill(i as i16);
    }
    assert_eq!(owned, [3, 3, 2, 2, 1, 1, 0, 0]);

    let (l, r, c) = ([1i16, 2], [3i16, 4], [5i16, 6]);
    let owned = chans(&[&l, &r, &c]);
    let planes = owned.as_planes();
    let mut it: PlaneIter<'_, i16> = planes.iter();
    assert_eq!(it.len(), 3);
    assert_eq!(it.next_back().unwrap(), &[5, 6]);
    let firsts: Vec<i16> = it.clone().rev().map(|p| p[0]).collect();
    assert_eq!(firsts, [3, 1]);
    assert_eq!(it.len(), 2);
    assert_eq!(planes.iter().nth(1).unwrap(), &[3, 4]);
    assert_eq!(
        planes.slice(1..2).iter().next_back().unwrap(),
        &[6],
        "an iterator over a slice reads the slice"
    );

    let mut owned = PlanesBuf::<i16>::zero(ChannelCount::from(3), Samples::new(2));
    let mut planes = owned.as_planes_mut();
    let it: PlaneIterMut<'_, i16> = planes.iter_mut();
    assert_eq!(it.len(), 3);
    for (i, plane) in it.rev().enumerate() {
        plane.fill(i as i16 + 1);
    }
    assert_eq!(owned.to_channels(), [[3, 3], [2, 2], [1, 1]]);
}

#[test]
fn the_named_iterators_are_fused() {
    fn fused<I: FusedIterator>(mut it: I) {
        while it.next().is_some() {}
        assert!(it.next().is_none());
        assert!(it.next().is_none());
    }
    let data = [0.0f32; 4];
    fused(
        Interleaved::new(&data, ChannelCount::STEREO)
            .unwrap()
            .iter(),
    );
    let owned = PlanesBuf::<f32>::zero(ChannelCount::STEREO, Samples::new(2));
    fused(owned.as_planes().iter());
    let mut owned = [0.0f32; 4];
    fused(
        InterleavedMut::new(&mut owned, ChannelCount::STEREO)
            .unwrap()
            .iter_mut(),
    );
    let mut planes = PlanesBuf::<f32>::zero(ChannelCount::STEREO, Samples::new(2));
    fused(planes.as_planes_mut().iter_mut());
}

#[test]
fn the_read_views_iterate_by_value() {
    let data = [1.0f32, 2.0, 3.0, 4.0];
    let frames: Vec<_> = Interleaved::new(&data, ChannelCount::STEREO)
        .unwrap()
        .into_iter()
        .collect();
    assert_eq!(frames, [&[1.0, 2.0][..], &[3.0, 4.0]]);
    let (l, r) = ([1.0f32], [2.0f32]);
    let firsts: Vec<f32> = chans(&[&l, &r])
        .as_planes()
        .into_iter()
        .map(|p| p[0])
        .collect();
    assert_eq!(firsts, [1.0, 2.0]);
}

/// Two views are equal when they cover the same samples at the same width,
/// whatever slices back them and wherever in them the view starts.
#[test]
fn views_compare_the_frames_they_cover() {
    let long = [0.0f32, 1.0, 2.0, 3.0, 4.0];
    let short = [1.0f32, 2.0];
    assert_eq!(Planes::mono(&long).slice(1..3), Planes::mono(&short));
    assert_ne!(Planes::mono(&long), Planes::mono(&short));

    let (la, ra) = ([0.0f32, 1.0, 2.0, 3.0], [10.0f32, 11.0, 12.0, 13.0]);
    let (lb, rb) = ([1.0f32, 2.0], [11.0f32, 12.0]);
    let (a, b) = (chans(&[&la, &ra]), chans(&[&lb, &rb]));
    let (a, b) = (a.as_planes(), b.as_planes());
    assert_eq!(a.slice(1..3), b);
    assert_ne!(a, b, "the whole of `a` is not `b`");
    assert_ne!(a.slice(0..2), b, "another window of `a`");

    let owned = PlanesBuf::from_channels(&[lb.to_vec(), rb.to_vec()]).unwrap();
    assert_eq!(owned.as_planes(), b, "owned planes are the table");

    let wide = chans(&[&lb, &rb, &lb]);
    assert_ne!(wide.as_planes(), b, "another width");

    let st = ChannelCount::STEREO;
    let ia = [0.0f32, 1.0, 2.0, 3.0, 4.0, 5.0];
    let ib = [2.0f32, 3.0];
    assert_eq!(
        Interleaved::new(&ia, st).unwrap().slice(1..2),
        Interleaved::new(&ib, st).unwrap()
    );
    assert_ne!(
        Interleaved::new(&ia[..4], st).unwrap(),
        Interleaved::new(&ia[..4], ChannelCount::QUAD).unwrap(),
        "the same samples at another width"
    );
    let (pa, pb) = (chans(&[&la, &ra]), chans(&[&la[1..3], &ra[1..3]]));
    assert_eq!(pa.as_planes().slice(1..3), pb.as_planes());
}

#[test]
fn a_two_channel_planes_slices_both_planes() {
    let (l, r) = ([1i16, 2, 3, 4], [5i16, 6, 7, 8]);
    let owned = chans(&[&l, &r]);
    let mid = owned.as_planes().slice(1..3);
    assert_eq!((mid.plane(0), mid.plane(1)), (&[2, 3][..], &[6, 7][..]));
    assert_eq!(mid.channels(), ChannelCount::STEREO);
}

#[test]
fn planes_buf_views_read_the_run_it_owns() {
    let buf = PlanesBuf::from_channels(&[vec![1i16, 2, 3], vec![4, 5, 6]]).unwrap();
    let view = buf.as_planes();
    assert_eq!(view.channels(), ChannelCount::STEREO);
    assert_eq!(view.frames(), Samples::new(3));
    assert_eq!(view.plane(1), &[4, 5, 6]);
    assert_eq!(view.slice(1..3).plane(0), &[2, 3]);
    assert_eq!(buf.to_channels(), [vec![1, 2, 3], vec![4, 5, 6]]);

    assert_eq!(
        PlanesBuf::<i16>::from_channels(&[]).unwrap().channels(),
        ChannelCount::EMPTY
    );
    assert_eq!(
        PlanesBuf::from_channels(&[vec![0i16; 3], vec![0i16; 2]]).unwrap_err(),
        tutti_buffers::BufferError::RaggedPlane {
            plane: ChannelIndex::new(1).unwrap(),
            expected: Samples::new(3),
            found: Samples::new(2)
        }
    );
}

#[test]
fn planes_buf_mut_views_write_in_place_and_iterate_both_ways() {
    let mut buf = PlanesBuf::<i16>::zero(ChannelCount::STEREO, Samples::new(4));
    let capacity = buf.as_planes().plane(0).as_ptr();
    {
        let mut out = buf.as_planes_mut();
        assert_eq!(out.frames(), Samples::new(4));
        for (c, plane) in out.slice_mut(1..3).iter_mut().enumerate() {
            plane.fill(c as i16 + 1);
        }
        out.plane_mut(1)[3] = 9;
        assert_eq!(out.as_planes().plane(1), &[0, 2, 2, 9]);
        let read = Planes::from(out);
        assert_eq!(read.plane(0), &[0, 1, 1, 0]);
    }
    assert_eq!(buf.to_channels(), [vec![0, 1, 1, 0], vec![0, 2, 2, 9]]);
    assert_eq!(buf.as_planes().plane(0).as_ptr(), capacity);

    let mut quad = PlanesBuf::<i16>::zero(ChannelCount::QUAD, Samples::new(2));
    let mut out = quad.as_planes_mut();
    let mut it = out.iter_mut();
    assert_eq!(it.len(), 4);
    it.next_back().unwrap().fill(4);
    it.next().unwrap().fill(1);
    it.next_back().unwrap().fill(3);
    it.next().unwrap().fill(2);
    assert!(it.next().is_none() && it.next_back().is_none());
    assert_eq!(
        quad.to_channels(),
        [vec![1, 1], vec![2, 2], vec![3, 3], vec![4, 4]]
    );
}

/// Appending lays every channel out again with the new frames after the old: the channels
/// keep their samples, and growth reserved first moves nothing.
#[test]
fn planes_buf_append_keeps_every_channel_in_order() {
    let st = ChannelCount::STEREO;
    let mut buf = PlanesBuf::<f32>::new(st);
    buf.reserve(Samples::new(6));
    buf.append(Interleaved::new(&[1.0, 2.0, 3.0, 4.0], st).unwrap())
        .unwrap();
    let at = buf.as_planes().plane(0).as_ptr();
    buf.append(Interleaved::new(&[5.0, 6.0], st).unwrap())
        .unwrap();
    assert_eq!(buf.frames(), Samples::new(3));
    assert_eq!(
        buf.to_channels(),
        [vec![1.0, 3.0, 5.0], vec![2.0, 4.0, 6.0]]
    );
    assert_eq!(buf.as_planes().plane(0).as_ptr(), at, "no reallocation");

    let other = PlanesBuf::from_channels(&[vec![7.0f32], vec![8.0]]).unwrap();
    buf.append_planes(other.as_planes()).unwrap();
    assert_eq!(
        buf.to_channels(),
        [vec![1.0, 3.0, 5.0, 7.0], vec![2.0, 4.0, 6.0, 8.0]]
    );

    let before = buf.clone();
    assert_eq!(
        buf.append(Interleaved::new(&[0.0], ChannelCount::MONO).unwrap()),
        Err(tutti_buffers::BufferError::WidthMismatch {
            src: ChannelCount::MONO,
            dst: st
        })
    );
    assert_eq!(buf, before, "a refused block appends nothing");
}

/// Appending one block at a time moves the channels a logarithmic number of times, not once per
/// block, and reserved room is not moved at all.
#[test]
fn planes_buf_appends_without_moving_every_time() {
    let channels = ChannelCount::QUAD;
    let block: Vec<i32> = (0..4 * 10).collect();
    let block = Interleaved::new(&block, channels).unwrap();
    let count_moves = |mut buf: PlanesBuf<i32>| {
        let mut starts = Vec::new();
        for _ in 0..1000 {
            buf.append(block).unwrap();
            starts.push(buf.as_planes().plane(3).as_ptr());
        }
        assert_eq!(buf.frames(), Samples::new(10_000));
        for (c, plane) in buf.as_planes().iter().enumerate() {
            let expected = (0..10_000).map(|i| (i % 10 * 4 + c) as i32);
            assert!(plane.iter().copied().eq(expected), "channel {c}");
        }
        starts.dedup();
        starts.len() - 1
    };
    assert!(count_moves(PlanesBuf::new(channels)) <= 10);
    let capacity = Samples::new(10_000);
    assert_eq!(count_moves(PlanesBuf::with_capacity(channels, capacity)), 0);
    let mut reserved = PlanesBuf::new(channels);
    reserved.reserve(capacity);
    assert_eq!(count_moves(reserved), 0);
}

/// The room to append is not part of a buffer: it is not compared, mapped or cloned.
#[test]
fn planes_buf_hides_its_spare_room() {
    let st = ChannelCount::STEREO;
    let block = Interleaved::new(&[1i16, 2, 3, 4], st).unwrap();
    let mut roomy = PlanesBuf::with_capacity(st, Samples::new(100));
    roomy.append(block).unwrap();
    let exact = PlanesBuf::from_channels(&[vec![1i16, 3], vec![2, 4]]).unwrap();
    assert!(roomy.as_planes().stride() > roomy.frames());
    assert_eq!(roomy, exact);
    assert_eq!(roomy.clone().as_planes().stride(), Samples::new(2));
    assert_eq!(roomy.clone(), exact);

    let mut calls = 0;
    let doubled = roomy.map(|sample| {
        calls += 1;
        sample * 2
    });
    assert_eq!(calls, 4);
    assert_eq!(doubled.to_channels(), [vec![2, 6], vec![4, 8]]);

    roomy.append(block).unwrap();
    assert_eq!(roomy.to_channels(), [vec![1, 3, 1, 3], vec![2, 4, 2, 4]]);

    // Reserving more room keeps the samples.
    roomy.reserve(Samples::new(1000));
    roomy.append(block).unwrap();
    assert_eq!(roomy.as_planes().plane(1), [2, 4, 2, 4, 2, 4]);

    let mut empty = PlanesBuf::<i16>::new(ChannelCount::EMPTY);
    empty
        .append(Interleaved::new(&[], ChannelCount::EMPTY).unwrap())
        .unwrap();
    empty.reserve(Samples::new(10));
    assert_eq!(empty, empty.clone());
}

/// The defaults are the views that need no width: no samples, no frames.
#[test]
fn the_default_views_are_empty() {
    let planes = Planes::<f32>::default();
    assert!(planes.is_empty());
    assert_eq!((planes.channels().count(), planes.iter().len()), (0, 0));
    assert!(planes.get_plane(0).is_none());
    assert_eq!(planes, Planes::default());
    let mut out = PlanesMut::<f32>::default();
    assert!(out.is_empty());
    assert_eq!((out.channels().count(), out.iter().len()), (0, 0));
    assert!(out.get_plane_mut(0).is_none());
}

#[test]
fn debug_names_the_frames_and_the_layout_not_the_samples() {
    let data = [123.456f32, 789.0, 1.0, 2.0];
    let text = format!(
        "{:?}",
        Interleaved::new(&data, ChannelCount::STEREO).unwrap()
    );
    assert!(text.contains("frames") && text.contains("Stereo"), "{text}");
    assert!(!text.contains("123"), "{text}");
    let text = format!("{:?}", Planes::mono(&data));
    assert!(text.contains("frames") && !text.contains("789"), "{text}");
    let (l, r) = ([5.5f32], [6.5f32]);
    let text = format!("{:?}", chans(&[&l, &r]).as_planes());
    assert!(text.contains("frames") && !text.contains("6.5"), "{text}");
}

#[test]
fn a_write_view_converts_into_its_read_view_and_lends_its_samples() {
    let mut data = [1i16, 2, 3, 4];
    let buf: Interleaved<'_, i16> = InterleavedMut::new(&mut data, ChannelCount::STEREO)
        .unwrap()
        .into();
    assert_eq!(buf.frames(), Samples::new(2));

    let mut block = [1i16, 2, 3, 4];
    let planes: Planes<'_, i16> = PlanesMut::new(&mut block, ChannelCount::STEREO)
        .unwrap()
        .into();
    assert_eq!(planes.plane(1), &[3, 4]);

    let mut data = [0i16; 4];
    let flat: &mut [i16] = InterleavedMut::new(&mut data, ChannelCount::STEREO)
        .unwrap()
        .into_samples_mut();
    flat[3] = 7;
    assert_eq!(data, [0, 0, 0, 7]);
}

#[test]
fn the_views_read_and_write_as_slices_through_as_ref_and_as_mut() {
    let mut data = [1i16, 2, 3, 4];
    let buf = Interleaved::new(&data, ChannelCount::STEREO).unwrap();
    assert_eq!(buf.as_ref(), &[1, 2, 3, 4]);
    let mut buf = InterleavedMut::new(&mut data, ChannelCount::STEREO).unwrap();
    AsMut::<[i16]>::as_mut(&mut buf)[0] = 9;
    assert_eq!(AsRef::<[i16]>::as_ref(&buf), &[9, 2, 3, 4]);
}

#[test]
fn a_read_view_is_copy_and_a_write_view_reborrows() {
    let data = [1.0f32, 2.0];
    let planes = Planes::mono(&data);
    let again = planes;
    assert_eq!(
        (planes.frames(), again.frames()),
        (Samples::new(2), Samples::new(2))
    );
    let mut owned = [0.0f32; 4];
    let mut buf = InterleavedMut::new(&mut owned, ChannelCount::STEREO).unwrap();
    buf.reborrow().frame_mut(0).fill(1.0);
    buf.reborrow().frame_mut(1).fill(2.0);
    assert_eq!(buf.as_interleaved().samples(), &[1.0, 1.0, 2.0, 2.0]);
}

/// The accessors are `const`: a count and a width are known at compile time
/// for a view over a constant.
#[test]
fn the_accessors_are_const() {
    const DATA: [f32; 6] = [0.0; 6];
    const MONO: Samples = Planes::mono(&DATA).frames();
    const LAYOUT: ChannelCount = Interleaved::mono(&DATA).channels();
    assert_eq!(MONO, Samples::new(6));
    assert_eq!(LAYOUT, ChannelCount::MONO);
}

fn assert_send_sync<T: Send + Sync>() {}

/// Every view and iterator crosses threads: a compile-time assertion.
#[test]
fn the_views_and_their_iterators_are_send_and_sync() {
    assert_send_sync::<Interleaved<'_>>();
    assert_send_sync::<InterleavedMut<'_>>();
    assert_send_sync::<Planes<'_>>();
    assert_send_sync::<PlanesMut<'_>>();
    assert_send_sync::<PlaneIter<'_>>();
    assert_send_sync::<PlaneIterMut<'_>>();
    assert_send_sync::<Interleaved<'_, tutti_buffers::I24>>();
}

/// After `silence`, every sample of every plane is zero and the view's frame
/// count is unchanged.
#[test]
fn silence_leaves_every_sample_of_every_plane_zero_and_the_frame_count_unchanged() {
    let mut block = [1.0f32, 1.0, 1.0, 1.0, -2.0, -2.0, -2.0, -2.0];
    let mut out = PlanesMut::new(&mut block, ChannelCount::STEREO).unwrap();
    out.silence();
    assert_eq!(out.frames(), Samples::new(4));
    assert_eq!(out.channels().count(), 2);
    assert_eq!(block, [0.0; 8]);
}

/// A narrowed view silences only the frames it covers.
#[test]
fn silence_of_a_narrowed_view_spares_the_frames_outside_it() {
    let mut block = [1.0f32, 1.0, 1.0, 1.0, 2.0, 2.0, 2.0, 2.0];
    let mut out = PlanesMut::new(&mut block, ChannelCount::STEREO).unwrap();
    out.slice_mut(1..3).silence();
    assert_eq!(block, [1.0, 0.0, 0.0, 1.0, 2.0, 0.0, 0.0, 2.0]);
}

/// A block is the arm of its own width, and a write through the arm is a write
/// in the caller's channel: no copy stands between them.
#[test]
fn a_block_by_width_is_its_own_width_and_writes_through() {
    use tutti_buffers::{Block, BlockByWidth};

    let mut wide = [0.0f64; 4];
    let mut block = Block::new(
        Planes::default(),
        PlanesMut::new(&mut wide, ChannelCount::MONO).expect("one plane"),
    )
    .expect("equal lengths");
    let BlockByWidth::F64(io) = block.by_width() else {
        panic!("an f64 block is the F64 arm");
    };
    io.output().plane_mut(0).fill(0.1);
    assert_eq!(wide, [0.1; 4]);

    let mut narrow = [0.0f32; 4];
    let mut block = Block::new(
        Planes::default(),
        PlanesMut::new(&mut narrow, ChannelCount::MONO).expect("one plane"),
    )
    .expect("equal lengths");
    assert!(matches!(block.by_width(), BlockByWidth::F32(_)));
}

/// An `InterleavedBuf` holds whole frames of its width: the constructors refuse what a view
/// refuses, the views read what it holds, and append refuses another width.
#[test]
fn interleaved_buf_owns_whole_frames_of_one_width() {
    use tutti_buffers::{BufferError, InterleavedBuf};
    let st = ChannelCount::STEREO;
    let none = InterleavedBuf::<f32>::new(ChannelCount::EMPTY);
    assert_eq!((none.frames(), none.is_empty()), (Samples::ZERO, true));
    assert_eq!(
        InterleavedBuf::<f32>::from_vec(vec![0.0; 2], ChannelCount::EMPTY),
        Err(BufferError::PartialFrame {
            len: 2,
            width: ChannelCount::EMPTY
        })
    );
    assert!(matches!(
        InterleavedBuf::from_vec(vec![0.0f32; 3], st),
        Err(BufferError::PartialFrame { .. })
    ));
    let mut buf = InterleavedBuf::<f32>::zero(st, Samples::new(2));
    buf.as_interleaved_mut().samples_mut()[3] = 0.5;
    assert_eq!(buf.frames(), Samples::new(2));
    assert_eq!(buf.as_interleaved().frame(1), &[0.0, 0.5]);
    buf.append(Interleaved::new(&[1.0, 2.0], st).unwrap())
        .unwrap();
    assert_eq!(buf.clone().into_vec(), [0.0, 0.0, 0.0, 0.5, 1.0, 2.0]);
    assert_eq!(
        buf.append(Interleaved::new(&[1.0], ChannelCount::MONO).unwrap()),
        Err(BufferError::WidthMismatch {
            src: ChannelCount::MONO,
            dst: st
        })
    );
    buf.clear();
    assert!(buf.is_empty());
    assert_eq!(buf.channels(), st);
}

/// **A mono buffer is a one-channel view**: any slice is one, in either layout, with a frame per
/// value, and the one channel of the planar view is the slice itself.
#[test]
fn a_slice_is_a_one_channel_view_in_either_layout() {
    let mut data = [1i16, 2, 3, 4];
    let planes = Planes::mono(&data);
    assert_eq!(
        (planes.channels(), planes.frames()),
        (ChannelCount::MONO, Samples::new(4))
    );
    assert_eq!(planes.plane(0), &[1, 2, 3, 4]);
    let flat = Interleaved::mono(&data);
    assert_eq!(
        (flat.channels(), flat.frames()),
        (ChannelCount::MONO, Samples::new(4))
    );
    assert_eq!(flat.samples(), &[1, 2, 3, 4]);
    assert!(Planes::<f32>::mono(&[]).is_empty());
    assert!(Interleaved::<f32>::mono(&[]).is_empty());

    let mut out = PlanesMut::mono(&mut data);
    assert_eq!(out.channels(), ChannelCount::MONO);
    out.plane_mut(0)[3] = 9;
    let mut flat = InterleavedMut::mono(&mut data);
    assert_eq!(flat.frames(), Samples::new(4));
    flat.samples_mut()[0] = 7;
    assert_eq!(data, [7, 2, 3, 9]);
}

/// A frame range is any `RangeBounds<usize>`: open ends, inclusive ends, and an inclusive end
/// at `usize::MAX` (one past it does not exist) are all refused or read by the same rule.
#[test]
fn a_frame_range_is_any_range_of_usize() {
    let data: Vec<i16> = (0..8).collect();
    let buf = Interleaved::new(&data, ChannelCount::STEREO).unwrap();
    assert_eq!(buf.slice(..).samples(), &data[..]);
    assert_eq!(buf.slice(1..).samples(), &data[2..]);
    assert_eq!(buf.slice(..=1).samples(), &data[..4]);
    assert_eq!(buf.slice(1..=2).samples(), &data[2..6]);
    assert!(buf.get_slice(..=3).is_some());
    assert!(buf.get_slice(..=4).is_none());
    assert!(buf.get_slice(0..=usize::MAX).is_none(), "no overflow");
    let (start, end) = (3, 2);
    assert!(buf.get_slice(start..end).is_none(), "a reversed range");

    let planes = PlanesBuf::<i16>::zero(ChannelCount::STEREO, Samples::new(4));
    assert_eq!(planes.as_planes().slice(1..=2).frames(), Samples::new(2));
    assert_eq!(planes.as_planes().slice(..).frames(), Samples::new(4));
    assert!(planes.as_planes().get_slice(2..5).is_none());
}

/// No channels is a width, and a view of it has no frames: nothing indexes into it.
#[test]
fn a_view_of_no_channels_has_no_frames_to_slice_or_read() {
    let planes = Planes::<f32>::default();
    assert!(planes.get_slice(0..1).is_none());
    assert_eq!(planes.slice(..).frames(), Samples::ZERO);
    assert_eq!(planes.get_plane(0), None);
    let none = Interleaved::<f32>::new(&[], ChannelCount::EMPTY).unwrap();
    assert!(none.get_slice(0..1).is_none());
    assert_eq!(none.slice(..).frames(), Samples::ZERO);
}
