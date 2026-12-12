//! [`Write`]: a destination for frames, and the [`WriteError`] a write fails with.

use crate::{BufferError, ChannelLayout, Interleaved, Sample, Wave};
use alloc::boxed::Box;

/// A destination for audio frames, written in order.
///
/// Takes [`Interleaved`] views of its [`Sample`] format. The channel count is runtime, reported
/// by [`layout`](Self::layout). The error is one concrete type, so a `&mut [&mut dyn
/// Write<Sample = f32>]` is one slice. Closing a destination (a file's header, a resampler's
/// tail) is a method of its own type, not of this trait.
pub trait Write {
    /// The format this destination takes.
    type Sample: Sample;

    /// How many channels one frame of this destination carries.
    ///
    /// Fixed for the life of the destination: a file header was already told it.
    fn layout(&self) -> ChannelLayout;

    /// Appends `frames`, a whole number of frames at [`layout`](Self::layout)'s width.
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

/// A [`Wave`] takes frames at its own width and appends them; it never fails but for a view of
/// another width.
impl<S: Sample> Write for Wave<S> {
    type Sample = S;

    fn layout(&self) -> ChannelLayout {
        Wave::layout(self)
    }

    fn write(&mut self, frames: Interleaved<'_, S>) -> Result<(), WriteError> {
        self.append(frames).map_err(append_error)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tutti_units::SampleRate;

    /// A view of another width fails the write with the `Width` kind and its cause, and appends
    /// nothing.
    #[test]
    fn a_wave_refuses_frames_of_another_width() {
        let mut w = Wave::<f32>::new(ChannelLayout::STEREO, SampleRate::HZ_48000);
        let mono = [0.0f32; 3];
        let e = w
            .write(Interleaved::new(&mono, ChannelLayout::MONO).unwrap())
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
