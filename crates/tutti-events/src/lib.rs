#![doc = include_str!("../README.md")]
//!
//! # Terms
//!
//! - A *block* is the group of frames a processor handles in one call; its length is a
//!   [`Samples`](tutti_units::Samples) count of frames.
//! - An *offset* is a position inside a block, counted in frames from its first frame.
//! - A *frame* as a position ([`Frame`](tutti_units::Frame)) is absolute: the count of frames
//!   since the start of the render clock. [`Events::stamped`] and [`EventsMut::place_from`]
//!   convert between the two.
//! - *Sorted* means non-decreasing offsets: events at one offset keep the order they were
//!   written in.
//! - The *audio thread* is the thread that renders audio, which must not allocate or wait.
//!
//! # The three types
//!
//! They match the audio views of `tutti-buffers` one for one, and know nothing of what `T` is:
//!
//! - [`Events`] reads a block's events (sorted, all inside the block, checked by
//!   [`Events::new`]). [`Events::split_at`] cuts it in two, [`Events::segments`] cuts the block at
//!   each event offset, and [`Events::stamped`] gives each event its absolute frame.
//! - [`EventsMut`] writes events into slots: the first `len` hold the stored events, and the
//!   count lives with whoever owns the slots. An [`EventBuf`] is one owner; a range of an arena
//!   shared by many values, with its count beside it, is another ([`EventsMut::new`]).
//!   [`EventsMut::push`] refuses an event past the block, out of order or past the capacity, and
//!   hands it back in a [`PushError`]. [`EventsMut::place_from`] fills a block from a queue of
//!   events at absolute frames and says what it did in a [`Placement`].
//!   [`EventsMut::values_mut`] and [`EventsMut::retain`] edit the stored events in place, in the
//!   two ways that keep them sorted.
//! - [`EventBuf`] owns slots and their count. Its capacity is fixed by
//!   [`EventBuf::with_capacity`], which fills the slots with `T::default()`, and it never grows;
//!   `with_capacity` and `clone` allocate and no other call does.
//!
//! # Rendering in segments
//!
//! ```
//! use tutti_events::{EventBuf, Timed};
//! use tutti_units::{Frame, Samples};
//!
//! // Events queued at absolute frames; the block starts at frame 1000 and has 8 frames.
//! let queue = [(Frame::new(1002), 'a'), (Frame::new(1005), 'b'), (Frame::new(2000), 'c')];
//! let mut queue = queue.into_iter().peekable();
//! let mut buf = EventBuf::with_capacity(4);
//! let frames = Samples::new(8);
//! let placement = buf.events_mut(frames).place_from(Frame::new(1000), &mut queue);
//! assert_eq!(placement.placed, 2);
//!
//! let mut applied = Vec::new();
//! for (range, here) in buf.events(frames).segments() {
//!     // Apply the events that start the segment, then render `range` of the block.
//!     applied.extend(here.iter().map(|e| (range.start, *e.value)));
//! }
//! assert_eq!(applied, [(2, 'a'), (5, 'b')]);
//! assert_eq!(queue.next(), Some((Frame::new(2000), 'c'))); // for a later block
//! ```
//!
//! # Features
//!
//! - `serde`: `Serialize` and `Deserialize` for [`Timed`], when its payload has them.
#![cfg_attr(not(test), no_std)]
#![forbid(unsafe_code)]

extern crate alloc;

mod event_buf;
mod events;
mod events_mut;

pub use event_buf::EventBuf;
pub use events::{EventIter, Events, EventsError, Segments, Stamped, Timed};
pub use events_mut::{EventsMut, Placement, PushError};
