//! [`Block`], [`BlockByWidth`], [`StreamCounts`] and [`MaxBlock`].

use crate::{
    BufferError, ChannelCount, Float, FloatWidth, Interleaved, InterleavedMut, Planes, PlanesMut,
    Sample, bounds,
};
use core::ops::RangeBounds;
use tutti_units::Samples;

/// The input and output audio for one call of an audio processor: a [`Planes`] to read and a
/// [`PlanesMut`] to write, both with the same number of frames.
///
/// A *block* is the group of frames a processor handles in one call.
/// [`new`](Self::new) returns an error if the two sides have channels but different frame
/// counts, so a processor taking a `Block` never meets that. A side with no channels
/// ([`Planes::default`], [`PlanesMut::default`]) is for a processor with no audio input (an
/// instrument) or no audio output (a MIDI effect); the block then takes its frame count from
/// the other side. [`empty`](Self::empty) is a block with neither.
///
/// ```
/// use tutti_buffers::{Block, ChannelCount, Planes, PlanesMut};
/// use tutti_units::Samples;
///
/// let input = [0.5f32; 4];
/// let mut output = [0.0f32; 8];
///
/// let mut block = Block::new(
///     Planes::new(&input, ChannelCount::MONO).unwrap(),
///     PlanesMut::new(&mut output, ChannelCount::STEREO).unwrap(),
/// )
/// .unwrap();
/// assert_eq!(block.frames(), Samples::new(4));
/// assert_eq!(block.input().channels().count(), 1);
/// assert_eq!(block.output().channels().count(), 2);
///
/// // A MIDI effect has no audio on either side; the block keeps its length.
/// let block = Block::<f32>::empty(Samples::new(4));
/// assert_eq!(block.frames(), Samples::new(4));
/// ```
#[derive(Debug)]
pub struct Block<'data, S: Sample = f32> {
    frames: Samples,
    input: Planes<'data, S>,
    output: PlanesMut<'data, S>,
}

/// A borrowed [`Block`] of either `f32` or `f64`.
///
/// What [`Block::by_width`] returns. Code that is generic over a [`Float`] can `match` it to
/// call an interface written for one width, such as a plugin format's `f32` and `f64` entry
/// points. Nothing is converted or copied. A `Float` is always `f32` or `f64`, so the two
/// variants are the only cases.
///
/// ```
/// use tutti_buffers::{Block, BlockByWidth, FloatWidth};
/// use tutti_units::Samples;
///
/// let mut block = Block::<f32>::new(Default::default(), Default::default())?;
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
    /// The block of `input` and `output`, at the frame count of whichever has channels (the
    /// input's when both do).
    ///
    /// # Errors
    ///
    /// [`BufferError::LengthMismatch`] when both have channels at different frame counts.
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

    /// The block of `frames` frames with no audio on either side: an event-only processor's.
    #[must_use]
    pub fn empty(frames: Samples) -> Self {
        Self {
            frames,
            input: Planes::default(),
            output: PlanesMut::default(),
        }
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
    pub fn output(&mut self) -> PlanesMut<'_, S> {
        self.output.reborrow()
    }

    /// The input and the output at once, for a processor that reads one while
    /// it writes the other.
    #[must_use]
    pub fn split(&mut self) -> (Planes<'data, S>, PlanesMut<'_, S>) {
        (self.input, self.output.reborrow())
    }

    /// The frame count, the input and the output, taken apart.
    #[must_use]
    pub fn into_parts(self) -> (Samples, Planes<'data, S>, PlanesMut<'data, S>) {
        (self.frames, self.input, self.output)
    }

    /// The block over a frame range: every side that has channels, cut to the range, so a
    /// caller processes part of a block as it would a whole one. A side with no channels stays
    /// empty.
    ///
    /// # Panics
    ///
    /// If the range is out of bounds ([`get_slice_mut`](Self::get_slice_mut) is the form that
    /// returns `None`).
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_buffers::{Block, ChannelCount, Planes, PlanesMut};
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

    /// The block over a frame range, or `None` if the range is out of bounds.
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

    /// Checks that the block has `input` channels in and `output` channels out: what a processor
    /// built for those widths calls before it reads or writes a sample.
    ///
    /// The input is checked first. A side with no channels ([`ChannelCount::EMPTY`]) is a side
    /// the processor does not have, so `EMPTY` is the input to expect of an instrument.
    ///
    /// # Errors
    ///
    /// [`BlockMismatch::Input`] or [`BlockMismatch::Output`] for the first side whose channels
    /// differ.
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

    /// Checks that the block has `output` channels out, whatever its input: the check of a
    /// processor that takes any input and writes a fixed width, as a mixdown does.
    ///
    /// # Errors
    ///
    /// [`BlockMismatch::Output`] when the output's channels differ.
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

    /// Checks that `view`, read beside the block (an auxiliary input such as a sidechain), has
    /// the block's frame count. The view's sample type may differ from the block's.
    ///
    /// # Errors
    ///
    /// [`BlockMismatch::Frames`] when the view has another frame count.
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

/// A block that is not the shape a processor takes.
///
/// A processor checks a [`Block`] before it touches a sample
/// ([`check_channels`](Block::check_channels), [`check_output`](Block::check_output),
/// [`check_frames`](Block::check_frames)), so a block it refuses is never processed in part. A
/// block's input and output already have equal frame counts, so a mismatch is in the channels, or
/// in the frames of a view read beside the block.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum BlockMismatch {
    /// The input has other channels than the processor takes.
    #[error("the block's input has {} channels; the processor takes {}", found.count(), expected.count())]
    Input {
        /// The channels the processor takes.
        expected: ChannelCount,
        /// The channels the block's input has.
        found: ChannelCount,
    },
    /// The output has other channels than the processor writes.
    #[error("the block's output has {} channels; the processor writes {}", found.count(), expected.count())]
    Output {
        /// The channels the processor writes.
        expected: ChannelCount,
        /// The channels the block's output has.
        found: ChannelCount,
    },
    /// Two views that are processed together have different frame counts: a view read beside
    /// the block, or the output of a pair checked by
    /// [`check_interleaved`](BlockMismatch::check_interleaved).
    #[error("a view has {} frames; {} are needed", found.get(), expected.get())]
    Frames {
        /// The frame count needed: the block's, or the input's.
        expected: Samples,
        /// The other view's frame count.
        found: Samples,
    },
}

impl BlockMismatch {
    /// Checks a pair of interleaved views of any two sample types: `input` and `output` both have
    /// `channels` channels and the same frame count. What a processor that reads one format and
    /// writes another calls before it touches a sample.
    ///
    /// The input's channels are checked first, then the output's, then the frames. A frame
    /// mismatch is reported with the input's count as `expected` and the output's as `found`.
    ///
    /// # Errors
    ///
    /// [`BlockMismatch::Input`], [`BlockMismatch::Output`] or [`BlockMismatch::Frames`], the
    /// first that applies.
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

/// How many frames one processing call read from its input view and wrote to its output view.
///
/// A processor whose input and output lengths differ (a resampler, a time stretcher, a decoder)
/// cannot report both with one number. It returns a `StreamCounts`, and the caller advances its
/// input by `consumed` frames and its output by `produced`.
///
/// # Examples
///
/// ```
/// use tutti_buffers::StreamCounts;
/// use tutti_units::Samples;
///
/// // A 2:1 decimator given 8 input frames and room for 3 output frames.
/// let counts = StreamCounts { consumed: Samples::new(6), produced: Samples::new(3) };
/// assert_eq!(counts.consumed.get(), 2 * counts.produced.get());
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct StreamCounts {
    /// The input frames taken: the first this many of the input view.
    pub consumed: Samples,
    /// The output frames written: the first this many of the output view.
    pub produced: Samples,
}

/// The largest number of frames a processor will be given in one block, from one frame to
/// [`u32::MAX`].
///
/// The ceiling is the most a plugin or device interface can express (CLAP's `max_frames_count`
/// is a `u32`), so [`get_u32`](Self::get_u32) never fails. A processor can allocate its scratch
/// buffers for this many frames and rely on no call exceeding it. A device's callback size (its
/// *quantum*) is the same number. VST3 takes an `i32` and checks that itself.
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

/// The error returned when converting a [`Samples`] to a [`MaxBlock`] that is zero or above
/// [`u32::MAX`]. The field holds the value that was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("a block holds from one frame to {} frames, got {}", u32::MAX, .0)]
pub struct TryFromMaxBlockError(pub Samples);

#[cfg(test)]
mod tests;
