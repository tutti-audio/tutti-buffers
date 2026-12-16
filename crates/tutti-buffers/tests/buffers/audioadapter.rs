//! The `audioadapter` impls read and write what the views' own accessors do, and a view goes
//! through `rubato` without allocating.

use assert_no_alloc::assert_no_alloc;
use audioadapter::{Adapter, AdapterMut};
use rubato::{Fft, FixedSync, Resampler};
use tutti_buffers::{ChannelCount, I24, Interleaved, InterleavedMut, Planes, PlanesMut, Sample};
use tutti_units::Samples;

const CHANNELS: usize = 3;
const FRAMES: usize = 5;
/// Planes sit `STRIDE` frames apart, so each has `STRIDE - FRAMES` padding samples after it.
const STRIDE: usize = 7;

/// A distinct sample for each of `n` positions in every format.
fn sample<S: Sample>(n: usize) -> S {
    S::from_f64((n as f64 + 1.0) / 64.0)
}

fn width() -> ChannelCount {
    ChannelCount::from_count(CHANNELS as u16)
}

fn planar_block<S: Sample>() -> Vec<S> {
    let mut block = vec![S::SILENCE; (CHANNELS - 1) * STRIDE + FRAMES];
    for c in 0..CHANNELS {
        for f in 0..FRAMES {
            block[c * STRIDE + f] = sample(c * FRAMES + f);
        }
    }
    block
}

fn interleaved_block<S: Sample>() -> Vec<S> {
    let mut block = vec![S::SILENCE; CHANNELS * FRAMES];
    for c in 0..CHANNELS {
        for f in 0..FRAMES {
            block[f * CHANNELS + c] = sample(c * FRAMES + f);
        }
    }
    block
}

fn planes<S: Sample>(block: &[S]) -> Planes<'_, S> {
    Planes::with_stride(block, width(), Samples::new(FRAMES), Samples::new(STRIDE)).unwrap()
}

fn planes_mut<S: Sample>(block: &mut [S]) -> PlanesMut<'_, S> {
    PlanesMut::with_stride(block, width(), Samples::new(FRAMES), Samples::new(STRIDE)).unwrap()
}

/// Every read and copy of `a` is the sample the accessor `at` gives.
fn check_reads<S: Sample>(a: &dyn Adapter<S>, at: &dyn Fn(usize, usize) -> S) {
    assert_eq!((a.channels(), a.frames()), (CHANNELS, FRAMES));
    for c in 0..CHANNELS {
        for f in 0..FRAMES {
            assert_eq!(a.read_sample(c, f), Some(at(c, f)), "sample ({c}, {f})");
        }
    }
    assert_eq!(a.read_sample(CHANNELS, 0), None);
    assert_eq!(a.read_sample(0, FRAMES), None);

    let mut out = [S::SILENCE; FRAMES + 2];
    for c in 0..CHANNELS {
        for skip in 0..=FRAMES {
            let n = a.copy_from_channel_to_slice(c, skip, &mut out);
            assert_eq!(n, FRAMES.saturating_sub(skip));
            for (i, got) in out[..n].iter().enumerate() {
                assert_eq!(*got, at(c, skip + i));
            }
        }
        assert_eq!(a.copy_from_channel_to_slice(c, 0, &mut out[..2]), 2);
    }
    assert_eq!(a.copy_from_channel_to_slice(CHANNELS, 0, &mut out), 0);
    for f in 0..FRAMES {
        for skip in 0..=CHANNELS {
            let n = a.copy_from_frame_to_slice(f, skip, &mut out);
            assert_eq!(n, CHANNELS.saturating_sub(skip));
            for (i, got) in out[..n].iter().enumerate() {
                assert_eq!(*got, at(skip + i, f));
            }
        }
    }
    assert_eq!(a.copy_from_frame_to_slice(FRAMES, 0, &mut out), 0);
}

/// One call of `AdapterMut`, with the arguments the trait names.
#[derive(Clone, Debug)]
enum Op<S> {
    Write(usize, usize, S),
    FillWith(S),
    FillChannel(usize, S),
    FillFrame(usize, S),
    FillFrames(usize, usize, S),
    SliceToChannel(usize, usize, Vec<S>),
    SliceToFrame(usize, usize, Vec<S>),
    FramesWithin(usize, usize, usize),
}

type Model<S> = [[S; FRAMES]; CHANNELS];

/// What the trait documents each call does to a `CHANNELS` by `FRAMES` buffer, and what it answers.
fn apply_model<S: Sample>(model: &mut Model<S>, op: &Op<S>) -> Option<(usize, usize)> {
    match op {
        Op::Write(c, f, v) => {
            *model.get_mut(*c)?.get_mut(*f)? = *v;
            Some((0, 0))
        }
        Op::FillWith(v) => {
            *model = [[*v; FRAMES]; CHANNELS];
            Some((0, 0))
        }
        Op::FillChannel(c, v) => {
            *model.get_mut(*c)? = [*v; FRAMES];
            Some((0, 0))
        }
        Op::FillFrame(f, v) => {
            if *f >= FRAMES {
                return None;
            }
            model.iter_mut().for_each(|plane| plane[*f] = *v);
            Some((0, 0))
        }
        Op::FillFrames(start, count, v) => {
            if start + count > FRAMES {
                return None;
            }
            model
                .iter_mut()
                .for_each(|plane| plane[*start..start + count].fill(*v));
            Some((*count, 0))
        }
        Op::SliceToChannel(c, skip, run) => {
            if *c >= CHANNELS || *skip >= FRAMES {
                return Some((0, 0));
            }
            let n = (FRAMES - skip).min(run.len());
            model[*c][*skip..skip + n].copy_from_slice(&run[..n]);
            Some((n, 0))
        }
        Op::SliceToFrame(f, skip, run) => {
            if *f >= FRAMES || *skip >= CHANNELS {
                return Some((0, 0));
            }
            let n = (CHANNELS - skip).min(run.len());
            for i in 0..n {
                model[skip + i][*f] = run[i];
            }
            Some((n, 0))
        }
        Op::FramesWithin(src, dest, count) => {
            if src + count > FRAMES || dest + count > FRAMES {
                return None;
            }
            for plane in model.iter_mut() {
                let before = *plane;
                plane[*dest..dest + count].copy_from_slice(&before[*src..src + count]);
            }
            Some((*count, 0))
        }
    }
}

/// The same call on the adapter, answered the way `apply_model` answers.
fn apply_adapter<S: Sample>(a: &mut dyn AdapterMut<S>, op: &Op<S>) -> Option<(usize, usize)> {
    match op {
        Op::Write(c, f, v) => a.write_sample(*c, *f, v).map(|clipped| {
            assert!(!clipped, "the same format never clips");
            (0, 0)
        }),
        Op::FillWith(v) => {
            a.fill_with(v);
            Some((0, 0))
        }
        Op::FillChannel(c, v) => a.fill_channel_with(*c, v).map(|()| (0, 0)),
        Op::FillFrame(f, v) => a.fill_frame_with(*f, v).map(|()| (0, 0)),
        Op::FillFrames(start, count, v) => a.fill_frames_with(*start, *count, v).map(|n| (n, 0)),
        Op::SliceToChannel(c, skip, run) => Some(a.copy_from_slice_to_channel(*c, *skip, run)),
        Op::SliceToFrame(f, skip, run) => Some(a.copy_from_slice_to_frame(*f, *skip, run)),
        Op::FramesWithin(src, dest, count) => {
            a.copy_frames_within(*src, *dest, *count).map(|n| (n, 0))
        }
    }
}

fn ops<S: Sample>() -> Vec<Op<S>> {
    let (v, w): (S, S) = (sample(40), sample(41));
    let run: Vec<S> = (50..56).map(sample).collect();
    let mut all = vec![
        Op::Write(1, 2, v),
        Op::Write(CHANNELS, 0, v),
        Op::Write(0, FRAMES, v),
        Op::FillWith(v),
        Op::FillChannel(1, v),
        Op::FillChannel(CHANNELS, v),
        Op::FillFrame(2, w),
        Op::FillFrame(FRAMES, w),
        Op::FillFrames(1, 2, v),
        Op::FillFrames(0, FRAMES, v),
        Op::FillFrames(3, FRAMES, v),
        Op::SliceToChannel(2, 1, run.clone()),
        Op::SliceToChannel(2, 0, run[..2].to_vec()),
        Op::SliceToChannel(2, FRAMES, run.clone()),
        Op::SliceToChannel(CHANNELS, 0, run.clone()),
        Op::SliceToFrame(3, 1, run.clone()),
        Op::SliceToFrame(3, 0, run[..2].to_vec()),
        Op::SliceToFrame(FRAMES, 0, run.clone()),
        Op::SliceToFrame(0, CHANNELS, run.clone()),
        Op::FramesWithin(0, 3, 3),
        Op::FramesWithin(3, 0, 3),
    ];
    for (src, dest, count) in [
        (0, 2, 3),
        (2, 0, 3),
        (1, 1, 4),
        (0, 0, 0),
        (4, 1, 1),
        (0, 0, FRAMES),
    ] {
        all.push(Op::FramesWithin(src, dest, count));
    }
    all
}

/// Builds the adapter over a block and hands it to the closure.
type With<S> = fn(&mut [S], &mut dyn FnMut(&mut dyn AdapterMut<S>));

/// Runs each op on the adapter `with` builds over a fresh block and on the model, and checks the
/// answers and every sample the block holds, read through `read` (the view's own accessor), agree.
/// Samples outside the planes (the padding) must not change.
fn check_writes<S: Sample>(
    fresh: fn() -> Vec<S>,
    with: With<S>,
    read: fn(&[S], usize, usize) -> S,
) {
    for op in ops::<S>() {
        let mut block = fresh();
        let before = block.clone();
        let mut model: Model<S> =
            core::array::from_fn(|c| core::array::from_fn(|f| sample(c * FRAMES + f)));
        let mut answer = None;
        with(&mut block, &mut |a| answer = apply_adapter(a, &op));
        assert_eq!(answer, apply_model(&mut model, &op), "{op:?}");
        for (c, plane) in model.iter().enumerate() {
            for (f, expected) in plane.iter().enumerate() {
                assert_eq!(read(&block, c, f), *expected, "{op:?} at ({c}, {f})");
            }
        }
        let mut untouched = before;
        for c in 0..CHANNELS {
            for f in 0..FRAMES {
                untouched[position(&block, c, f)] = block[position(&block, c, f)];
            }
        }
        assert_eq!(block, untouched, "{op:?} wrote outside the samples");
    }
}

/// Where sample `(c, f)` sits: the block's length says which layout it is (the planar block is
/// padded, so it is longer than the interleaved one).
fn position<S>(block: &[S], c: usize, f: usize) -> usize {
    if block.len() == CHANNELS * FRAMES {
        f * CHANNELS + c
    } else {
        c * STRIDE + f
    }
}

fn every_format<S: Sample>() {
    let mut planar = planar_block::<S>();
    let mut inter = interleaved_block::<S>();
    let view = planes(&planar);
    check_reads(&view, &|c, f| view.plane(c)[f]);
    let view = planes_mut(&mut planar);
    check_reads(&view, &|c, f| view.plane(c)[f]);
    let view = Interleaved::new(&inter, width()).unwrap();
    check_reads(&view, &|c, f| view.frame(f)[c]);
    let view = InterleavedMut::new(&mut inter, width()).unwrap();
    check_reads(&view, &|c, f| view.frame(f)[c]);

    check_writes(
        planar_block::<S>,
        |block, run| run(&mut planes_mut(block)),
        |block, c, f| planes(block).plane(c)[f],
    );
    check_writes(
        interleaved_block::<S>,
        |block, run| run(&mut InterleavedMut::new(block, width()).unwrap()),
        |block, c, f| Interleaved::new(block, width()).unwrap().frame(f)[c],
    );
}

#[test]
fn the_impls_agree_with_the_accessors_for_every_sample_type() {
    every_format::<i8>();
    every_format::<i16>();
    every_format::<I24>();
    every_format::<i32>();
    every_format::<u8>();
    every_format::<u16>();
    every_format::<u32>();
    every_format::<f32>();
    every_format::<f64>();
}

/// `frequency` of a sine of `rate` that the frames hold, from the spacing of its rising zero
/// crossings, each placed by linear interpolation.
fn frequency(samples: &[f32], rate: f64) -> f64 {
    let mut first = None;
    let (mut last, mut crossings) = (0.0, 0);
    for (i, pair) in samples.windows(2).enumerate() {
        if pair[0] < 0.0 && pair[1] >= 0.0 {
            let at = i as f64 + f64::from(-pair[0]) / f64::from(pair[1] - pair[0]);
            first.get_or_insert(at);
            last = at;
            crossings += 1;
        }
    }
    (f64::from(crossings - 1)) * rate / (last - first.unwrap())
}

const IN_RATE: usize = 48_000;
const OUT_RATE: usize = 44_100;
const CHUNK: usize = 1024;
/// The frequency may differ from the sine's by this fraction (0.1 Hz at 1 kHz): the crossing
/// interpolation stays well within it, a wrong ratio or a lost channel does not.
const TOLERANCE: f64 = 0.0001;

#[test]
fn a_sine_resampled_through_planes_keeps_its_frequency_without_allocating() {
    let tones = [1000.0, 2500.0];
    let channels = ChannelCount::from_count(tones.len() as u16);
    let chunks = 40;
    let input: Vec<f32> = tones
        .iter()
        .flat_map(|hz| {
            (0..chunks * CHUNK).map(move |n| {
                (2.0 * core::f64::consts::PI * hz * n as f64 / IN_RATE as f64).sin() as f32
            })
        })
        .collect();
    let planar = Planes::new(&input, channels).unwrap();

    let mut resampler =
        Fft::<f32>::new(IN_RATE, OUT_RATE, CHUNK, tones.len(), FixedSync::Input).unwrap();
    let out_frames = resampler.output_frames_max();
    let mut out_block = vec![0.0f32; tones.len() * out_frames];
    let delay = resampler.output_delay();
    let mut heard: Vec<Vec<f32>> = tones
        .iter()
        .map(|_| Vec::with_capacity(chunks * out_frames))
        .collect();

    let mut run = |chunk: usize, heard: &mut Vec<Vec<f32>>| {
        let want = resampler.input_frames_next();
        assert_eq!(want, CHUNK);
        let mut out = PlanesMut::new(&mut out_block, channels).unwrap();
        let (used, made) = resampler
            .process_into_buffer(
                &planar.slice(chunk * CHUNK..chunk * CHUNK + want),
                &mut out,
                None,
            )
            .unwrap();
        assert_eq!(used, want);
        for (c, plane) in heard.iter_mut().enumerate() {
            plane.extend_from_slice(&out.plane(c)[..made]);
        }
    };
    // The first call sizes the resampler's own scratch; the rest must not allocate.
    run(0, &mut heard);
    assert_no_alloc(|| {
        for chunk in 1..chunks {
            run(chunk, &mut heard);
        }
    });

    for (hz, plane) in tones.iter().zip(&heard) {
        let settled = &plane[delay..];
        assert!(settled.len() > 30_000, "{} frames", settled.len());
        let measured = frequency(settled, OUT_RATE as f64);
        assert!(
            (measured - hz).abs() <= hz * TOLERANCE,
            "{hz} Hz measured as {measured} Hz"
        );
    }
}
