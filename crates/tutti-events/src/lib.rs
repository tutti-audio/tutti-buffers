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
//!
//! # The family
//!
//! The three types match the audio views of `tutti-buffers` one for one, and know nothing of
//! what `T` is:
//!
//! - [`Events`] reads a block's events (sorted, all inside the block, checked once by
//!   [`Events::new`]). [`Events::split_at`] cuts it in two, [`Events::runs`] cuts the block at
//!   each event offset, and [`Events::stamped`] gives each event its absolute frame.
//! - [`EventsMut`] writes events into fixed room. [`EventsMut::push`] refuses an event past the
//!   block, out of order or past the room, and hands it back in a [`PushError`].
//!   [`EventsMut::place_from`] fills a block from a queue of events at absolute frames and says
//!   what it did in a [`Placement`].
//! - [`EventBuf`] owns that room. Its capacity is fixed by [`EventBuf::with_capacity`], the only
//!   call that allocates.
#![cfg_attr(docsrs, feature(doc_cfg))]
#![cfg_attr(not(test), no_std)]
#![forbid(unsafe_code)]

extern crate alloc;

mod event_buf;
mod events;
mod events_mut;

pub use event_buf::EventBuf;
pub use events::{EventIter, EventOrderError, Events, Runs, Stamped, Timed};
pub use events_mut::{EventsMut, Placement, PushError};
