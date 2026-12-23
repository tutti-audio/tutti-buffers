//! The `tutti-buffers` integration tests: the sample conversions, `I24`, the
//! views and the layout conversions, each pinned to the spec's
//! figures. The binary installs `AllocDisabler`, so an allocation inside an
//! `assert_no_alloc` closure aborts.

use assert_no_alloc::AllocDisabler;

#[global_allocator]
static ALLOC: AllocDisabler = AllocDisabler;

#[cfg(feature = "audioadapter")]
mod audioadapter;
mod convert;
mod float;
mod i24;
#[cfg(feature = "serde")]
mod i24_serde;
mod interleaved;
mod into_float;
mod no_alloc;
mod planes;
mod sample_bytes;
mod sample_conversion;
mod sample_format;
mod views;
