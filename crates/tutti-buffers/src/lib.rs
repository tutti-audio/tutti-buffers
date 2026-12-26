//! Views of audio in memory: borrow a slice and read it as channels and frames, without copying.
//!
//! Sound in a program is a long slice of numbers. This crate records how that slice is laid out, so
//! that you cannot read two channels as one, or the left channel as the right.
//!
//! A *sample* is one number: the value of one channel at one instant. A *frame* is one sample from
//! every channel at that instant, so a stereo frame is two samples.
//!
//! # Which view should you use?
//!
//! Stereo audio can sit in memory in two orders. Here are the same three frames in both:
//!
//! ```
//! use tutti_buffers::{ChannelCount, Interleaved, Planes};
//!
//! // Interleaved: frame after frame.     L     R     L     R     L     R
//! let interleaved = Interleaved::new(&[1.0f32, -1.0, 2.0, -2.0, 3.0, -3.0], ChannelCount::STEREO)?;
//! // Planar: channel after channel.      L    L    L     R     R     R
//! let planar = Planes::new(&[1.0f32, 2.0, 3.0, -1.0, -2.0, -3.0], ChannelCount::STEREO)?;
//!
//! assert_eq!(interleaved.frame(1), [2.0, -2.0]);
//! assert_eq!(planar.plane(1), [-1.0, -2.0, -3.0]);
//! # Ok::<(), tutti_buffers::BufferError>(())
//! ```
//!
//! - Use [`Interleaved`] for what sound devices and most audio files give you.
//! - Use [`Planes`] to process audio. Each channel (a *plane*) is an ordinary slice.
//! - Use [`InterleavedMut`] or [`PlanesMut`] to write.
//! - For one channel, `mono` on any of the four wraps a plain slice.
//!
//! # Quick start
//!
//! A sound card or a file often hands you 16-bit stereo audio. First turn the integers into floats:
//!
//! ```
//! use tutti_buffers::{ChannelCount, PlanesMut, convert};
//!
//! let pcm = [16384i16, -16384, 8192, 0]; // two stereo frames
//! let mut audio = [0.0f32; 4];
//! convert(&pcm, &mut audio)?; // 16384 is half of full scale
//! assert_eq!(audio, [0.5, -0.5, 0.25, 0.0]);
//! # Ok::<(), tutti_buffers::BufferError>(())
//! ```
//!
//! Then split it into a left and a right channel:
//!
//! ```
//! # use tutti_buffers::{ChannelCount, PlanesMut};
//! # let audio = [0.5f32, -0.5, 0.25, 0.0];
//! let mut planes = [0.0f32; 4];
//! PlanesMut::new(&mut planes, ChannelCount::STEREO)?.deinterleave_from(&audio)?;
//! assert_eq!(planes, [0.5, 0.25, -0.5, 0.0]); // left, left, right, right
//! # Ok::<(), tutti_buffers::BufferError>(())
//! ```
//!
//! # The rest of the crate
//!
//! To keep audio, not just look at it:
//!
//! - [`PlanesBuf`] and [`InterleavedBuf`] own their samples, as a `Vec` does.
//! - [`AudioBuf`] also records the sample rate and what each channel is.
//! - [`AnyAudioBuf`] is for when the number type is known only at run time.
//!
//! To change the numbers:
//!
//! - [`convert`] changes the number type, such as `i16` to `f32`.
//! - [`Planes::interleave_into`] and [`PlanesMut::deinterleave_from`] change the order too.
//! - [`Sample`] lists the number types and gives the conversion rule.
//!
//! To describe channels:
//!
//! - [`ChannelCount`] says how many there are.
//! - [`ChannelMap`] says what they are, such as the speakers of 5.1.
//!
//! To write an audio processor:
//!
//! - A [`Block`] is the input and output of one call.
//! - [`MaxBlock`] is the longest block you will be given.
//! - [`Float`] is the number you compute in, `f32` or `f64`.
//!
//! # Frames or samples
//!
//! Lengths and positions count frames, unless a method says that it counts samples. The number of
//! channels in a view is its *width*.
//!
//! # Errors
//!
//! A constructor returns a [`BufferError`] if the slice does not fit the shape you ask for. It
//! never cuts or pads your data, so this fails:
//!
//! ```
//! use tutti_buffers::{ChannelCount, Interleaved};
//!
//! let three_samples = [0.0f32; 3];
//! assert!(Interleaved::new(&three_samples, ChannelCount::STEREO).is_err());
//! ```
//!
//! # Re-exports
//!
//! [`tutti_units`] is re-exported for the units in this crate's signatures, such as
//! `SampleRate` and `Samples`. [`bytemuck`] is re-exported for [`Pod`], which [`Float`] requires.
//! With the `audioadapter` feature, `audioadapter` is re-exported too.
//!
//! # Crate features
//!
//! - `serde`: `Serialize` and `Deserialize` for [`I24`] and the channel types.
//! - `audioadapter`: lets the views go to crates that use
//!   [`audioadapter`](https://docs.rs/audioadapter) 5.0, such as the `rubato` resampler.
//!
//! Both are off by default. The crate is `no_std` and needs only `alloc`.
#![cfg_attr(docsrs, feature(doc_cfg))]
#![cfg_attr(not(test), no_std)]
// The `audioadapter` feature's traits are `unsafe` to implement; its module alone allows that.
#![cfg_attr(not(feature = "audioadapter"), forbid(unsafe_code))]
#![cfg_attr(feature = "audioadapter", deny(unsafe_code))]

extern crate alloc;

// Sample formats.
#[cfg(feature = "audioadapter")]
mod adapter;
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
    AmbisonicComponent, AmbisonicFormat, AmbisonicNormalization, AmbisonicOrder, AmbisonicOrdering,
};
pub use channel_count::{ChannelCount, ChannelIndex, MAX_CHANNELS, TryFromChannelCountError};
pub use channel_map::{ChannelMap, Origin};
pub use signal_spec::SignalSpec;
pub use sound_system::SoundSystem;
pub use speaker::{Speaker, SpeakerArrangement, SpeakerArrangementError};
// Views.
pub use block::{Block, BlockByWidth, BlockMismatch, MaxBlock, StreamCounts, TryFromMaxBlockError};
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

// The crates whose types and traits appear in the signatures above.
/// Its traits, such as `Adapter`, are what the views implement.
#[cfg(feature = "audioadapter")]
#[cfg_attr(docsrs, doc(cfg(feature = "audioadapter")))]
pub use audioadapter;
/// Its `Pod` is a bound of [`Float`].
pub use bytemuck;
/// The units in this crate's signatures, such as `SampleRate` and `Samples`.
pub use tutti_units;

// The README's examples are compiled as tests.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct ReadmeDoctests;
