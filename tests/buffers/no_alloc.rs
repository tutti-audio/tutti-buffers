//! The conversions allocate nothing: they write into the destination the caller holds.

use assert_no_alloc::assert_no_alloc;
use tutti_buffers::{ChannelCount, Interleaved, InterleavedMut, PlanesBuf};
use tutti_units::Samples;

const FRAMES: usize = 64;

#[test]
fn every_conversion_runs_without_allocating() {
    let l = ChannelCount::STEREO;
    let flat: Vec<f32> = (0..2 * FRAMES).map(|i| (i as f32 * 0.37).sin()).collect();
    let planes = PlanesBuf::from_channels(
        &(0..2)
            .map(|c| flat.iter().skip(c).step_by(2).copied().collect())
            .collect::<Vec<Vec<f32>>>(),
    )
    .unwrap();
    let (mut pcm, mut inter) = (vec![0i16; 2 * FRAMES], vec![0i16; 2 * FRAMES]);
    let mut split = PlanesBuf::<i16>::zero(l, Samples::new(FRAMES));
    let mut mono = vec![0i16; 2 * FRAMES];
    let planar = planes.as_planes();
    assert_no_alloc(|| {
        for _ in 0..100 {
            InterleavedMut::new(&mut pcm, l)
                .unwrap()
                .convert_from(Interleaved::new(&flat, l).unwrap())
                .unwrap();
            InterleavedMut::new(&mut inter, l)
                .unwrap()
                .interleave_from(planar)
                .unwrap();
            split
                .as_planes_mut()
                .deinterleave_from(Interleaved::new(&flat, l).unwrap())
                .unwrap();
            InterleavedMut::mono(&mut mono)
                .convert_from(Interleaved::mono(&flat))
                .unwrap();
        }
    });
    assert_eq!(
        pcm, inter,
        "the two layouts of one signal convert to the same samples"
    );
    assert!(pcm.iter().any(|&s| s != 0), "the conversions wrote silence");
}
