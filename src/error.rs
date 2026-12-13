//! [`BufferError`], the error a view's construction or a conversion returns.

use crate::{ChannelCount, ChannelIndex, TryFromChannelCountError};
use tutti_units::Samples;

/// Why a view was not built, or a conversion was not run.
///
/// Nothing is truncated or zero-filled to make a mismatch fit: the call that
/// meets one returns the error and touches nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum BufferError {
    /// The width does not fit a [`ChannelCount`].
    #[error(transparent)]
    Layout(#[from] TryFromChannelCountError),
    /// An interleaved slice ends mid-frame.
    #[error("{len} samples are not a whole number of {width:?} frames")]
    PartialFrame {
        /// The slice length, in samples.
        len: usize,
        /// The frame width.
        width: ChannelCount,
    },
    /// A plane is not as long as the first one.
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
    /// Planes start closer together than they are long.
    #[error("planes {stride} frames apart cannot hold {frames} frames each")]
    Stride {
        /// The frames from one plane's start to the next's.
        stride: Samples,
        /// The frames each plane holds.
        frames: Samples,
    },
    /// Source and destination hold different lengths: in frames for views, in samples for flat
    /// slices.
    #[error("the source holds {src} and the destination {dst}")]
    LengthMismatch {
        /// The source's frame count.
        src: Samples,
        /// The destination's frame count.
        dst: Samples,
    },
    /// Source and destination have different widths.
    #[error("the source is {src:?} and the destination {dst:?}")]
    WidthMismatch {
        /// The source's width.
        src: ChannelCount,
        /// The destination's width.
        dst: ChannelCount,
    },
}
