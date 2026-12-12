//! [`copy`]: every frame of a [`Read`] into a [`Write`].

use crate::read::{Pumped, pump};
use crate::{Read, Write, WriteError, WriteErrorKind};
use tutti_units::Samples;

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
    if writer.layout() != reader.layout() {
        return Err(CopyError::Write(WriteErrorKind::Width.into()));
    }
    pump(reader, |block| writer.write(block)).map_err(|e| match e {
        Pumped::Read(e) => CopyError::Read(e),
        Pumped::Sink(e) => CopyError::Write(e),
    })
}

#[cfg(all(test, feature = "std"))]
mod tests {
    use super::*;
    use crate::read::CHUNK;
    use crate::{ChannelLayout, Interleaved, InterleavedMut, Wave};
    use core::task::Poll;
    use std::io::Cursor;
    use tutti_units::SampleRate;

    fn stereo_wave(frames: usize) -> Wave<f32> {
        let data: Vec<f32> = (0..frames * 2).map(|i| i as f32).collect();
        Wave::from_interleaved(
            SampleRate::HZ_48000,
            Interleaved::new(&data, ChannelLayout::STEREO).unwrap(),
        )
    }

    /// `copy` moves every frame and reports the count, in chunks past one.
    #[test]
    fn copy_moves_every_frame_to_the_writer() {
        let n = CHUNK.get() + 3;
        let mut from = Cursor::new(stereo_wave(n));
        let mut to = Wave::<f32>::new(ChannelLayout::STEREO, SampleRate::HZ_48000);
        assert_eq!(copy(&mut from, &mut to).unwrap(), Samples::new(n));
        assert_eq!(&to, from.get_ref());
    }

    /// A writer of another width is refused before any frame moves.
    #[test]
    fn copy_refuses_a_writer_of_another_width() {
        let mut from = Cursor::new(stereo_wave(3));
        let mut to = Wave::<f32>::new(ChannelLayout::MONO, SampleRate::HZ_48000);
        match copy(&mut from, &mut to) {
            Err(CopyError::Write(e)) => assert_eq!(e.kind(), WriteErrorKind::Width),
            other => panic!("{other:?}"),
        }
        assert!(to.is_empty());
    }

    /// A reader's error comes back with the frames before it still written.
    #[test]
    fn copy_names_the_readers_error() {
        #[derive(Debug, thiserror::Error, PartialEq)]
        #[error("broken")]
        struct Broken;
        struct Breaks(bool);
        impl Read for Breaks {
            type Sample = f32;
            type Error = Broken;
            fn layout(&self) -> ChannelLayout {
                ChannelLayout::MONO
            }
            fn read(&mut self, mut buf: InterleavedMut<'_, f32>) -> Poll<Result<Samples, Broken>> {
                if self.0 {
                    return Poll::Ready(Err(Broken));
                }
                self.0 = true;
                buf.samples_mut()[0] = 0.5;
                Poll::Ready(Ok(Samples::new(1)))
            }
        }
        let mut to = Wave::<f32>::new(ChannelLayout::MONO, SampleRate::HZ_48000);
        assert!(matches!(
            copy(&mut Breaks(false), &mut to),
            Err(CopyError::Read(Broken))
        ));
        assert_eq!(to.len(), Samples::new(1));
    }
}
