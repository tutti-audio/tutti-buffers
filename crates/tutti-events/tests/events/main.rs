//! The `tutti-events` integration tests: the checks of `Events::new` and `push`, the cuts of
//! `split_at` and `segments`, `stamped`, `place_from`, the fixed capacity of `EventBuf`, and `EventsMut` over borrowed slots with its in-place edits. The
//! binary installs `AllocDisabler`, so an allocation inside an `assert_no_alloc` closure aborts.

use assert_no_alloc::AllocDisabler;

#[global_allocator]
static ALLOC: AllocDisabler = AllocDisabler;

mod cases;
mod slots;
