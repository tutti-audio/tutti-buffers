# tutti-events

[![license](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue.svg)](#license)
[![rust 1.100+](https://img.shields.io/badge/rust-1.100%2B-orange.svg)](../../Cargo.toml)

Timed events in a block of audio, in the same shapes as the audio views of [`tutti-buffers`](../tutti-buffers). A `Timed<T>` is a payload of any type `T` and the offset into the block at which it takes effect; the crate knows nothing of what `T` is (a MIDI message, a parameter change, a note).

- `Events` reads a block's events: sorted by offset and all inside the block, checked once when it is made, and allocating nothing. `split_at` cuts it in two, `runs` cuts the block at each event offset, and `stamped` gives each event its absolute `Frame`.
- `EventsMut` writes events into fixed room: a push that is past the block, out of order or past the room is refused and hands the event back. `place_from` fills a block from a queue of events at absolute frames.
- `EventBuf` owns that room. Its capacity is fixed when it is made, so a push on the audio thread never allocates.

```rust
use tutti_events::{EventBuf, Timed};
use tutti_units::Samples;

let mut buf = EventBuf::with_capacity(4);
let mut out = buf.events_mut(Samples::new(64));
out.push(Timed { offset: Samples::new(0), value: 'a' }).unwrap();
out.push(Timed { offset: Samples::new(32), value: 'b' }).unwrap();
let offsets: Vec<usize> = buf.events(Samples::new(64)).iter().map(|e| e.offset.get()).collect();
assert_eq!(offsets, [0, 32]);
```

The crate is `no_std` (with `alloc` for the owned buffer), has no `unsafe`, builds for `wasm32-unknown-unknown`, and depends only on [`tutti-units`](https://github.com/tutti-audio/tutti-units), a git dependency pinned by revision until it is on crates.io.

## Minimum Rust version

Requires Rust 1.100 or later. The minimum is raised only in a minor release.

## License

Licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or [MIT license](LICENSE-MIT) at your option.

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in this crate by you, as defined in the Apache-2.0 license, shall be dual licensed as above, without any additional terms or conditions.
