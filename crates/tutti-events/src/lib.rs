//! Notes and other events, each at its exact place inside a block of audio.
//!
//! Audio is processed a short piece at a time, called a *block*. A note rarely starts exactly on a
//! block's first frame, so each event carries its *offset*: how many frames into the block it takes
//! effect. A *frame* is one instant of audio; at 48 kHz there are 48 000 in a second.
//!
//! The event itself can be any type `T`: a MIDI message, a volume change, a note number.
//!
//! # Quick start
//!
//! Put two events into a block of 64 frames. The buffer's room is set once, here for four events:
//!
//! ```
//! use tutti_events::{EventBuf, Timed};
//! use tutti_events::tutti_units::Samples;
//!
//! let block = Samples::new(64);
//! let mut buf = EventBuf::with_capacity(4);
//! let mut out = buf.events_mut(block);
//! out.push(Timed::new(Samples::new(0), 'a'))?;
//! out.push(Timed::new(Samples::new(32), 'b'))?;
//! # assert_eq!(buf.len(), 2);
//! # Ok::<(), tutti_events::PushError<char>>(())
//! ```
//!
//! Then read them back, in time order:
//!
//! ```
//! # use tutti_events::{EventBuf, Timed};
//! # use tutti_units::Samples;
//! # let block = Samples::new(64);
//! # let mut buf = EventBuf::with_capacity(4);
//! # buf.events_mut(block).push(Timed::new(Samples::new(0), 'a'))?;
//! # buf.events_mut(block).push(Timed::new(Samples::new(32), 'b'))?;
//! let offsets: Vec<usize> = buf.events(block).iter().map(|e| e.offset.get()).collect();
//! assert_eq!(offsets, [0, 32]);
//! # Ok::<(), tutti_events::PushError<char>>(())
//! ```
//!
//! # Which type should you use?
//!
//! - [`EventBuf`] owns events. Start here.
//! - [`Events`] reads a block's events.
//! - [`EventsMut`] writes them, into an `EventBuf` or into slots that you own.
//!
//! They are to events what the views of `tutti-buffers` are to audio.
//!
//! # Making each event take effect on time
//!
//! Render the block in pieces, stopping at every event. Here a queue holds events at *absolute*
//! frames, counted from the start of playback, and the block starts at frame 1000:
//!
//! ```
//! use tutti_events::{EventBuf, Timed};
//! use tutti_units::{Frame, Samples};
//!
//! let queue = [(Frame::new(1002), 'a'), (Frame::new(1005), 'b'), (Frame::new(2000), 'c')];
//! let mut queue = queue.into_iter().peekable();
//! let mut buf = EventBuf::with_capacity(4);
//! let block = Samples::new(8);
//!
//! let placement = buf.events_mut(block).place_from(Frame::new(1000), &mut queue);
//! assert_eq!(placement.placed, 2);
//!
//! let mut applied = Vec::new();
//! for (range, here) in buf.events(block).segments() {
//!     // Apply the events that start the piece, then render `range` of the block.
//!     applied.extend(here.iter().map(|e| (range.start, *e.value)));
//! }
//! assert_eq!(applied, [(2, 'a'), (5, 'b')]);
//! assert_eq!(queue.next(), Some((Frame::new(2000), 'c'))); // for a later block
//! ```
//!
//! # Order
//!
//! Events are always *sorted*: offsets never go down. Events at the same offset keep the order in
//! which they were written.
//!
//! # Real-time use
//!
//! The *audio thread* produces the sound, and it must not stop to allocate memory or wait. Only
//! [`EventBuf::with_capacity`] and cloning a buffer allocate. A full buffer refuses the event
//! instead of growing.
//!
//! # Re-exports
//!
//! [`tutti_units`] is re-exported for the [`Samples`](tutti_units::Samples) and
//! [`Frame`](tutti_units::Frame) that time an event. [`bytemuck`] is re-exported for its
//! `Zeroable`, which [`Timed`] has if its payload does.
//!
//! # Crate features
//!
//! - `serde` (off by default): `Serialize` and `Deserialize` for [`Timed`], if its payload has
//!   them.
//!
//! The crate is `no_std` (with `alloc`) and has no `unsafe` code.
#![cfg_attr(not(test), no_std)]
#![forbid(unsafe_code)]

extern crate alloc;

mod event_buf;
mod events;
mod events_mut;

pub use event_buf::EventBuf;
pub use events::{EventIter, Events, EventsError, Segments, Stamped, Timed};
pub use events_mut::{EventsMut, Placement, PushError};

// The crates whose types and traits appear in the signatures above.
/// Its `Zeroable` is the trait a [`Timed`] has if its payload does.
pub use bytemuck;
/// The `Samples` and `Frame` that time an event.
pub use tutti_units;

// The README's examples are compiled as tests.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct ReadmeDoctests;
