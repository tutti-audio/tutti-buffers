#![doc = include_str!("../README.md")]
//! Audio sample formats, what channels are, and the views and buffers that hold audio.
//!
//! From the bottom up:
//!
//! - **Sample formats.** A [`Sample`] is a storage format: `i8`, `i16`, [`I24`], `i32`, `f32` or
//!   `f64`. A [`Float`] is a `Sample` that arithmetic runs in (`f32` or `f64`), with its math in
//!   `libm`. The two never merge: a format says what a buffer holds, a float says what a
//!   processor computes in. [`AtomicSamples`] is a run of them another thread may read.
//! - **Channels.** A [`ChannelCount`] says how many ([`ChannelIndex`] names one). A
//!   [`ChannelMap`] says what they are: [`SpeakerArrangement`]s of [`Speaker`]s (the standard
//!   ones are [`SoundSystem`]s), an [`AmbisonicFormat`], or a [`Discrete`](ChannelMap::Discrete)
//!   set that is neither. A [`SignalSpec`] pairs a map with a sample rate; an [`Origin`] says
//!   whether a map was stated or guessed from a count.
//! - **Views** borrow a slice and allocate nothing; each is generic over the format and
//!   defaults to `f32`: [`Interleaved`] / [`InterleavedMut`] (whole
//!   frames in one slice), [`Planes`] / [`PlanesMut`] (one run per channel in one block at a
//!   stride). One channel of a planar view is a plain slice, and a mono
//!   buffer is a one-channel view (`mono(&[S])` on each of the four). A [`Block`] is one block's frame count with its input and
//!   output planes.
//! - **Owned buffers** hand those views out and take frames in: [`InterleavedBuf`] owns what
//!   [`Interleaved`] borrows, [`PlanesBuf`] what [`Planes`] borrows, and an [`AudioBuf`] is a
//!   `PlanesBuf` with its `SignalSpec`. [`AnyAudioBuf`] is one of any format.
//! - **Operations.** [`convert`] changes format over two slices of one length;
//!   [`Planes::interleave_into`] and [`PlanesMut::deinterleave_from`] change layout and format in
//!   one pass between planes and an interleaved slice (the planes give the width and the frame
//!   count). Each returns the [`ClippedSamples`](tutti_units::ClippedSamples) it made; a mismatch
//!   is an error, never a short copy.
//!
//! Construction checks once and returns a [`BufferError`] for a block that is not whole frames or
//! planes, or a stride below the frame count; nothing truncates. A width of no channels holds no
//! samples and no frames. Frame positions and ranges are `usize` (`slice(1..3)`, `frame(2)`);
//! a view's [`frames`](Interleaved::frames) is [`Samples`](tutti_units::Samples).
#![cfg_attr(docsrs, feature(doc_cfg))]
#![cfg_attr(not(test), no_std)]
#![forbid(unsafe_code)]

extern crate alloc;

// Sample formats.
mod atomic;
mod float;
mod sample;
// Channels.
mod ambisonic;
mod channel_count;
mod channel_map;
mod signal_spec;
mod sound_system;
mod speaker;
// Views.
mod block;
mod interleaved;
mod planes;
// Owned buffers.
mod audio_buf;
mod interleaved_buf;
mod planes_buf;
// Operations and what they share.
mod bounds;
#[cfg(test)]
mod contract;
mod error;

// Sample formats.
pub use atomic::{AtomicSample, AtomicSamples};
pub use float::{Float, FloatWidth, IntoFloat, TryFromFloatWidthError};
pub use sample::{I24, Sample, SampleFormat, TryFromI24Error, convert};
// Channels.
pub use ambisonic::{
    AmbisonicFormat, AmbisonicNormalization, AmbisonicOrder, AmbisonicOrdering,
    TryFromAmbisonicOrderError,
};
pub use channel_count::{
    ChannelCount, ChannelIndex, MAX_CHANNELS, TryFromChannelCountError, TryFromChannelIndexError,
};
pub use channel_map::{ChannelMap, Origin};
pub use signal_spec::SignalSpec;
pub use sound_system::SoundSystem;
pub use speaker::{Speaker, SpeakerArrangement, SpeakerArrangementError};
// Views.
pub use block::{Block, BlockByWidth, MaxBlock, TryFromMaxBlockError};
pub use interleaved::{Interleaved, InterleavedMut};
pub use planes::{PlaneIter, PlaneIterMut, Planes, PlanesMut};
// Owned buffers.
pub use audio_buf::{AnyAudioBuf, AudioBuf, TryFromAnyAudioBufError};
pub use interleaved_buf::InterleavedBuf;
pub use planes_buf::PlanesBuf;
// Operations.
pub use error::BufferError;
// `Float` requires `bytemuck::Pod`, so a user's float type names it.
pub use bytemuck::Pod;
