#[cfg(all(test, feature = "std"))]
mod read {

    use super::super::*;
    use std::io::Cursor;
    use tutti_units::SampleRate;

    fn stereo_audio(frames: usize) -> AudioBuf<f32> {
        let mut w = AudioBuf::<f32>::new(ChannelCount::STEREO, SampleRate::HZ_48000);
        let data: Vec<f32> = (0..frames * 2).map(|i| i as f32).collect();
        w.append(Interleaved::new(&data, ChannelCount::STEREO).unwrap())
            .unwrap();
        w
    }

    fn read_all(cursor: &mut Cursor<AudioBuf<f32>>, chunk: usize) -> Vec<f32> {
        let mut out = Vec::new();
        let mut buf = vec![0.0f32; chunk * 2];
        loop {
            let view = InterleavedMut::new(&mut buf, ChannelCount::STEREO).unwrap();
            match cursor.read(view) {
                Poll::Ready(Ok(n)) if n == Samples::ZERO => return out,
                Poll::Ready(Ok(n)) => out.extend_from_slice(&buf[..n.get() * 2]),
                other => panic!("an audio buffer reads or ends: {other:?}"),
            }
        }
    }

    /// Reading an audio buffer in chunks of any size yields its frames in order, then the end.
    #[test]
    fn a_cursor_over_a_wave_reads_every_frame_in_order_then_ends() {
        let expected: Vec<f32> = (0..14).map(|i| i as f32).collect();
        for chunk in [1, 2, 3, 7, 100] {
            let mut c = Cursor::new(stereo_audio(7));
            assert_eq!(read_all(&mut c, chunk), expected, "chunk {chunk}");
            assert_eq!(c.stream_position(), Frame::new(7));
        }
    }

    /// A read never writes past what the buffer holds, and leaves the rest of the view untouched.
    #[test]
    fn a_read_past_the_end_leaves_the_rest_of_the_view_untouched() {
        let mut c = Cursor::new(stereo_audio(2));
        let mut buf = [9.0f32; 8];
        let n = c.read(InterleavedMut::new(&mut buf, ChannelCount::STEREO).unwrap());
        assert_eq!(n, Poll::Ready(Ok(Samples::new(2))));
        assert_eq!(buf, [0.0, 1.0, 2.0, 3.0, 9.0, 9.0, 9.0, 9.0]);
    }

    /// Seeking puts the next read at the frame; a position past the end reads nothing.
    #[test]
    fn seek_moves_the_next_read() {
        let mut c = Cursor::new(stereo_audio(5));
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
        let mut c = Cursor::new(stereo_audio(n));
        let mut into = AudioBuf::<f32>::new(ChannelCount::STEREO, SampleRate::HZ_48000);
        assert_eq!(c.read_to_end(&mut into), Ok(Samples::new(n)));
        assert_eq!(into.frames(), Samples::new(n));
        assert_eq!(
            into.as_planes().plane(0).samples()[n - 1],
            ((n - 1) * 2) as f32
        );
        assert_eq!(
            into.as_planes().plane(1).samples()[n - 1],
            ((n - 1) * 2 + 1) as f32
        );
    }

    /// A source that never discards reports no loss.
    #[test]
    fn a_source_that_never_discards_has_no_lost_frames() {
        assert_eq!(Cursor::new(stereo_audio(1)).take_lost(), Samples::ZERO);
    }

    /// A `Pending` is retried, not taken for the end.
    #[test]
    fn a_pending_read_is_retried_until_the_stream_ends() {
        struct Slow(u8);
        impl Read for Slow {
            type Sample = f32;
            type Error = core::convert::Infallible;
            fn channels(&self) -> ChannelCount {
                ChannelCount::MONO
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
        let mut into = AudioBuf::<f32>::new(ChannelCount::MONO, SampleRate::HZ_48000);
        assert_eq!(Slow(0).read_to_end(&mut into), Ok(Samples::new(1)));
    }
}

mod write {

    use super::super::*;
    use tutti_units::SampleRate;

    /// A view of another width fails the write with the `Width` kind and its cause, and appends
    /// nothing.
    #[test]
    fn a_wave_refuses_frames_of_another_width() {
        let mut w = AudioBuf::<f32>::new(ChannelCount::STEREO, SampleRate::HZ_48000);
        let mono = [0.0f32; 3];
        let e = w
            .write(Interleaved::new(&mono, ChannelCount::MONO).unwrap())
            .unwrap_err();
        assert_eq!(e.kind(), WriteErrorKind::Width);
        assert!(core::error::Error::source(&e).is_some());
        assert!(w.is_empty());
    }

    /// The kinds a caller matches, and the cause an error keeps.
    #[test]
    fn a_write_error_keeps_its_kind_and_cause() {
        let e = WriteError::other("disk full");
        assert_eq!(e.kind(), WriteErrorKind::Other);
        assert_eq!(e.into_source().unwrap().to_string(), "disk full");
        let e = WriteError::new(WriteErrorKind::Interrupted, "cancelled");
        assert_eq!(e.kind(), WriteErrorKind::Interrupted);
        assert!(
            WriteError::from(WriteErrorKind::Width)
                .into_source()
                .is_none()
        );
    }
}

#[cfg(all(test, feature = "std"))]
mod copy {

    use super::super::CHUNK;
    use super::super::*;
    use crate::{AudioBuf, ChannelCount, Interleaved, InterleavedMut};
    use core::task::Poll;
    use std::io::Cursor;
    use tutti_units::SampleRate;

    fn stereo_audio(frames: usize) -> AudioBuf<f32> {
        let data: Vec<f32> = (0..frames * 2).map(|i| i as f32).collect();
        AudioBuf::from_interleaved(
            SampleRate::HZ_48000,
            Interleaved::new(&data, ChannelCount::STEREO).unwrap(),
        )
    }

    /// `copy` moves every frame and reports the count, in chunks past one.
    #[test]
    fn copy_moves_every_frame_to_the_writer() {
        let n = CHUNK.get() + 3;
        let mut from = Cursor::new(stereo_audio(n));
        let mut to = AudioBuf::<f32>::new(ChannelCount::STEREO, SampleRate::HZ_48000);
        assert_eq!(copy(&mut from, &mut to).unwrap(), Samples::new(n));
        assert_eq!(&to, from.get_ref());
    }

    /// A writer of another width is refused before any frame moves.
    #[test]
    fn copy_refuses_a_writer_of_another_width() {
        let mut from = Cursor::new(stereo_audio(3));
        let mut to = AudioBuf::<f32>::new(ChannelCount::MONO, SampleRate::HZ_48000);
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
            fn channels(&self) -> ChannelCount {
                ChannelCount::MONO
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
        let mut to = AudioBuf::<f32>::new(ChannelCount::MONO, SampleRate::HZ_48000);
        assert!(matches!(
            copy(&mut Breaks(false), &mut to),
            Err(CopyError::Read(Broken))
        ));
        assert_eq!(to.frames(), Samples::new(1));
    }
}
