# tutti-events

[![license](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue.svg)](#license)
[![rust 1.100+](https://img.shields.io/badge/rust-1.100%2B-orange.svg)](https://github.com/tutti-audio/tutti-buffers/blob/main/Cargo.toml)

Make notes and other events happen at exactly the right moment in a stream of audio.

- Keep events in time order, each at its place inside a short block of audio.
- Cut a block at every event, so each takes effect on time.
- Safe in a real-time audio callback: a full buffer refuses, it never allocates.

## Example

```toml
[dependencies]
tutti-events = { git = "https://github.com/tutti-audio/tutti-buffers" }
tutti-units = { git = "https://github.com/tutti-audio/tutti-units", rev = "3c1b1b05e59207b4966eac702d26c956ed9b8d39" }
```

Keep the `rev` as written: it is the one tutti-events is built with, and with another the types do not match.

Two events in a block of 64 frames:

```rust
use tutti_events::{EventBuf, Timed};
use tutti_units::Samples;

fn main() -> Result<(), tutti_events::PushError<char>> {
    let block = Samples::new(64);
    let mut buf = EventBuf::with_capacity(4);
    let mut out = buf.events_mut(block);
    out.push(Timed::new(Samples::new(0), 'a'))?;
    out.push(Timed::new(Samples::new(32), 'b'))?;

    let offsets: Vec<usize> = buf.events(block).iter().map(|e| e.offset.get()).collect();
    assert_eq!(offsets, [0, 32]);
    Ok(())
}
```

## More

`cargo doc --open -p tutti-events` shows every type.

The crate is `no_std` (with `alloc`). The `serde` feature saves and loads events. It needs Rust 1.100 or later; that minimum is raised only in a minor release.

To work on the crate, see [CONTRIBUTING.md](https://github.com/tutti-audio/tutti-buffers/blob/main/CONTRIBUTING.md).

## License

Licensed under either of [Apache License, Version 2.0](https://github.com/tutti-audio/tutti-buffers/blob/main/crates/tutti-events/LICENSE-APACHE) or [MIT license](https://github.com/tutti-audio/tutti-buffers/blob/main/crates/tutti-events/LICENSE-MIT) at your option.

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in this crate by you, as defined in the Apache-2.0 license, shall be dual licensed as above, without any additional terms or conditions.
