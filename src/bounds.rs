//! The range and split checks every view shares, so each speaks one message,
//! in frames.

use crate::{BufferError, ChannelLayout, Clips, Sample};
use core::ops::Range;
use tutti_units::Samples;

/// The frame range as indices, or `None` unless `start <= end <= frames`.
#[inline]
pub(crate) fn get(range: &Range<Samples>, frames: usize) -> Option<Range<usize>> {
    (range.start <= range.end && range.end.get() <= frames)
        .then(|| range.start.get()..range.end.get())
}

/// The frame range as indices.
///
/// # Panics
///
/// Unless `start <= end <= frames`.
#[inline]
#[track_caller]
pub(crate) fn slice(range: &Range<Samples>, frames: usize) -> Range<usize> {
    match get(range, frames) {
        Some(r) => r,
        None => panic!(
            "slice {}..{} is out of bounds for {} frames",
            range.start, range.end, frames
        ),
    }
}

/// The split point as an index.
///
/// # Panics
///
/// If `at` is past `frames`.
#[inline]
#[track_caller]
pub(crate) fn split(at: Samples, frames: usize) -> usize {
    assert!(
        at.get() <= frames,
        "split at {at} is past the {frames} frames"
    );
    at.get()
}

/// The index of frame `i`.
///
/// # Panics
///
/// If `i` is not below `frames`.
#[inline]
#[track_caller]
pub(crate) fn index(i: Samples, frames: usize) -> usize {
    assert!(
        i.get() < frames,
        "frame {i} is out of bounds for {frames} frames"
    );
    i.get()
}

/// Refuses a width or frame-count mismatch, width first.
pub(crate) fn same_shape(
    src_layout: ChannelLayout,
    dst_layout: ChannelLayout,
    src_frames: Samples,
    dst_frames: Samples,
) -> Result<(), BufferError> {
    if src_layout != dst_layout {
        return Err(BufferError::WidthMismatch {
            src: src_layout,
            dst: dst_layout,
        });
    }
    same_frames(src_frames, dst_frames)
}

/// Refuses a frame-count mismatch.
pub(crate) fn same_frames(src: Samples, dst: Samples) -> Result<(), BufferError> {
    if src == dst {
        Ok(())
    } else {
        Err(BufferError::LengthMismatch { src, dst })
    }
}

/// Converts `src` into `dst` sample by sample, as far as the shorter runs, and counts the values
/// that clipped.
pub(crate) fn convert_run<A: Sample, B: Sample>(src: &[A], dst: &mut [B]) -> Clips {
    let mut clips = Clips::ZERO;
    for (d, &s) in dst.iter_mut().zip(src) {
        let (v, clip) = s.convert_to_clipped();
        *d = v;
        clips += Clips::new(u64::from(clip));
    }
    clips
}
