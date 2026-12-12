//! The range and split checks every view shares, so each speaks one message,
//! in frames.

use crate::{BufferError, ChannelLayout};
use core::ops::Range;
use tutti_units::Samples;

/// Whether `start <= end <= frames`.
#[inline]
pub(crate) fn contains(range: &Range<Samples>, frames: Samples) -> bool {
    range.start <= range.end && range.end <= frames
}

/// The frame range itself, or `None` unless `start <= end <= frames`.
#[inline]
pub(crate) fn get(range: &Range<Samples>, frames: Samples) -> Option<Range<Samples>> {
    contains(range, frames).then(|| range.clone())
}

/// The frame range itself.
///
/// # Panics
///
/// Unless `start <= end <= frames`.
#[inline]
#[track_caller]
pub(crate) fn slice(range: &Range<Samples>, frames: Samples) -> Range<Samples> {
    match get(range, frames) {
        Some(r) => r,
        None => panic!(
            "slice {}..{} is out of bounds for {} frames",
            range.start, range.end, frames
        ),
    }
}

/// The split point itself.
///
/// # Panics
///
/// If `at` is past `frames`.
#[inline]
#[track_caller]
pub(crate) fn split(at: Samples, frames: Samples) -> Samples {
    assert!(at <= frames, "split at {at} is past the {frames} frames");
    at
}

/// The frame `i` itself.
///
/// # Panics
///
/// If `i` is not below `frames`.
#[inline]
#[track_caller]
pub(crate) fn index(i: Samples, frames: Samples) -> Samples {
    assert!(i < frames, "frame {i} is out of bounds for {frames} frames");
    i
}

/// A checked frame range as slice indices: the one crossing from `Samples` to `usize`.
#[inline]
pub(crate) fn indices(range: Range<Samples>) -> Range<usize> {
    range.start.get()..range.end.get()
}

/// Refuses two different widths. `src` is the width given and `dst` the one expected.
pub(crate) fn same_layout(src: ChannelLayout, dst: ChannelLayout) -> Result<(), BufferError> {
    if src == dst {
        Ok(())
    } else {
        Err(BufferError::WidthMismatch { src, dst })
    }
}

/// Refuses a width or frame-count mismatch, width first.
pub(crate) fn same_shape(
    src_layout: ChannelLayout,
    dst_layout: ChannelLayout,
    src_frames: Samples,
    dst_frames: Samples,
) -> Result<(), BufferError> {
    same_layout(src_layout, dst_layout)?;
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
