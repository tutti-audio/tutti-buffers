//! One block of a processor: [`Block`] (its frame count, with input and output planes checked
//! to hold it, and [`BlockByWidth`] its float width as an arm) and the [`MaxBlock`] a processor is
//! prepared for.

use crate::{BlockSide, BufferError, Float, FloatWidth, Planes, PlanesMut, Sample};
use tutti_units::Samples;

/// One block: its frame count, and its input and output views at that count.
///
/// A processor reads `input` and writes `output` over the block's frames. The
/// block is built once by [`new`](Self::new), which refuses a view with
/// channels at another frame count, so a processor taking a `Block`
/// never meets one. An empty view ([`Planes::default`],
/// [`PlanesMut::default`], no channels) is the side of a processor with none
/// (an instrument's input, a MIDI effect's output); the block still carries
/// its frame count.
///
/// ```
/// use tutti_buffers::{Block, Planes, PlanesMut};
/// use tutti_units::Samples;
///
/// let left = [0.5f32; 4];
/// let input = [&left[..]];
/// let (mut out_l, mut out_r) = ([0.0f32; 4], [0.0f32; 4]);
/// let mut output = [&mut out_l[..], &mut out_r[..]];
///
/// let mut block = Block::new(
///     Samples::new(4),
///     Planes::new(&input).unwrap(),
///     PlanesMut::new(&mut output).unwrap(),
/// )
/// .unwrap();
/// assert_eq!(block.frames(), Samples::new(4));
/// assert_eq!(block.input().layout().count(), 1);
/// assert_eq!(block.output().layout().count(), 2);
///
/// // A MIDI effect has no audio on either side; the block keeps its length.
/// let block = Block::<f32>::new(Samples::new(4), Planes::default(), PlanesMut::default()).unwrap();
/// assert_eq!(block.frames(), Samples::new(4));
/// ```
#[derive(Debug)]
pub struct Block<'data, S: Sample = f32> {
    frames: Samples,
    input: Planes<'data, S>,
    output: PlanesMut<'data, 'data, S>,
}

impl<'data, S: Sample> Block<'data, S> {
    /// The block of `frames` over tables of slices, one slice per channel. No
    /// inputs is an empty `inputs`; no outputs an empty `outputs`, and the
    /// block still has its `frames`.
    ///
    /// # Errors
    ///
    /// [`BufferError`] when the channels of a direction differ in length, or a
    /// direction with channels does not hold `frames`.
    pub fn from_slices(
        frames: Samples,
        inputs: &'data [&'data [S]],
        outputs: &'data mut [&'data mut [S]],
    ) -> Result<Self, BufferError> {
        let input = if inputs.is_empty() {
            Planes::default()
        } else {
            Planes::new(inputs)?
        };
        let output = if outputs.is_empty() {
            PlanesMut::default()
        } else {
            PlanesMut::new(outputs)?
        };
        Self::new(frames, input, output)
    }
}

/// A borrowed [`Block`] at its float width: the `f32` block or the `f64` one.
///
/// What [`Block::by_width`] returns, for code written for one width (a plugin format's ABI)
/// that is generic over the float. It carries no conversion: `F32` holds the block when the
/// float is `f32`, `F64` when it is `f64`. The two arms are exhaustive: [`Float`] is closed
/// (`Sample` is sealed), so a float width is one of them.
///
/// ```
/// use tutti_buffers::{Block, BlockByWidth, FloatWidth};
/// use tutti_units::Samples;
///
/// let mut block = Block::<f32>::paired(Default::default(), Default::default())?;
/// assert_eq!(block.by_width().width(), FloatWidth::F32);
/// assert!(matches!(block.by_width(), BlockByWidth::F32(_)));
/// # Ok::<(), tutti_buffers::BufferError>(())
/// ```
#[derive(Debug)]
pub enum BlockByWidth<'x, 'data> {
    /// The block, at `f32`.
    F32(&'x mut Block<'data, f32>),
    /// The block, at `f64`.
    F64(&'x mut Block<'data, f64>),
}

impl BlockByWidth<'_, '_> {
    /// The width this block is at.
    #[must_use]
    pub const fn width(&self) -> FloatWidth {
        match self {
            Self::F32(_) => FloatWidth::F32,
            Self::F64(_) => FloatWidth::F64,
        }
    }
}

impl<'data, S: Float> Block<'data, S> {
    /// This block as its `f32` or its `f64` self, borrowed: the type-level fact that `S` is
    /// one of the two. Nothing is converted or copied.
    #[must_use]
    pub fn by_width(&mut self) -> BlockByWidth<'_, 'data> {
        S::block_by_width(self)
    }
}

impl<'data, S: Sample> Block<'data, S> {
    /// The block of `frames` frames over `input` and `output`.
    ///
    /// # Errors
    ///
    /// [`BufferError::BlockLengthMismatch`] when a view with channels holds a
    /// frame count other than `frames`; the input is checked first.
    pub fn new(
        frames: Samples,
        input: Planes<'data, S>,
        output: PlanesMut<'data, 'data, S>,
    ) -> Result<Self, BufferError> {
        let check = |side, channels, found| {
            if channels > 0 && found != frames {
                Err(BufferError::BlockLengthMismatch {
                    side,
                    block: frames,
                    found,
                })
            } else {
                Ok(())
            }
        };
        check(BlockSide::Input, input.layout().count(), input.frames())?;
        check(BlockSide::Output, output.layout().count(), output.frames())?;
        Ok(Self {
            frames,
            input,
            output,
        })
    }

    /// The block of `input` and `output`, at the frame count of whichever has channels (the
    /// input's when both do).
    ///
    /// # Errors
    ///
    /// [`BufferError::BlockLengthMismatch`] when the two have different frame counts.
    pub fn paired(
        input: Planes<'data, S>,
        output: PlanesMut<'data, 'data, S>,
    ) -> Result<Self, BufferError> {
        let frames = if input.layout().count() > 0 {
            input.frames()
        } else {
            output.frames()
        };
        Self::new(frames, input, output)
    }

    /// The block's frame count.
    #[must_use]
    pub const fn frames(&self) -> Samples {
        self.frames
    }

    /// The input planes; empty for a processor with no input.
    #[must_use]
    pub const fn input(&self) -> Planes<'data, S> {
        self.input
    }

    /// The output planes, reborrowed: their samples are writable, the views
    /// themselves are not replaceable, so the frame counts stay equal.
    #[must_use]
    pub fn output(&mut self) -> PlanesMut<'_, 'data, S> {
        self.output.reborrow()
    }

    /// The input and the output at once, for a processor that reads one while
    /// it writes the other.
    #[must_use]
    pub fn split(&mut self) -> (Planes<'data, S>, PlanesMut<'_, 'data, S>) {
        (self.input, self.output.reborrow())
    }

    /// The frame count, the input and the output, taken apart.
    #[must_use]
    pub fn into_parts(self) -> (Samples, Planes<'data, S>, PlanesMut<'data, 'data, S>) {
        (self.frames, self.input, self.output)
    }
}

/// The longest block a processor will ever be handed: from one frame up to
/// [`u32::MAX`].
///
/// The ceiling is the widest frame count a plugin format or a device API takes
/// (a CLAP `max_frames_count` is a `u32`), so a host reads it with
/// [`get_u32`](Self::get_u32) and never converts fallibly. A format that takes
/// less (VST3's is an `i32`) keeps its own check.
///
/// A device's callback size (a *quantum*) is the same quantity, the longest
/// callback, so it is a `MaxBlock` too.
///
/// Scratch space is sized from the same number the caller enforces on every
/// block, so a processor never needs a truncating clamp.
///
/// # Examples
///
/// ```
/// use tutti_units::Samples;
/// use tutti_buffers::MaxBlock;
///
/// assert_eq!(MaxBlock::new(Samples::new(512)).map(MaxBlock::get), Some(512));
/// assert_eq!(MaxBlock::new(Samples::new(0)), None);
/// assert_eq!(MaxBlock::new(Samples::new(512)).map(MaxBlock::get_u32), Some(512));
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(try_from = "Samples", into = "Samples"))]
pub struct MaxBlock(u32);

impl MaxBlock {
    /// The longest block there is: [`u32::MAX`] frames.
    pub const MAX: Self = Self(u32::MAX);

    /// A block of up to `frames` frames, if that is from one to [`u32::MAX`].
    #[must_use]
    pub const fn new(frames: Samples) -> Option<Self> {
        let n = frames.get();
        if n == 0 || n as u64 > u32::MAX as u64 {
            None
        } else {
            // In range: checked just above.
            Some(Self(n as u32))
        }
    }

    /// A block of up to `frames` frames, for a literal or a constant.
    ///
    /// # Panics
    ///
    /// If `frames` is zero or above [`u32::MAX`], in a `const` context at
    /// compile time.
    #[must_use]
    pub const fn of(frames: Samples) -> Self {
        match Self::new(frames) {
            Some(block) => block,
            None => panic!("a block holds from one frame to u32::MAX"),
        }
    }

    /// The bound, in frames.
    #[must_use]
    pub const fn get(self) -> usize {
        self.0 as usize
    }

    /// The bound, in frames, as the `u32` the plugin formats and device APIs
    /// take. Never truncates: [`new`](Self::new) refuses what a `u32` cannot hold.
    #[must_use]
    pub const fn get_u32(self) -> u32 {
        self.0
    }

    /// The bound as a frame count.
    #[must_use]
    pub const fn samples(self) -> Samples {
        Samples::new(self.0 as usize)
    }
}

impl TryFrom<Samples> for MaxBlock {
    type Error = TryFromMaxBlockError;

    fn try_from(frames: Samples) -> Result<Self, TryFromMaxBlockError> {
        Self::new(frames).ok_or(TryFromMaxBlockError(frames))
    }
}

impl From<MaxBlock> for Samples {
    fn from(block: MaxBlock) -> Samples {
        block.samples()
    }
}

/// A block of no frames or more than [`u32::MAX`] (see [`MaxBlock::new`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("a block holds from one frame to {} frames, got {}", u32::MAX, .0)]
pub struct TryFromMaxBlockError(pub Samples);

#[cfg(test)]
mod tests;
