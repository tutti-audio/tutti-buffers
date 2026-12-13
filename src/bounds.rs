//! The range and split checks every view shares, so each speaks one message,
//! in frames.

use crate::{BufferError, ChannelCount};
use core::ops::{Bound, Range, RangeBounds};
use tutti_units::Samples;

/// The frame range `range` names within `frames`, or `None` unless `start <= end <= frames`.
#[inline]
pub(crate) fn get(range: impl RangeBounds<usize>, frames: Samples) -> Option<Range<usize>> {
    let frames = frames.get();
    let start = match range.start_bound() {
        Bound::Included(&s) => s,
        Bound::Excluded(&s) => s.checked_add(1)?,
        Bound::Unbounded => 0,
    };
    let end = match range.end_bound() {
        Bound::Included(&e) => e.checked_add(1)?,
        Bound::Excluded(&e) => e,
        Bound::Unbounded => frames,
    };
    (start <= end && end <= frames).then_some(start..end)
}

/// The frame range `range` names within `frames`.
///
/// # Panics
///
/// Unless `start <= end <= frames`.
#[inline]
#[track_caller]
pub(crate) fn slice(range: impl RangeBounds<usize>, frames: Samples) -> Range<usize> {
    let (start, end) = (range.start_bound().cloned(), range.end_bound().cloned());
    match get(range, frames) {
        Some(r) => r,
        None => panic!(
            "slice {} is out of bounds for {} frames",
            Written(start, end),
            frames.get()
        ),
    }
}

/// A range's bounds as the source writes them: `2..9`, `2..=9`, `..9`, `2..`.
struct Written(Bound<usize>, Bound<usize>);

impl core::fmt::Display for Written {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        if let Bound::Included(s) | Bound::Excluded(s) = self.0 {
            write!(f, "{s}")?;
        }
        match self.1 {
            Bound::Included(e) => write!(f, "..={e}"),
            Bound::Excluded(e) => write!(f, "..{e}"),
            Bound::Unbounded => f.write_str(".."),
        }
    }
}

/// The split point itself.
///
/// # Panics
///
/// If `at` is past `frames`.
#[inline]
#[track_caller]
pub(crate) fn split(at: usize, frames: Samples) -> usize {
    assert!(
        at <= frames.get(),
        "split at {at} is past the {frames} frames"
    );
    at
}

/// The frame `i` itself.
///
/// # Panics
///
/// If `i` is not below `frames`.
#[inline]
#[track_caller]
pub(crate) fn index(i: usize, frames: Samples) -> usize {
    assert!(
        i < frames.get(),
        "frame {i} is out of bounds for {frames} frames"
    );
    i
}

/// The whole frames of `len` samples at width `channels`: a width of no channels holds no
/// samples, and none is a whole count of frames of any other width.
///
/// # Errors
///
/// [`BufferError::PartialFrame`] if `len` is not a whole number of frames.
pub(crate) fn whole_frames(len: usize, channels: ChannelCount) -> Result<Samples, BufferError> {
    let frames = channels.from_interleaved_len(len);
    if channels.interleaved_len(frames) == len {
        Ok(frames)
    } else {
        Err(BufferError::PartialFrame {
            len,
            width: channels,
        })
    }
}

/// Refuses two different widths. `src` is the width given and `dst` the one expected.
pub(crate) fn same_layout(src: ChannelCount, dst: ChannelCount) -> Result<(), BufferError> {
    if src == dst {
        Ok(())
    } else {
        Err(BufferError::WidthMismatch { src, dst })
    }
}

/// Refuses two different lengths, in whatever the two count (frames of views, samples of
/// slices).
pub(crate) fn same_len(src: usize, dst: usize) -> Result<(), BufferError> {
    if src == dst {
        Ok(())
    } else {
        Err(BufferError::LengthMismatch {
            src: Samples::new(src),
            dst: Samples::new(dst),
        })
    }
}
