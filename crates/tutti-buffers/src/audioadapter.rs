//! `audioadapter`'s [`Adapter`] and [`AdapterMut`] for the four views, so a view goes straight to
//! a crate that takes `&dyn Adapter<S>`, such as `rubato`.
//!
//! The view's sample is the adapter's sample: nothing converts, so a write never clips and
//! `write_sample_unchecked` answers `false`. The unchecked methods index with the checked slice
//! operator, so a wrong index panics instead of reading out of bounds; this module's only
//! `unsafe` is the `unsafe impl` the traits require (their `channels` and `frames` must stay
//! constant, which a borrowed view's do).

#![allow(unsafe_code)]

use crate::{Interleaved, InterleavedMut, Planes, PlanesMut, Sample};
use audioadapter::{Adapter, AdapterMut};

/// How many of `len` frames or channels a copy from position `skip` reaches into a slice of
/// `slice_len` values: none when `skip` is past the end.
fn reach(len: usize, skip: usize, slice_len: usize) -> usize {
    len.checked_sub(skip).map_or(0, |left| left.min(slice_len))
}

/// Whether `count` items starting at `start` fit in `len`, written so it cannot overflow.
fn fits(len: usize, start: usize, count: usize) -> bool {
    count <= len && start <= len - count
}

// SAFETY: `channels` and `frames` read fields of a borrowed view that no method changes.
unsafe impl<S: Sample> Adapter<S> for Planes<'_, S> {
    unsafe fn read_sample_unchecked(&self, channel: usize, frame: usize) -> S {
        self.plane(channel)[frame]
    }

    fn channels(&self) -> usize {
        Self::channels(self).count()
    }

    fn frames(&self) -> usize {
        Self::frames(self).get()
    }

    /// One `copy_from_slice` of the plane's run.
    fn copy_from_channel_to_slice(&self, channel: usize, skip: usize, slice: &mut [S]) -> usize {
        if channel >= Adapter::channels(self) {
            return 0;
        }
        let n = reach(Adapter::frames(self), skip, slice.len());
        slice[..n].copy_from_slice(&self.plane(channel)[skip..skip + n]);
        n
    }
}

// SAFETY: as for `Planes`.
unsafe impl<S: Sample> Adapter<S> for PlanesMut<'_, S> {
    unsafe fn read_sample_unchecked(&self, channel: usize, frame: usize) -> S {
        self.plane(channel)[frame]
    }

    fn channels(&self) -> usize {
        Self::channels(self).count()
    }

    fn frames(&self) -> usize {
        Self::frames(self).get()
    }

    /// One `copy_from_slice` of the plane's run.
    fn copy_from_channel_to_slice(&self, channel: usize, skip: usize, slice: &mut [S]) -> usize {
        if channel >= Adapter::channels(self) {
            return 0;
        }
        let n = reach(Adapter::frames(self), skip, slice.len());
        slice[..n].copy_from_slice(&self.plane(channel)[skip..skip + n]);
        n
    }
}

// SAFETY: as for `Planes`; a write touches only the sample it names.
unsafe impl<S: Sample> AdapterMut<S> for PlanesMut<'_, S> {
    unsafe fn write_sample_unchecked(&mut self, channel: usize, frame: usize, value: &S) -> bool {
        self.plane_mut(channel)[frame] = *value;
        false
    }

    /// One `copy_from_slice` into the plane's run.
    fn copy_from_slice_to_channel(
        &mut self,
        channel: usize,
        skip: usize,
        slice: &[S],
    ) -> (usize, usize) {
        if channel >= Adapter::channels(self) {
            return (0, 0);
        }
        let n = reach(Adapter::frames(self), skip, slice.len());
        self.plane_mut(channel)[skip..skip + n].copy_from_slice(&slice[..n]);
        (n, 0)
    }

    /// One `fill` of the plane's run.
    fn fill_channel_with(&mut self, channel: usize, value: &S) -> Option<()> {
        self.get_plane_mut(channel)?.fill(*value);
        Some(())
    }

    /// One `fill` per plane, leaving the padding between planes as it is.
    fn fill_frames_with(&mut self, start: usize, count: usize, value: &S) -> Option<usize> {
        if !fits(Adapter::frames(self), start, count) {
            return None;
        }
        for channel in 0..Adapter::channels(self) {
            self.plane_mut(channel)[start..start + count].fill(*value);
        }
        Some(count)
    }

    /// One `fill` per plane, leaving the padding between planes as it is.
    fn fill_with(&mut self, value: &S) {
        for channel in 0..Adapter::channels(self) {
            self.plane_mut(channel).fill(*value);
        }
    }

    /// One `copy_within` per plane, which handles overlap.
    fn copy_frames_within(&mut self, src: usize, dest: usize, count: usize) -> Option<usize> {
        if !fits(Adapter::frames(self), src, count) || !fits(Adapter::frames(self), dest, count) {
            return None;
        }
        for channel in 0..Adapter::channels(self) {
            self.plane_mut(channel).copy_within(src..src + count, dest);
        }
        Some(count)
    }
}

// SAFETY: as for `Planes`.
unsafe impl<S: Sample> Adapter<S> for Interleaved<'_, S> {
    unsafe fn read_sample_unchecked(&self, channel: usize, frame: usize) -> S {
        self.frame(frame)[channel]
    }

    fn channels(&self) -> usize {
        Self::channels(self).count()
    }

    fn frames(&self) -> usize {
        Self::frames(self).get()
    }

    /// One `copy_from_slice` of the frame's samples.
    fn copy_from_frame_to_slice(&self, frame: usize, skip: usize, slice: &mut [S]) -> usize {
        if frame >= Adapter::frames(self) {
            return 0;
        }
        let n = reach(Adapter::channels(self), skip, slice.len());
        slice[..n].copy_from_slice(&self.frame(frame)[skip..skip + n]);
        n
    }
}

// SAFETY: as for `Planes`.
unsafe impl<S: Sample> Adapter<S> for InterleavedMut<'_, S> {
    unsafe fn read_sample_unchecked(&self, channel: usize, frame: usize) -> S {
        self.frame(frame)[channel]
    }

    fn channels(&self) -> usize {
        Self::channels(self).count()
    }

    fn frames(&self) -> usize {
        Self::frames(self).get()
    }

    /// One `copy_from_slice` of the frame's samples.
    fn copy_from_frame_to_slice(&self, frame: usize, skip: usize, slice: &mut [S]) -> usize {
        if frame >= Adapter::frames(self) {
            return 0;
        }
        let n = reach(Adapter::channels(self), skip, slice.len());
        slice[..n].copy_from_slice(&self.frame(frame)[skip..skip + n]);
        n
    }
}

// SAFETY: as for `Planes`; a write touches only the sample it names.
unsafe impl<S: Sample> AdapterMut<S> for InterleavedMut<'_, S> {
    unsafe fn write_sample_unchecked(&mut self, channel: usize, frame: usize, value: &S) -> bool {
        self.frame_mut(frame)[channel] = *value;
        false
    }

    /// One `copy_from_slice` into the frame's samples.
    fn copy_from_slice_to_frame(
        &mut self,
        frame: usize,
        skip: usize,
        slice: &[S],
    ) -> (usize, usize) {
        if frame >= Adapter::frames(self) {
            return (0, 0);
        }
        let n = reach(Adapter::channels(self), skip, slice.len());
        self.frame_mut(frame)[skip..skip + n].copy_from_slice(&slice[..n]);
        (n, 0)
    }

    /// One `fill` of the frame's samples.
    fn fill_frame_with(&mut self, frame: usize, value: &S) -> Option<()> {
        self.get_frame_mut(frame)?.fill(*value);
        Some(())
    }

    /// One `fill` of the frames' contiguous run.
    fn fill_frames_with(&mut self, start: usize, count: usize, value: &S) -> Option<usize> {
        if !fits(Adapter::frames(self), start, count) {
            return None;
        }
        let width = Adapter::channels(self);
        self.samples_mut()[start * width..(start + count) * width].fill(*value);
        Some(count)
    }

    /// One `fill` of every sample.
    fn fill_with(&mut self, value: &S) {
        self.samples_mut().fill(*value);
    }

    /// One `copy_within` of the frames' contiguous run, which handles overlap.
    fn copy_frames_within(&mut self, src: usize, dest: usize, count: usize) -> Option<usize> {
        let frames = Adapter::frames(self);
        if !fits(frames, src, count) || !fits(frames, dest, count) {
            return None;
        }
        let width = Adapter::channels(self);
        self.samples_mut()
            .copy_within(src * width..(src + count) * width, dest * width);
        Some(count)
    }
}
