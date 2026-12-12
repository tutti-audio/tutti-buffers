//! The conversions allocate nothing: they write into the destination the caller holds.

use assert_no_alloc::assert_no_alloc;
use tutti_buffers::{ChannelLayout, Interleaved, InterleavedMut, Mono, MonoMut, Planes, PlanesMut};

const FRAMES: usize = 64;

#[test]
fn every_conversion_runs_without_allocating() {
    let l = ChannelLayout::STEREO;
    let flat: Vec<f32> = (0..2 * FRAMES).map(|i| (i as f32 * 0.37).sin()).collect();
    let planes: Vec<Vec<f32>> = (0..2)
        .map(|c| flat.iter().skip(c).step_by(2).copied().collect())
        .collect();
    let (mut pcm, mut inter) = (vec![0i16; 2 * FRAMES], vec![0i16; 2 * FRAMES]);
    let mut split = vec![vec![0i16; FRAMES]; 2];
    let mut mono = vec![0i16; 2 * FRAMES];
    let planar = Planes::from_vecs(&planes).unwrap();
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
            PlanesMut::from_vecs(&mut split)
                .unwrap()
                .deinterleave_from(Interleaved::new(&flat, l).unwrap())
                .unwrap();
            MonoMut::new(&mut mono)
                .convert_from(Mono::new(&flat))
                .unwrap();
        }
    });
    assert_eq!(
        pcm, inter,
        "the two layouts of one signal convert to the same samples"
    );
    assert!(pcm.iter().any(|&s| s != 0), "the conversions wrote silence");
}
