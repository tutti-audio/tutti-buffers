//! Test helpers shared by this repository's crates, as a dev-dependency only.
//!
//! [`range_contract`] checks that a range-checked type keeps the contract every one of them
//! states: `new` is a checked constructor, `get`, `TryFrom` and `Into` agree with it, and the
//! serde form is the bare raw. [`round_trip`] pins a value's JSON spelling, and [`noise()`] is a
//! seeded stimulus.
#![forbid(unsafe_code)]

pub mod noise;
pub mod range_contract;
pub mod round_trip;

pub use noise::noise;
pub use range_contract::{RangeContract, check_range_contract};
pub use round_trip::check_round_trip;
