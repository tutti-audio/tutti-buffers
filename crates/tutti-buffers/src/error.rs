//! [`BufferError`], the error a view's construction or a conversion returns.

use crate::{ChannelCount, ChannelIndex, TryFromChannelCountError};
use tutti_units::Samples;

/// The error from building a view over a slice, or converting between buffers.
///
/// The call that fails changes nothing: no data is truncated, padded or partly copied.
///
/// ```
/// use tutti_buffers::{BufferError, ChannelCount, Interleaved};
///
/// let three = [0.0f32; 3];
/// assert!(matches!(
///     Interleaved::new(&three, ChannelCount::STEREO),
///     Err(BufferError::PartialFrame { len: 3, .. })
/// ));
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum BufferError {
    /// The number of channels is larger than a [`ChannelCount`] holds (`u16::MAX`).
    #[error(transparent)]
    Layout(#[from] TryFromChannelCountError),
    /// The slice has `len` samples, which is not a whole number of frames of `width` channels.
    #[error("{len} samples are not a whole number of {width:?} frames")]
    PartialFrame {
        /// The slice length, in samples.
        len: usize,
        /// The frame width.
        width: ChannelCount,
    },
    /// Plane `plane` has `found` frames but plane 0 has `expected`.
    #[error("plane {plane:?} holds {found} frames where plane 0 holds {expected}")]
    RaggedPlane {
        /// The offending plane.
        plane: ChannelIndex,
        /// The first plane's length.
        expected: Samples,
        /// The offending plane's length.
        found: Samples,
    },
    /// The block of samples is shorter than the planes laid over it need.
    ///
    /// A longer block is accepted: the samples past the last plane are not part of the view.
    #[error("{len} samples hold fewer than the {needed} the planes span")]
    PlanesLen {
        /// The block's length, in samples.
        len: usize,
        /// The samples the planes span, which the block must hold at least.
        needed: usize,
    },
    /// `stride` frames between plane starts is less than the `frames` each plane holds, so the
    /// planes would overlap.
    #[error("planes {stride} frames apart cannot hold {frames} frames each")]
    Stride {
        /// The frames from one plane's start to the next's.
        stride: Samples,
        /// The frames each plane holds.
        frames: Samples,
    },
    /// The source has `src` and the destination `dst`, in frames for views and in samples for
    /// flat slices.
    #[error("the source holds {src} and the destination {dst}")]
    LengthMismatch {
        /// The source's frame count.
        src: Samples,
        /// The destination's frame count.
        dst: Samples,
    },
    /// The source has `src` channels and the destination has `dst`.
    #[error("the source is {src:?} and the destination {dst:?}")]
    WidthMismatch {
        /// The source's width.
        src: ChannelCount,
        /// The destination's width.
        dst: ChannelCount,
    },
}
