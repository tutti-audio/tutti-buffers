//! [`Block`], [`BlockByWidth`], [`StreamCounts`] and [`MaxBlock`].

use crate::{
    BufferError, ChannelCount, Float, FloatWidth, Interleaved, InterleavedMut, Planes, PlanesMut,
    Sample, bounds,
};
use core::ops::RangeBounds;
use tutti_units::Samples;

/// The input and output audio of one call to an audio processor.
///
/// Sound is processed a short piece at a time, and each piece is a *block*. It holds a [`Planes`]
/// to read and a [`PlanesMut`] to write, both with the same number of frames.
///
/// # Examples
///
/// A mono input and a stereo output of four frames:
///
/// ```
/// use tutti_buffers::{Block, ChannelCount, Planes, PlanesMut};
/// use tutti_units::Samples;
///
/// let input = [0.5f32; 4];
/// let mut output = [0.0f32; 8];
/// let mut block = Block::new(
///     Planes::new(&input, ChannelCount::MONO)?,
///     PlanesMut::new(&mut output, ChannelCount::STEREO)?,
/// )?;
/// assert_eq!(block.frames(), Samples::new(4));
/// assert_eq!(block.output().channels(), ChannelCount::STEREO);
/// # Ok::<(), tutti_buffers::BufferError>(())
/// ```
///
/// # A side with no audio
///
/// An instrument has no audio input. A processor of note messages has no audio at all.
///
/// Pass [`Planes::default`] or [`PlanesMut::default`] for a missing side. The block takes its
/// length from the other side. With neither, use [`empty`](Self::empty).
#[derive(Debug)]
pub struct Block<'data, S: Sample = f32> {
    frames: Samples,
    input: Planes<'data, S>,
    output: PlanesMut<'data, S>,
}

/// A [`Block`] that is known to be `f32` or `f64`.
///
/// Code that is generic over [`Float`] can `match` on it to call an interface written for one of
/// the two, such as a plugin's `f32` entry point. Nothing is converted or copied.
///
/// # Examples
///
/// ```
/// use tutti_buffers::{Block, BlockByWidth, FloatWidth};
/// use tutti_units::Samples;
///
/// let mut block = Block::<f32>::empty(Samples::new(8));
/// assert_eq!(block.by_width().width(), FloatWidth::F32);
/// assert!(matches!(block.by_width(), BlockByWidth::F32(_)));
/// ```
#[derive(Debug)]
pub enum BlockByWidth<'x, 'data> {
    /// A block of `f32` audio.
    F32(&'x mut Block<'data, f32>),
    /// A block of `f64` audio.
    F64(&'x mut Block<'data, f64>),
}

impl BlockByWidth<'_, '_> {
    /// Returns whether this is the `f32` or the `f64` variant.
    #[must_use]
    pub const fn width(&self) -> FloatWidth {
        match self {
            Self::F32(_) => FloatWidth::F32,
            Self::F64(_) => FloatWidth::F64,
        }
    }
}

impl<'data, S: Float> Block<'data, S> {
    /// Returns the block as a [`BlockByWidth`], so that you can `match` on its number type.
    #[must_use]
    pub fn by_width(&mut self) -> BlockByWidth<'_, 'data> {
        S::block_by_width(self)
    }
}

impl<'data, S: Sample> Block<'data, S> {
    /// Creates a block from an input and an output.
    ///
    /// # Errors
    ///
    /// Returns [`BufferError::LengthMismatch`] if both sides have channels and their frame counts
    /// differ.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_buffers::{Block, Planes, PlanesMut};
    ///
    /// let input = [0.0f32; 4];
    /// let mut output = [0.0f32; 3];
    /// assert!(Block::new(Planes::mono(&input), PlanesMut::mono(&mut output)).is_err());
    /// ```
    pub fn new(input: Planes<'data, S>, output: PlanesMut<'data, S>) -> Result<Self, BufferError> {
        let frames = if input.channels() == ChannelCount::EMPTY {
            output.frames()
        } else {
            if output.channels() != ChannelCount::EMPTY {
                bounds::same_len(input.frames().get(), output.frames().get())?;
            }
            input.frames()
        };
        Ok(Self {
            frames,
            input,
            output,
        })
    }

    /// Creates a block of `frames` frames with no audio on either side.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_buffers::Block;
    /// use tutti_units::Samples;
    ///
    /// let block = Block::<f32>::empty(Samples::new(4));
    /// assert_eq!(block.frames(), Samples::new(4));
    /// ```
    #[must_use]
    pub fn empty(frames: Samples) -> Self {
        Self {
            frames,
            input: Planes::default(),
            output: PlanesMut::default(),
        }
    }

    /// Returns the number of frames in the block.
    #[must_use]
    pub const fn frames(&self) -> Samples {
        self.frames
    }

    /// Returns the input. It has no channels if the processor has no audio input.
    #[must_use]
    pub const fn input(&self) -> Planes<'data, S> {
        self.input
    }

    /// Returns the output, writable.
    #[must_use]
    pub fn output(&mut self) -> PlanesMut<'_, S> {
        self.output.reborrow()
    }

    /// Returns the input and the output together, so that you can read one while writing the other.
    ///
    /// # Examples
    ///
    /// Copy the input to the output:
    ///
    /// ```
    /// use tutti_buffers::{Block, Planes, PlanesMut};
    ///
    /// let input = [1.0f32, 2.0];
    /// let mut output = [0.0f32; 2];
    /// let mut block = Block::new(Planes::mono(&input), PlanesMut::mono(&mut output))?;
    /// let (from, mut to) = block.split();
    /// to.plane_mut(0).copy_from_slice(from.plane(0));
    /// assert_eq!(output, input);
    /// # Ok::<(), tutti_buffers::BufferError>(())
    /// ```
    #[must_use]
    pub fn split(&mut self) -> (Planes<'data, S>, PlanesMut<'_, S>) {
        (self.input, self.output.reborrow())
    }

    /// Takes the block apart into its length, input and output.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_buffers::Block;
    /// use tutti_units::Samples;
    ///
    /// let (frames, input, output) = Block::<f32>::empty(Samples::new(64)).into_parts();
    /// assert_eq!(frames, Samples::new(64));
    /// assert_eq!(input.channels(), output.channels()); // both empty
    /// ```
    #[must_use]
    pub fn into_parts(self) -> (Samples, Planes<'data, S>, PlanesMut<'data, S>) {
        (self.frames, self.input, self.output)
    }

    /// Returns a block that covers only a range of frames.
    ///
    /// Use it to process part of a block, for example up to the moment a note starts. A side with
    /// no channels stays empty.
    ///
    /// # Panics
    ///
    /// Panics if the range is out of bounds. [`get_slice_mut`](Self::get_slice_mut) returns `None`
    /// instead.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_buffers::{Block, Planes, PlanesMut};
    /// use tutti_units::Samples;
    ///
    /// let input = [1.0f32, 2.0, 3.0, 4.0];
    /// let mut output = [0.0f32; 4];
    /// let mut block = Block::new(Planes::mono(&input), PlanesMut::mono(&mut output))?;
    ///
    /// let mut part = block.slice_mut(1..3);
    /// assert_eq!(part.frames(), Samples::new(2));
    /// assert_eq!(part.input().plane(0), [2.0, 3.0]);
    /// part.output().plane_mut(0).fill(9.0);
    /// drop(part);
    /// assert_eq!(output, [0.0, 9.0, 9.0, 0.0]);
    /// # Ok::<(), tutti_buffers::BufferError>(())
    /// ```
    #[must_use]
    #[track_caller]
    pub fn slice_mut(&mut self, frames: impl RangeBounds<usize>) -> Block<'_, S> {
        let range = bounds::slice(frames, self.frames);
        self.cut(range)
    }

    /// Returns a block over a range of frames, or `None` if the range is out of bounds.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_buffers::Block;
    /// use tutti_units::Samples;
    ///
    /// let mut block = Block::<f32>::empty(Samples::new(64));
    /// assert_eq!(block.get_slice_mut(32..).map(|b| b.frames().get()), Some(32));
    /// assert!(block.get_slice_mut(..65).is_none());
    /// ```
    #[must_use]
    pub fn get_slice_mut(&mut self, frames: impl RangeBounds<usize>) -> Option<Block<'_, S>> {
        let range = bounds::get(frames, self.frames)?;
        Some(self.cut(range))
    }

    /// The block over an in-bounds frame range.
    fn cut(&mut self, range: core::ops::Range<usize>) -> Block<'_, S> {
        let input = if self.input.channels() == ChannelCount::EMPTY {
            Planes::default()
        } else {
            self.input.slice(range.clone())
        };
        let output = if self.output.channels() == ChannelCount::EMPTY {
            PlanesMut::default()
        } else {
            self.output.slice_mut(range.clone())
        };
        Block {
            frames: Samples::new(range.len()),
            input,
            output,
        }
    }

    /// Checks that the block has the channels your processor expects.
    ///
    /// Call it before touching a sample, so that a wrong block is never half processed. The input
    /// is checked first. [`ChannelCount::EMPTY`] means that no input or output is expected.
    ///
    /// # Errors
    ///
    /// Returns [`BlockMismatch::Input`] or [`BlockMismatch::Output`] for the first side that
    /// differs.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_buffers::{Block, BlockMismatch, ChannelCount, Planes, PlanesMut};
    ///
    /// let input = [0.0f32; 4];
    /// let mut output = [0.0f32; 8];
    /// let block = Block::new(
    ///     Planes::new(&input, ChannelCount::MONO)?,
    ///     PlanesMut::new(&mut output, ChannelCount::STEREO)?,
    /// )?;
    /// assert_eq!(block.check_channels(ChannelCount::MONO, ChannelCount::STEREO), Ok(()));
    /// assert_eq!(
    ///     block.check_channels(ChannelCount::STEREO, ChannelCount::STEREO),
    ///     Err(BlockMismatch::Input { expected: ChannelCount::STEREO, found: ChannelCount::MONO }),
    /// );
    /// # Ok::<(), tutti_buffers::BufferError>(())
    /// ```
    pub fn check_channels(
        &self,
        input: ChannelCount,
        output: ChannelCount,
    ) -> Result<(), BlockMismatch> {
        let found = self.input.channels();
        if found != input {
            return Err(BlockMismatch::Input {
                expected: input,
                found,
            });
        }
        self.check_output(output)
    }

    /// Checks only the output's channels, for a processor that takes any input, such as a mixdown.
    ///
    /// # Errors
    ///
    /// Returns [`BlockMismatch::Output`] if the output's channels differ.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_buffers::{Block, ChannelCount, Planes, PlanesMut};
    ///
    /// let input = [0.0f32; 2];
    /// let mut output = [0.0f32; 4];
    /// let block = Block::new(
    ///     Planes::mono(&input),
    ///     PlanesMut::new(&mut output, ChannelCount::STEREO)?,
    /// )?;
    /// assert!(block.check_output(ChannelCount::STEREO).is_ok()); // the input is not checked
    /// assert!(block.check_output(ChannelCount::MONO).is_err());
    /// # Ok::<(), tutti_buffers::BufferError>(())
    /// ```
    pub fn check_output(&self, output: ChannelCount) -> Result<(), BlockMismatch> {
        let found = self.output.channels();
        if found != output {
            return Err(BlockMismatch::Output {
                expected: output,
                found,
            });
        }
        Ok(())
    }

    /// Checks that another view has as many frames as the block.
    ///
    /// Use it for an extra input, such as a *sidechain*: a second signal that controls an effect.
    /// Its number type may differ from the block's.
    ///
    /// # Errors
    ///
    /// Returns [`BlockMismatch::Frames`] if the frame counts differ.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_buffers::{Block, BlockMismatch, Planes};
    /// use tutti_units::Samples;
    ///
    /// let block = Block::<f32>::empty(Samples::new(4));
    /// assert!(block.check_frames(&Planes::mono(&[0.0f32; 4])).is_ok());
    /// assert!(matches!(
    ///     block.check_frames(&Planes::mono(&[0.0f32; 3])),
    ///     Err(BlockMismatch::Frames { .. })
    /// ));
    /// ```
    pub fn check_frames<T: Sample>(&self, view: &Planes<'_, T>) -> Result<(), BlockMismatch> {
        if view.frames() != self.frames {
            return Err(BlockMismatch::Frames {
                expected: self.frames,
                found: view.frames(),
            });
        }
        Ok(())
    }
}

/// The error for a block whose shape a processor cannot take.
///
/// The check methods of [`Block`] return it, and so does
/// [`check_interleaved`](Self::check_interleaved).
///
/// # Examples
///
/// ```
/// use tutti_buffers::{Block, ChannelCount};
/// use tutti_units::Samples;
///
/// let block = Block::<f32>::empty(Samples::new(4));
/// let error = block.check_output(ChannelCount::MONO).unwrap_err();
/// assert_eq!(error.to_string(), "the block's output has 0 channels; the processor writes 1");
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, thiserror::Error)]
#[non_exhaustive]
pub enum BlockMismatch {
    /// The input has a different number of channels than the processor takes.
    #[error("the block's input has {} channels; the processor takes {}", found.count(), expected.count())]
    Input {
        /// The channels the processor takes.
        expected: ChannelCount,
        /// The channels the input has.
        found: ChannelCount,
    },
    /// The output has a different number of channels than the processor writes.
    #[error("the block's output has {} channels; the processor writes {}", found.count(), expected.count())]
    Output {
        /// The channels the processor writes.
        expected: ChannelCount,
        /// The channels the output has.
        found: ChannelCount,
    },
    /// Two views that are processed together have different frame counts.
    #[error("a view has {} frames; {} are needed", found.get(), expected.get())]
    Frames {
        /// The frame count needed: that of the block or of the input.
        expected: Samples,
        /// The frame count of the other view.
        found: Samples,
    },
}

impl BlockMismatch {
    /// Checks that an interleaved input and output both have `channels` channels and equal length.
    ///
    /// The two may have different number types. The input is checked first, then the output, then
    /// the frames.
    ///
    /// # Errors
    ///
    /// Returns [`BlockMismatch::Input`], [`BlockMismatch::Output`] or [`BlockMismatch::Frames`],
    /// whichever applies first. For frames, `expected` is the input's count.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_buffers::{BlockMismatch, ChannelCount, Interleaved, InterleavedMut};
    ///
    /// let input = [0.0f32; 4];
    /// let mut output = [0i16; 4];
    /// let (x, y) = (
    ///     Interleaved::new(&input, ChannelCount::STEREO)?,
    ///     InterleavedMut::new(&mut output, ChannelCount::STEREO)?,
    /// );
    /// assert_eq!(BlockMismatch::check_interleaved(&x, &y, ChannelCount::STEREO), Ok(()));
    /// assert_eq!(
    ///     BlockMismatch::check_interleaved(&x, &y, ChannelCount::MONO),
    ///     Err(BlockMismatch::Input { expected: ChannelCount::MONO, found: ChannelCount::STEREO }),
    /// );
    /// # Ok::<(), tutti_buffers::BufferError>(())
    /// ```
    pub fn check_interleaved<A: Sample, B: Sample>(
        input: &Interleaved<'_, A>,
        output: &InterleavedMut<'_, B>,
        channels: ChannelCount,
    ) -> Result<(), Self> {
        if input.channels() != channels {
            return Err(Self::Input {
                expected: channels,
                found: input.channels(),
            });
        }
        if output.channels() != channels {
            return Err(Self::Output {
                expected: channels,
                found: output.channels(),
            });
        }
        if input.frames() != output.frames() {
            return Err(Self::Frames {
                expected: input.frames(),
                found: output.frames(),
            });
        }
        Ok(())
    }
}

/// How many frames one call read and how many it wrote.
///
/// A resampler or a time stretcher does not write as many frames as it reads. It returns this, and
/// you move your input on by `consumed` and your output by `produced`.
///
/// # Examples
///
/// A call that halves the sample rate, with room for three output frames:
///
/// ```
/// use tutti_buffers::StreamCounts;
/// use tutti_units::Samples;
///
/// let counts = StreamCounts { consumed: Samples::new(6), produced: Samples::new(3) };
/// assert_eq!(counts.consumed.get(), 2 * counts.produced.get());
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct StreamCounts {
    /// The frames read, from the start of the input.
    pub consumed: Samples,
    /// The frames written, from the start of the output.
    pub produced: Samples,
}

/// The most frames a processor will ever be given in one block.
///
/// A processor can allocate its working memory for this many frames when it is created. A sound
/// device's callback size (its *quantum*) is the same number.
///
/// It is from 1 to [`u32::MAX`].
///
/// # Examples
///
/// ```
/// use tutti_buffers::MaxBlock;
/// use tutti_units::Samples;
///
/// assert_eq!(MaxBlock::new(Samples::new(512)).map(MaxBlock::get), Some(512));
/// assert_eq!(MaxBlock::new(Samples::new(0)), None);
/// ```
///
/// # Plugin formats
///
/// The limit is `u32::MAX` because no interface uses a wider number; Audio Unit's maximum frames
/// per slice is a `u32`.
///
/// Some are narrower, so check the value yourself. CLAP's `max_frames_count` is limited to
/// `1..=i32::MAX`, and VST3 and VST2 take an `i32`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(try_from = "Samples", into = "Samples"))]
pub struct MaxBlock(u32);

impl MaxBlock {
    /// The largest value, [`u32::MAX`] frames.
    pub const MAX: Self = Self(u32::MAX);

    /// Creates a `MaxBlock`, or returns `None` if `frames` is 0 or above [`u32::MAX`].
    ///
    /// See [`MaxBlock`](Self#examples) for an example.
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

    /// Returns the number of frames.
    ///
    /// See [`MaxBlock`](Self#examples) for an example.
    #[must_use]
    pub const fn get(self) -> usize {
        self.0 as usize
    }

    /// Returns the number of frames as a `u32`, as plugin and device interfaces take it.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_buffers::MaxBlock;
    ///
    /// assert_eq!(MaxBlock::MAX.get_u32(), u32::MAX);
    /// ```
    #[must_use]
    pub const fn get_u32(self) -> u32 {
        self.0
    }

    /// Returns the number of frames as a [`Samples`].
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_buffers::MaxBlock;
    /// use tutti_units::Samples;
    ///
    /// assert_eq!(MaxBlock::MAX.samples(), Samples::new(u32::MAX as usize));
    /// ```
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

/// The error from turning 0, or more than [`u32::MAX`], into a [`MaxBlock`].
///
/// It holds the refused value.
///
/// # Examples
///
/// ```
/// use tutti_buffers::{MaxBlock, TryFromMaxBlockError};
/// use tutti_units::Samples;
///
/// assert_eq!(MaxBlock::try_from(Samples::ZERO), Err(TryFromMaxBlockError(Samples::ZERO)));
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("a block holds from one frame to {} frames, got {}", u32::MAX, .0)]
pub struct TryFromMaxBlockError(pub Samples);

#[cfg(test)]
mod tests;
