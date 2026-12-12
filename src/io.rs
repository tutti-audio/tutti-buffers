//! Frame streams: [`Read`] and [`Seek`] produce interleaved frames, [`Write`] takes them,
//! and [`copy`] moves one into the other.
//!
//! They are the frame counterparts of `std::io`'s byte traits, named alike. A stream is
//! a source or a destination on a clock of its own: a microphone, a decoded file, the reader end
//! of a ring buffer, a file encoder. A real-time callback, by contrast, is called on the
//! device's clock, planar, one block at a time; a ring buffer is where a stream meets it.
//!
//! ```text
//!   Read  ──read──▶  [your buffer]  ──write──▶  Write
//!   (mic, file, tap)                            (a file, an AudioBuf)
//! ```
//!
//! # Frames
//!
//! Both traits move an [`Interleaved`] or [`InterleavedMut`] view of the implementor's
//! [`Sample`] format. The view was checked once at construction: a whole number of frames at a
//! non-zero width. The width is a runtime [`ChannelCount`] the stream reports from `channels`,
//! because a width that is a property of the *data* (a decoded file, a device just plugged in)
//! cannot be a const parameter. Every count is in frames ([`Samples`]); crossing to a slice
//! length goes through [`ChannelCount::interleaved_len`] and
//! [`ChannelCount::from_interleaved_len`].
//!
//! # Not per sample
//!
//! Neither trait is called per sample. They move frames in blocks, on a background path (a
//! capture pump, an offline render), not in a real-time callback.

use crate::{AudioBuf, BufferError, ChannelCount, Interleaved, InterleavedMut, Sample};
use alloc::boxed::Box;
use alloc::vec;
use core::task::Poll;
use tutti_units::{Frame, Samples};

/// The frames a [`read_to_end`](Read::read_to_end) or a [`copy`] moves at a time.
const CHUNK: Samples = Samples::new(4096);

/// A source of audio frames, read in order.
///
/// Fills a caller-owned [`InterleavedMut`] view and answers with the frames written, or
/// [`Pending`](Poll::Pending) while a live source has nothing yet. The channel count is runtime,
/// reported by [`channels`](Self::channels).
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
/// - A view whose width is not [`channels`](Self::channels) is the caller's bug, and the source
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
    fn channels(&self) -> ChannelCount;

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
    /// If `into` is not [`channels`](Self::channels) wide.
    fn read_to_end(&mut self, into: &mut AudioBuf<Self::Sample>) -> Result<Samples, Self::Error> {
        assert_eq!(
            into.channels(),
            self.channels(),
            "an audio buffer takes a stream of its own width"
        );
        pump(self, |block| into.append(block)).map_err(|e| match e {
            Pumped::Read(e) => e,
            Pumped::Sink(_) => {
                unreachable!("an audio buffer of the stream's width takes every block")
            }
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
enum Pumped<E, K> {
    Read(E),
    Sink(K),
}

/// Reads `reader` to its end in chunks, handing each block to `sink`, and counts the frames.
/// A stream of no channels holds no frames. A `Pending` is retried.
fn pump<R: Read + ?Sized, K>(
    reader: &mut R,
    mut sink: impl FnMut(Interleaved<'_, R::Sample>) -> Result<(), K>,
) -> Result<Samples, Pumped<R::Error, K>> {
    let layout = reader.channels();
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

/// Reading an audio buffer: a [`Cursor`](std::io::Cursor)'s position is the next frame. Needs the `std`
/// feature, because `Cursor` is `std`'s.
#[cfg(feature = "std")]
#[cfg_attr(docsrs, doc(cfg(feature = "std")))]
impl<S: Sample> Read for std::io::Cursor<AudioBuf<S>> {
    type Sample = S;
    type Error = core::convert::Infallible;

    fn channels(&self) -> ChannelCount {
        self.get_ref().channels()
    }

    fn read(
        &mut self,
        buf: InterleavedMut<'_, S>,
    ) -> Poll<Result<Samples, core::convert::Infallible>> {
        let wave = self.get_ref();
        let at = Samples::new(self.position().min(wave.frames().get() as u64) as usize);
        let n = buf.frames().min(wave.frames().saturating_sub(at));
        let len = buf.channels();
        let planes = wave.as_planes().slice(at..at + n);
        let mut out =
            InterleavedMut::new(&mut buf.into_samples_mut()[..len.interleaved_len(n)], len)
                .expect("the frames of a view are whole");
        out.interleave_from(planes)
            .expect("the slice and the view share one shape");
        self.set_position((at + n).get() as u64);
        Poll::Ready(Ok(n))
    }
}

/// An audio buffer is seekable by frame; a position past its end reads nothing.
#[cfg(feature = "std")]
#[cfg_attr(docsrs, doc(cfg(feature = "std")))]
impl<S: Sample> Seek for std::io::Cursor<AudioBuf<S>> {
    fn seek(&mut self, to: Frame) -> Result<(), core::convert::Infallible> {
        self.set_position(to.get());
        Ok(())
    }

    fn stream_position(&self) -> Frame {
        Frame::new(self.position())
    }
}

/// A destination for audio frames, written in order.
///
/// Takes [`Interleaved`] views of its [`Sample`] format. The channel count is runtime, reported
/// by [`channels`](Self::channels). The error is one concrete type, so a `&mut [&mut dyn
/// Write<Sample = f32>]` is one slice. Closing a destination (a file's header, a resampler's
/// tail) is a method of its own type, not of this trait.
pub trait Write {
    /// The format this destination takes.
    type Sample: Sample;

    /// How many channels one frame of this destination carries.
    ///
    /// Fixed for the life of the destination: a file header was already told it.
    fn channels(&self) -> ChannelCount;

    /// Appends `frames`, a whole number of frames at [`channels`](Self::channels)'s width.
    ///
    /// # Errors
    ///
    /// [`WriteErrorKind::Width`] for a view of another width, or the destination's own.
    fn write(&mut self, frames: Interleaved<'_, Self::Sample>) -> Result<(), WriteError>;
}

/// What a [`WriteError`] says went wrong, for a caller that matches on it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, thiserror::Error)]
#[non_exhaustive]
pub enum WriteErrorKind {
    /// A view was not the destination's width.
    #[error("the frames are not the destination's width")]
    Width,
    /// The write was cancelled, as `std::io` returns [`Interrupted`](std::io::ErrorKind::Interrupted).
    #[error("the write was interrupted")]
    Interrupted,
    /// The destination failed in its own way; the source says how.
    #[error("the destination failed")]
    Other,
}

/// A [`Write::write`] that failed.
///
/// The shape of `std::io::Error`: a [`kind`](Self::kind) a caller matches on, and the error
/// of the destination, if it has one, as the [`source`](core::error::Error::source).
#[derive(Debug, thiserror::Error)]
#[error("{kind}")]
pub struct WriteError {
    kind: WriteErrorKind,
    #[source]
    source: Option<Box<dyn core::error::Error + Send + Sync>>,
}

impl WriteError {
    /// An error of `kind` caused by `source`.
    pub fn new(
        kind: WriteErrorKind,
        source: impl Into<Box<dyn core::error::Error + Send + Sync>>,
    ) -> Self {
        Self {
            kind,
            source: Some(source.into()),
        }
    }

    /// A [`WriteErrorKind::Other`] caused by `source`: a destination wraps its own error.
    pub fn other(source: impl Into<Box<dyn core::error::Error + Send + Sync>>) -> Self {
        Self::new(WriteErrorKind::Other, source)
    }

    /// What went wrong.
    #[must_use]
    pub fn kind(&self) -> WriteErrorKind {
        self.kind
    }

    /// The error that caused this one, if it has one.
    #[must_use]
    pub fn into_source(self) -> Option<Box<dyn core::error::Error + Send + Sync>> {
        self.source
    }
}

impl From<WriteErrorKind> for WriteError {
    fn from(kind: WriteErrorKind) -> Self {
        Self { kind, source: None }
    }
}

/// The write error of a refused append: a width mismatch is [`WriteErrorKind::Width`].
fn append_error(e: BufferError) -> WriteError {
    match e {
        BufferError::WidthMismatch { .. } => WriteError::new(WriteErrorKind::Width, e),
        e => WriteError::other(e),
    }
}

/// A [`AudioBuf`] takes frames at its own width and appends them; it never fails but for a view of
/// another width.
impl<S: Sample> Write for AudioBuf<S> {
    type Sample = S;

    fn channels(&self) -> ChannelCount {
        self.spec().channels.channels()
    }

    fn write(&mut self, frames: Interleaved<'_, S>) -> Result<(), WriteError> {
        self.append(frames).map_err(append_error)
    }
}

/// Why a [`copy`] stopped.
#[derive(Debug, thiserror::Error)]
pub enum CopyError<E: core::error::Error + 'static> {
    /// The reader failed.
    #[error("the reader failed")]
    Read(#[source] E),
    /// The writer failed.
    #[error("the writer failed")]
    Write(#[source] WriteError),
}

/// Copies every frame of `reader` into `writer` until the reader ends, and returns how many.
///
/// Like `std::io::copy` it does not close the writer. A `Pending` is retried at once, so this
/// is for a reader that finishes; a live one is pumped by a loop the caller paces.
///
/// # Errors
///
/// [`CopyError::Read`] with the reader's error, [`CopyError::Write`] with the writer's, or a
/// [`WriteErrorKind::Width`] write error up front when the two widths differ. The frames
/// copied before an error stay written.
pub fn copy<R, W>(reader: &mut R, writer: &mut W) -> Result<Samples, CopyError<R::Error>>
where
    R: Read + ?Sized,
    W: Write<Sample = R::Sample> + ?Sized,
    R::Error: 'static,
{
    if writer.channels() != reader.channels() {
        return Err(CopyError::Write(WriteErrorKind::Width.into()));
    }
    pump(reader, |block| writer.write(block)).map_err(|e| match e {
        Pumped::Read(e) => CopyError::Read(e),
        Pumped::Sink(e) => CopyError::Write(e),
    })
}

#[cfg(test)]
mod tests;
