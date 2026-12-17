#![doc = include_str!("../README.md")]
//!
//! # Terms
//!
//! - A *sample* is one value of one channel at one instant.
//! - A *frame* is one sample from every channel at one instant: a stereo frame is two samples.
//!   Lengths are counted in frames (as [`Samples`](tutti_units::Samples)) unless a method says
//!   it counts samples.
//! - *Interleaved* audio stores frame after frame in one slice (`L R L R ...`). *Planar* audio
//!   stores one run per channel, one after the other (`L L ... R R ...`); one such run is a
//!   *plane*.
//! - The *width* of a view is its number of channels, a [`ChannelCount`]. A width of no
//!   channels holds no samples and no frames.
//! - A *bus* is a group of channels that move together, such as a plugin's main output. A *bed*
//!   is a fixed speaker configuration such as 5.1 (see [`SoundSystem`]).
//! - A *block* is the group of frames a processor handles in one call ([`Block`], [`MaxBlock`]).
//!   Where the docs say "block of memory", they mean one contiguous slice.
//!
//! # From the bottom up
//!
//! - **Sample formats.** A [`Sample`] is the type one audio value is stored as: `i8`, `i16`,
//!   [`I24`], `i32`, the offset-binary `u8`, `u16` and `u32`, `f32` or `f64`. A [`Float`] is a
//!   `Sample` that arithmetic runs in (`f32` or `f64`), with its math in `libm`. The two never
//!   merge: a format says what a buffer holds, a float says what a processor computes in.
//!   [`AtomicSamples`] is a run of samples that another thread may read while you write.
//! - **Channels.** A [`ChannelCount`] says how many channels there are ([`ChannelIndex`] names
//!   one). A [`ChannelMap`] says what they carry: one speaker position per channel
//!   ([`SpeakerArrangement`], built from [`Speaker`]s; [`SoundSystem`] names the standard ones
//!   such as 5.1), an ambisonic encoding ([`AmbisonicFormat`]), or numbered channels with no
//!   meaning attached ([`ChannelMap::Discrete`]). A [`SignalSpec`] is a map plus a sample rate.
//!   An [`Origin`] records whether a map was stated by a file or device or guessed from a count
//!   alone.
//! - **Views** borrow a slice and allocate nothing; each is generic over the sample format and
//!   defaults to `f32`: [`Interleaved`] / [`InterleavedMut`] (whole frames in one slice),
//!   [`Planes`] / [`PlanesMut`] (one plane per channel in one slice, a stride apart). One
//!   channel of a planar view is a plain slice, and a mono buffer is a one-channel view
//!   (`mono(&[S])` on each of the four). A [`Block`] is the input and output planes for one
//!   block.
//! - **Owned buffers** own the samples that views borrow: [`InterleavedBuf`] owns what
//!   [`Interleaved`] borrows, [`PlanesBuf`] what [`Planes`] borrows, and an [`AudioBuf`] is a
//!   `PlanesBuf` with a [`SignalSpec`]. [`AnyAudioBuf`] holds an `AudioBuf` of whichever
//!   format is known only at run time.
//! - **Events.** A [`Timed`] is a payload `T` and the [`Samples`](tutti_units::Samples) offset
//!   into a block at which it takes effect. The event family matches the audio views one for
//!   one and knows nothing of what `T` is: [`Events`] reads a block's events (sorted by offset,
//!   all inside the block, checked once), [`EventsMut`] writes them into fixed room, and an
//!   [`EventBuf`] owns that room. [`Events::runs`] cuts the block at the event offsets, and
//!   [`EventsMut::place_from`] fills a block from a queue of events at absolute frames.
//! - **Conversion.** [`convert`] changes the sample format of one slice into another of the
//!   same length. [`Planes::interleave_into`] and [`PlanesMut::deinterleave_from`] change
//!   layout and format together between planes and an interleaved slice. Each returns how many
//!   values were clipped to fit the target format ([`ClippedSamples`](tutti_units::ClippedSamples)).
//!
//! Constructors check their input and return a [`BufferError`] if it is not whole frames, if
//! the planes do not fit the block of memory, or if the stride is shorter than a plane. They
//! never shorten or pad the data to make it fit, and no method re-checks afterwards. Frame
//! positions and ranges are `usize` (`slice(1..3)`, `frame(2)`); a view's
//! [`frames`](Interleaved::frames) is [`Samples`](tutti_units::Samples).
//!
//! ```
//! use tutti_buffers::{ChannelCount, Interleaved};
//!
//! let device = [0.1f32, 0.2, 0.3, 0.4]; // two stereo frames: L R L R
//! let view = Interleaved::new(&device, ChannelCount::STEREO)?;
//! assert_eq!(view.frames().get(), 2);
//! assert_eq!(view.frame(1), &[0.3, 0.4]);
//! # Ok::<(), tutti_buffers::BufferError>(())
//! ```
#![cfg_attr(docsrs, feature(doc_cfg))]
#![cfg_attr(not(test), no_std)]
// The `audioadapter` feature's traits are `unsafe` to implement; its module alone allows that.
#![cfg_attr(not(feature = "audioadapter"), forbid(unsafe_code))]
#![cfg_attr(feature = "audioadapter", deny(unsafe_code))]

extern crate alloc;

// Sample formats.
mod atomic;
#[cfg(feature = "audioadapter")]
mod audioadapter;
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
// Events.
mod event_buf;
mod events;
mod events_mut;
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
pub use ambisonic::{AmbisonicFormat, AmbisonicNormalization, AmbisonicOrder, AmbisonicOrdering};
pub use channel_count::{ChannelCount, ChannelIndex, MAX_CHANNELS, TryFromChannelCountError};
pub use channel_map::{ChannelMap, Origin};
pub use signal_spec::SignalSpec;
pub use sound_system::SoundSystem;
pub use speaker::{Speaker, SpeakerArrangement, SpeakerArrangementError};
// Views.
pub use block::{Block, BlockByWidth, BlockMismatch, MaxBlock, TryFromMaxBlockError};
pub use interleaved::{Interleaved, InterleavedMut};
pub use planes::{PlaneIter, PlaneIterMut, Planes, PlanesMut};
// Owned buffers.
pub use audio_buf::{AnyAudioBuf, AudioBuf, TryFromAnyAudioBufError};
pub use interleaved_buf::InterleavedBuf;
pub use planes_buf::PlanesBuf;
// Events.
pub use event_buf::EventBuf;
pub use events::{EventIter, EventOrderError, Events, Runs, Stamped, Timed};
pub use events_mut::{EventsMut, Placement, PushError};
// Operations.
pub use error::BufferError;
// `Float` requires `bytemuck::Pod`, so a user's float type names it.
pub use bytemuck::Pod;
