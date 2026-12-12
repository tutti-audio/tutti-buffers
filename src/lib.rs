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
//!   their [`ChannelLayout`];
//! - [`Planes`] / [`PlanesMut`]: one equal-length slice per channel, and
//!   [`StereoPlanes`], exactly two;
//! - [`InputOutput`]: one block's frame count with its input and output planes.
//!
//! [`Wave`] is the owned counterpart: a resident planar buffer of one format that
//! hands those views out and takes frames in.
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
//! format in one pass, and each returns the [`Clips`] it made; a mismatch is an error, never a
//! short copy.
//! [`Fold`] turns one channel topology into another, built once, ahead of the
//! real-time callback that applies it.
#![cfg_attr(docsrs, feature(doc_cfg))]
#![cfg_attr(not(any(test, feature = "std")), no_std)]
#![forbid(unsafe_code)]

extern crate alloc;

mod ambisonic;
mod atomic;
mod block;
mod bounds;
#[cfg(test)]
mod contract;
mod error;
mod float;
mod fold;
mod interleaved;
mod io;
mod layout;
mod mono;
mod planes;
mod sample;
mod speakers;
mod wave;

pub use ambisonic::{
    AmbisonicFormat, AmbisonicNormalization, AmbisonicOrder, AmbisonicOrdering,
    TryFromAmbisonicOrderError,
};
pub use atomic::{AtomicFloatSample, AtomicSample, AtomicSamples};
pub use block::{BlockMut, InputOutput, MaxBlock, TryFromMaxBlockError};
pub use error::{BlockSide, BufferError};
pub use float::{ByWidth, Float, FloatWidth, OverFloat, ReadsAs, TryFromFloatWidthError};
pub use fold::{Fold, FoldEnd, FoldError, FoldLevel, FoldLevels, FoldSpec};
pub use interleaved::{Frames, FramesMut, Interleaved, InterleavedMut};
pub use io::{CopyError, Read, Seek, Write, WriteError, WriteErrorKind, copy};
pub use layout::{
    ChannelIndex, ChannelLayout, MAX_CHANNELS, TryFromChannelIndexError, TryFromChannelLayoutError,
};
pub use mono::{Mono, MonoMut};
pub use planes::{PlaneIter, PlaneIterMut, Planes, PlanesMut, StereoPlanes};
pub use sample::{Clips, I24, Sample, SampleFormat, TryFromI24Error};
pub use speakers::{Bed, ChannelSet, ChannelTopology, Placement, Speaker, Speakers, TopologyError};
pub use wave::{AnyWave, TryFromAnyWaveError, Wave};
// `Float` requires `bytemuck::Pod`, so a user's float type names it.
pub use bytemuck::Pod;
