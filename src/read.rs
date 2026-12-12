//! Frame streams: [`Read`] and [`Seek`] produce interleaved frames, [`Write`](crate::Write) takes them,
//! and [`copy`](crate::copy) moves one into the other.
//!
//! They are the frame counterparts of `std::io`'s byte traits, named alike. A stream is
//! a source or a destination on a clock of its own: a microphone, a decoded file, the reader end
//! of a ring buffer, a file encoder. A real-time callback, by contrast, is called on the
//! device's clock, planar, one block at a time; a ring buffer is where a stream meets it.
//!
//! ```text
//!   Read  ──read──▶  [your buffer]  ──write──▶  Write
//!   (mic, file, tap)                            (a file, a Wave)
//! ```
//!
//! # Frames
//!
//! Both traits move an [`Interleaved`] or [`InterleavedMut`] view of the implementor's
//! [`Sample`] format. The view was checked once at construction: a whole number of frames at a
//! non-zero width. The width is a runtime [`ChannelLayout`] the stream reports from `layout`,
//! because a width that is a property of the *data* (a decoded file, a device just plugged in)
//! cannot be a const parameter. Every count is in frames ([`Samples`]); crossing to a slice
//! length goes through [`ChannelLayout::interleaved_len`] and
//! [`ChannelLayout::from_interleaved_len`].
//!
//! # Not per sample
//!
//! Neither trait is called per sample. They move frames in blocks, on a background path (a
//! capture pump, an offline render), not in a real-time callback.

use crate::{ChannelLayout, Interleaved, InterleavedMut, Sample, Wave};
use alloc::vec;
use core::task::Poll;
use tutti_units::{Frame, Samples};

/// The frames a [`read_to_end`](Read::read_to_end) or a [`copy`] moves at a time.
pub(crate) const CHUNK: Samples = Samples::new(4096);

/// A source of audio frames, read in order.
///
/// Fills a caller-owned [`InterleavedMut`] view and answers with the frames written, or
/// [`Pending`](Poll::Pending) while a live source has nothing yet. The channel count is runtime,
/// reported by [`layout`](Self::layout).
///
/// # Rules
///
/// - `Ready(Ok(0))` means the stream has ended and never produces another frame. A read
///   into a view with no frames answers `Ready(Ok(0))` too, so a caller sizes its view at one
///   frame at least.
/// - `Pending` means nothing yet: a live source (a microphone, a ring buffer) says it when its
///   producer has not caught up, and the caller backs off and reads again. A file never
///   answers it.
/// - An `Err` arrives only after every frame before it: a live source reads its fault flag
///   *before* it reads its ring and fails only if the ring was empty, so a failure never hides
///   frames written before it.
/// - A view whose width is not [`layout`](Self::layout) is the caller's bug, and the source
///   answers its `Err`.
pub trait Read {
    /// The format this source produces.
    type Sample: Sample;

    /// What a read can fail with.
    type Error: core::error::Error;

    /// How many channels one frame of this source carries.
    ///
    /// Fixed for the life of the source: a caller sizes its buffer from this once, before the
    /// loop, and `read` never changes it underneath.
    fn layout(&self) -> ChannelLayout;

    /// Fills the front of `buf` with the next available frames and returns how many.
    ///
    /// The count is at most `buf.frames()`; frames past it are left untouched.
    ///
    /// # Errors
    ///
    /// The source's own, once it is broken. The frames before the break came with earlier
    /// reads.
    fn read(&mut self, buf: InterleavedMut<'_, Self::Sample>)
    -> Poll<Result<Samples, Self::Error>>;

    /// Reads until the stream ends, appending every frame to `into`, and returns how many.
    ///
    /// A `Pending` is retried at once, so a live source that never ends is read forever: this
    /// is for a stream that finishes (a file), and a live one is read by a loop the caller
    /// paces.
    ///
    /// # Errors
    ///
    /// The first error of [`read`](Self::read). The frames read before it stay in `into`.
    ///
    /// # Panics
    ///
    /// If `into` is not [`layout`](Self::layout) wide.
    fn read_to_end(&mut self, into: &mut Wave<Self::Sample>) -> Result<Samples, Self::Error> {
        assert_eq!(
            into.layout(),
            self.layout(),
            "a wave takes a stream of its own width"
        );
        pump(self, |block| into.append(block)).map_err(|e| match e {
            Pumped::Read(e) => e,
            Pumped::Sink(_) => unreachable!("a wave of the stream's width takes every block"),
        })
    }

    /// The frames this source discarded since the last call, and clears the count: a gap in
    /// what `read` delivered.
    ///
    /// A live source with a bounded buffer (a ring that a capture callback fills) drops what a
    /// slow consumer does not drain in time. The stream a consumer reads then **closes up over
    /// the gap**: a recording of it is shorter than the take by the frames lost, with no marker
    /// in the audio. This is the marker. The default is zero, right for a source that never
    /// discards.
    fn take_lost(&mut self) -> Samples {
        Samples::ZERO
    }
}

/// A [`Read`] with a position: it can be moved to another frame.
pub trait Seek: Read {
    /// Moves the next read to frame `to`.
    ///
    /// # Errors
    ///
    /// The source's own: a position past what it holds, or a stream that cannot seek there.
    fn seek(&mut self, to: Frame) -> Result<(), Self::Error>;

    /// The frame the next read starts at.
    fn stream_position(&self) -> Frame;
}

/// What stopped a [`pump`].
pub(crate) enum Pumped<E, K> {
    Read(E),
    Sink(K),
}

/// Reads `reader` to its end in chunks, handing each block to `sink`, and counts the frames.
/// A stream of no channels holds no frames. A `Pending` is retried.
pub(crate) fn pump<R: Read + ?Sized, K>(
    reader: &mut R,
    mut sink: impl FnMut(Interleaved<'_, R::Sample>) -> Result<(), K>,
) -> Result<Samples, Pumped<R::Error, K>> {
    let layout = reader.layout();
    if layout.count() == 0 {
        return Ok(Samples::ZERO);
    }
    let mut scratch = vec![R::Sample::SILENCE; layout.interleaved_len(CHUNK)];
    let mut total = Samples::ZERO;
    loop {
        let view = InterleavedMut::new(&mut scratch, layout)
            .expect("the scratch holds whole frames of a non-empty layout");
        match reader.read(view) {
            Poll::Pending => core::hint::spin_loop(),
            Poll::Ready(Err(e)) => return Err(Pumped::Read(e)),
            Poll::Ready(Ok(n)) if n == Samples::ZERO => return Ok(total),
            Poll::Ready(Ok(n)) => {
                let block = Interleaved::new(&scratch[..layout.interleaved_len(n)], layout)
                    .expect("the frames just read are whole");
                sink(block).map_err(Pumped::Sink)?;
                total += n;
            }
        }
    }
}

/// Reading a wave: a [`Cursor`](std::io::Cursor)'s position is the next frame. Needs the `std`
/// feature, because `Cursor` is `std`'s.
#[cfg(feature = "std")]
#[cfg_attr(docsrs, doc(cfg(feature = "std")))]
impl<S: Sample> Read for std::io::Cursor<Wave<S>> {
    type Sample = S;
    type Error = core::convert::Infallible;

    fn layout(&self) -> ChannelLayout {
        self.get_ref().layout()
    }

    fn read(
        &mut self,
        buf: InterleavedMut<'_, S>,
    ) -> Poll<Result<Samples, core::convert::Infallible>> {
        let wave = self.get_ref();
        let at = Samples::new(self.position().min(wave.len().get() as u64) as usize);
        let n = buf.frames().min(wave.len().saturating_sub(at));
        let len = buf.layout();
        let planes = wave.planes().slice(at..at + n);
        let mut out =
            InterleavedMut::new(&mut buf.into_samples_mut()[..len.interleaved_len(n)], len)
                .expect("the frames of a view are whole");
        out.interleave_from(planes)
            .expect("the slice and the view share one shape");
        self.set_position((at + n).get() as u64);
        Poll::Ready(Ok(n))
    }
}

/// A wave is seekable by frame; a position past its end reads nothing.
#[cfg(feature = "std")]
#[cfg_attr(docsrs, doc(cfg(feature = "std")))]
impl<S: Sample> Seek for std::io::Cursor<Wave<S>> {
    fn seek(&mut self, to: Frame) -> Result<(), core::convert::Infallible> {
        self.set_position(to.get());
        Ok(())
    }

    fn stream_position(&self) -> Frame {
        Frame::new(self.position())
    }
}

#[cfg(all(test, feature = "std"))]
mod tests {
    use super::*;
    use std::io::Cursor;
    use tutti_units::SampleRate;

    fn stereo_wave(frames: usize) -> Wave<f32> {
        let mut w = Wave::<f32>::new(ChannelLayout::STEREO, SampleRate::HZ_48000);
        let data: Vec<f32> = (0..frames * 2).map(|i| i as f32).collect();
        w.append(Interleaved::new(&data, ChannelLayout::STEREO).unwrap())
            .unwrap();
        w
    }

    fn read_all(cursor: &mut Cursor<Wave<f32>>, chunk: usize) -> Vec<f32> {
        let mut out = Vec::new();
        let mut buf = vec![0.0f32; chunk * 2];
        loop {
            let view = InterleavedMut::new(&mut buf, ChannelLayout::STEREO).unwrap();
            match cursor.read(view) {
                Poll::Ready(Ok(n)) if n == Samples::ZERO => return out,
                Poll::Ready(Ok(n)) => out.extend_from_slice(&buf[..n.get() * 2]),
                other => panic!("a wave reads or ends: {other:?}"),
            }
        }
    }

    /// Reading a wave in chunks of any size yields its frames in order, then the end.
    #[test]
    fn a_cursor_over_a_wave_reads_every_frame_in_order_then_ends() {
        let expected: Vec<f32> = (0..14).map(|i| i as f32).collect();
        for chunk in [1, 2, 3, 7, 100] {
            let mut c = Cursor::new(stereo_wave(7));
            assert_eq!(read_all(&mut c, chunk), expected, "chunk {chunk}");
            assert_eq!(c.stream_position(), Frame::new(7));
        }
    }

    /// A read never writes past what the wave holds, and leaves the rest of the view untouched.
    #[test]
    fn a_read_past_the_end_leaves_the_rest_of_the_view_untouched() {
        let mut c = Cursor::new(stereo_wave(2));
        let mut buf = [9.0f32; 8];
        let n = c.read(InterleavedMut::new(&mut buf, ChannelLayout::STEREO).unwrap());
        assert_eq!(n, Poll::Ready(Ok(Samples::new(2))));
        assert_eq!(buf, [0.0, 1.0, 2.0, 3.0, 9.0, 9.0, 9.0, 9.0]);
    }

    /// Seeking puts the next read at the frame; a position past the end reads nothing.
    #[test]
    fn seek_moves_the_next_read() {
        let mut c = Cursor::new(stereo_wave(5));
        c.seek(Frame::new(3)).unwrap();
        assert_eq!(c.stream_position(), Frame::new(3));
        assert_eq!(read_all(&mut c, 8), [6.0, 7.0, 8.0, 9.0]);
        c.seek(Frame::new(99)).unwrap();
        assert!(read_all(&mut c, 8).is_empty());
        c.seek(Frame::ZERO).unwrap();
        assert_eq!(read_all(&mut c, 8).len(), 10);
    }

    /// `read_to_end` appends everything and counts it, across more than one chunk.
    #[test]
    fn read_to_end_appends_every_frame() {
        let n = CHUNK.get() * 2 + 5;
        let mut c = Cursor::new(stereo_wave(n));
        let mut into = Wave::<f32>::new(ChannelLayout::STEREO, SampleRate::HZ_48000);
        assert_eq!(c.read_to_end(&mut into), Ok(Samples::new(n)));
        assert_eq!(into.len(), Samples::new(n));
        assert_eq!(into.at(0, n - 1), ((n - 1) * 2) as f32);
        assert_eq!(into.at(1, n - 1), ((n - 1) * 2 + 1) as f32);
    }

    /// A source that never discards reports no loss.
    #[test]
    fn a_source_that_never_discards_has_no_lost_frames() {
        assert_eq!(Cursor::new(stereo_wave(1)).take_lost(), Samples::ZERO);
    }

    /// A `Pending` is retried, not taken for the end.
    #[test]
    fn a_pending_read_is_retried_until_the_stream_ends() {
        struct Slow(u8);
        impl Read for Slow {
            type Sample = f32;
            type Error = core::convert::Infallible;
            fn layout(&self) -> ChannelLayout {
                ChannelLayout::MONO
            }
            fn read(
                &mut self,
                mut buf: InterleavedMut<'_, f32>,
            ) -> Poll<Result<Samples, core::convert::Infallible>> {
                self.0 += 1;
                match self.0 {
                    1 | 2 => Poll::Pending,
                    3 => {
                        buf.samples_mut()[0] = 1.0;
                        Poll::Ready(Ok(Samples::new(1)))
                    }
                    _ => Poll::Ready(Ok(Samples::ZERO)),
                }
            }
        }
        let mut into = Wave::<f32>::new(ChannelLayout::MONO, SampleRate::HZ_48000);
        assert_eq!(Slow(0).read_to_end(&mut into), Ok(Samples::new(1)));
    }
}
