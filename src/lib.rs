#![doc = include_str!("../README.md")]
//! Audio sample formats and the borrowed views over them.
//!
//! A [`Sample`] is a storage format: `i8`, `i16`, [`I24`], `i32`, `f32` or
//! `f64`. A [`Float`] is a `Sample` that arithmetic runs in (`f32` or `f64`),
//! with its math in `libm`. The two never merge: a format says what a buffer
//! holds, a float says what a processor computes in.
//!
//! The views borrow a slice and allocate nothing; each is generic over the
//! format, defaulting to `f32`:
//!
//! - [`Mono`] / [`MonoMut`]: one channel;
//! - [`Interleaved`] / [`InterleavedMut`]: whole frames in one slice, carrying
//!   their [`ChannelCount`];
//! - [`Planes`] / [`PlanesMut`]: one equal-length slice per channel, and
//!   [`StereoPlanes`], exactly two;
//! - [`Block`]: one block's frame count with its input and output planes.
//!
//! [`PlanesBuf`] and [`InterleavedBuf`] are the owned counterparts of [`Planes`] and
//! [`Interleaved`]: they hand those views out and take frames in. [`AudioBuf`] is a
//! [`PlanesBuf`] with the [`SignalSpec`] that says what its channels are and what rate they run
//! at.
//!
//! Construction checks once and returns a [`BufferError`] for a zero width, a
//! length that is not whole frames or a ragged plane; nothing truncates. Every
//! count is [`Samples`](tutti_units::Samples), in frames.
//!
//! [`Read`], [`Seek`] and [`Write`] are frame streams, named after `std::io`'s: a stream read
//! into, or written from, an interleaved view of the implementor's format, on a clock of its own.
//! [`copy`] moves one into the other.
//!
//! A destination view converts from a source view: [`InterleavedMut::convert_from`]
//! and [`MonoMut::convert_from`] change format,
//! [`InterleavedMut::interleave_from`] and [`PlanesMut::deinterleave_from`] change layout and
//! format in one pass, and each returns the [`ClippedSamples`](tutti_units::ClippedSamples) it made; a mismatch is an error, never a
//! short copy.
#![cfg_attr(docsrs, feature(doc_cfg))]
#![cfg_attr(not(any(test, feature = "std")), no_std)]
#![forbid(unsafe_code)]

extern crate alloc;

mod ambisonic;
mod atomic;
mod audio_buf;
mod block;
mod bounds;
mod channel_map;
#[cfg(test)]
mod contract;
mod error;
mod float;
mod interleaved;
mod interleaved_buf;
mod io;
mod layout;
mod mono;
mod planes;
mod planes_buf;
mod sample;
mod signal_spec;
mod sound_system;
mod speaker;

pub use ambisonic::{
    AmbisonicFormat, AmbisonicNormalization, AmbisonicOrder, AmbisonicOrdering,
    TryFromAmbisonicOrderError,
};
pub use atomic::{AtomicFloatSample, AtomicSample, AtomicSamples};
pub use audio_buf::{AnyAudioBuf, AudioBuf, TryFromAnyAudioBufError};
pub use block::{Block, BlockByWidth, MaxBlock, TryFromMaxBlockError};
pub use channel_map::{ChannelMap, Origin};
pub use error::{BlockSide, BufferError};
pub use float::{Float, FloatWidth, IntoFloat, TryFromFloatWidthError};
pub use interleaved::{FrameIter, FrameIterMut, Interleaved, InterleavedMut};
pub use interleaved_buf::InterleavedBuf;
pub use io::{CopyError, Read, Seek, Write, WriteError, WriteErrorKind, copy};
pub use layout::{
    ChannelCount, ChannelIndex, MAX_CHANNELS, TryFromChannelCountError, TryFromChannelIndexError,
};
pub use mono::{Mono, MonoMut};
pub use planes::{PlaneIter, PlaneIterMut, Planes, PlanesMut, StereoPlanes};
pub use planes_buf::PlanesBuf;
pub use sample::{I24, Sample, SampleFormat, TryFromI24Error};
pub use signal_spec::SignalSpec;
pub use sound_system::SoundSystem;
pub use speaker::{Speaker, SpeakerArrangement, SpeakerArrangementError};
// `Float` requires `bytemuck::Pod`, so a user's float type names it.
pub use bytemuck::Pod;
