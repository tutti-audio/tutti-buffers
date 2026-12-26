# tutti-buffers

[![CI](https://github.com/tutti-audio/tutti-buffers/actions/workflows/ci.yml/badge.svg)](https://github.com/tutti-audio/tutti-buffers/actions/workflows/ci.yml)
[![license](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue.svg)](#license)
[![rust 1.100+](https://img.shields.io/badge/rust-1.100%2B-orange.svg)](Cargo.toml)

Hold audio in memory, with the events and analysis results that go with it, for Rust programs.

- Read a block of sound as channels and frames, without copying it.
- Convert between number types, and between the two orders channels are stored in.
- Place notes at the exact moment they should sound.
- Keep tables of which frequencies are in a sound.

## Example

```toml
[dependencies]
tutti-buffers = { git = "https://github.com/tutti-audio/tutti-buffers" }
```

Turn 16-bit audio into floats:

```rust
use tutti_buffers::convert;

fn main() -> Result<(), tutti_buffers::BufferError> {
    let pcm = [16384i16, -16384];
    let mut audio = [0.0f32; 2];
    convert(&pcm, &mut audio)?;
    assert_eq!(audio, [0.5, -0.5]);
    Ok(())
}
```

## The crates

| Looking for | Use |
|---|---|
| Sample types, channel and speaker layouts, borrowed and owned audio buffers | [`tutti-buffers`](crates/tutti-buffers) |
| Notes and other events, each at its place in a block of audio | [`tutti-events`](crates/tutti-events) |
| Spectrograms and other tables of analysis results | [`tutti-spectrum`](crates/tutti-spectrum) |

## More

`cargo doc --open` shows every type. The crates are `no_std` (with `alloc`) and need Rust 1.100 or later; that minimum is raised only in a minor release.

To work on these crates, see [CONTRIBUTING.md](CONTRIBUTING.md).

## License

Licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or [MIT license](LICENSE-MIT) at your option.

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in these crates by you, as defined in the Apache-2.0 license, shall be dual licensed as above, without any additional terms or conditions.
