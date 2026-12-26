//! [`BufferError`], the error from building a view or converting audio.

use crate::{ChannelCount, ChannelIndex, TryFromChannelCountError};
use tutti_units::Samples;

/// The error from building a view or a buffer, or from converting audio.
///
/// A call that fails changes nothing: no data is cut, padded or partly copied.
///
/// # Examples
///
/// Three samples cannot be stereo:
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
    /// There are more channels than a [`ChannelCount`] can hold (`u16::MAX`).
    #[error(transparent)]
    Layout(#[from] TryFromChannelCountError),
    /// The slice does not divide into whole frames.
    #[error("{len} samples are not a whole number of {width:?} frames")]
    PartialFrame {
        /// The length of the slice, in samples.
        len: usize,
        /// The number of channels asked for.
        width: ChannelCount,
    },
    /// One channel's length differs from the first one's.
    #[error("plane {plane:?} holds {found} frames where plane 0 holds {expected}")]
    RaggedPlane {
        /// The channel with the different length.
        plane: ChannelIndex,
        /// The length of the first channel.
        expected: Samples,
        /// The length of this channel.
        found: Samples,
    },
    /// The slice is too short for the planes.
    ///
    /// A longer slice is allowed, and the samples after the last plane are left out.
    #[error("{len} samples hold fewer than the {needed} the planes span")]
    PlanesLen {
        /// The length of the slice, in samples.
        len: usize,
        /// The samples that the planes need.
        needed: usize,
    },
    /// The stride is shorter than a plane, so that planes would overlap.
    #[error("planes {stride} frames apart cannot hold {frames} frames each")]
    Stride {
        /// The frames from the start of one plane to the next.
        stride: Samples,
        /// The frames in each plane.
        frames: Samples,
    },
    /// The source and the destination have different lengths.
    ///
    /// The lengths are in frames for views, and in samples for plain slices.
    #[error("the source holds {src} and the destination {dst}")]
    LengthMismatch {
        /// The length of the source.
        src: Samples,
        /// The length of the destination.
        dst: Samples,
    },
    /// The source and the destination have different numbers of channels.
    #[error("the source is {src:?} and the destination {dst:?}")]
    WidthMismatch {
        /// The channels of what you passed in.
        src: ChannelCount,
        /// The channels that were needed.
        dst: ChannelCount,
    },
}
