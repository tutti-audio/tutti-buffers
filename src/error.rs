//! [`BufferError`], the one refusal a view's construction or a conversion gives.

use crate::{ChannelCount, ChannelIndex, TryFromChannelCountError};
use tutti_units::Samples;

/// Why a view was not built, or a conversion was not run.
///
/// Nothing is truncated or zero-filled to make a mismatch fit: the call that
/// meets one returns the error and touches nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum BufferError {
    /// The width is zero channels, so a frame count is undefined.
    #[error("a buffer needs at least one channel")]
    ZeroWidth,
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
    /// A block of samples is not the size the planes laid over it span.
    #[error("{len} samples do not fit the {needed} the planes span")]
    PlanesLen {
        /// The block's length, in samples.
        len: usize,
        /// The samples the planes span.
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
    /// Source and destination hold different frame counts.
    #[error("the source holds {src} frames and the destination {dst}")]
    LengthMismatch {
        /// The source's frame count.
        src: Samples,
        /// The destination's frame count.
        dst: Samples,
    },
    /// A view of a block holds a different frame count from the block.
    #[error("the block is {block} frames and its {side} holds {found}")]
    BlockLengthMismatch {
        /// Which of the block's views.
        side: BlockSide,
        /// The block's frame count.
        block: Samples,
        /// The view's frame count.
        found: Samples,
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

/// Which view of a block a [`BufferError::BlockLengthMismatch`] names.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BlockSide {
    /// The input planes.
    Input,
    /// The output planes.
    Output,
}

impl core::fmt::Display for BlockSide {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str(match self {
            Self::Input => "input",
            Self::Output => "output",
        })
    }
}
