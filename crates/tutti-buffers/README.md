# tutti-buffers

[![CI](https://github.com/tutti-audio/tutti-buffers/actions/workflows/ci.yml/badge.svg)](https://github.com/tutti-audio/tutti-buffers/actions/workflows/ci.yml)
[![license](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue.svg)](#license)
[![rust 1.100+](https://img.shields.io/badge/rust-1.100%2B-orange.svg)](https://github.com/tutti-audio/tutti-buffers/blob/main/Cargo.toml)

Read and write audio in memory without mixing up its channels.

- Look at a slice of samples as channels and frames, without copying it.
- Convert between number types, such as 16-bit integers and floats.
- Keep recordings in buffers that know their sample rate and speakers.

## Example

```toml
[dependencies]
tutti-buffers = { git = "https://github.com/tutti-audio/tutti-buffers" }
```

Take 16-bit stereo audio, turn it into floats, and split it into its two channels:

```rust
use tutti_buffers::{ChannelCount, PlanesMut, convert};

fn main() -> Result<(), tutti_buffers::BufferError> {
    let pcm = [16384i16, -16384, 8192, 0]; // two stereo frames
    let mut audio = [0.0f32; 4];
    convert(&pcm, &mut audio)?;
    assert_eq!(audio, [0.5, -0.5, 0.25, 0.0]);

    let mut planes = [0.0f32; 4]; // the left channel, then the right
    PlanesMut::new(&mut planes, ChannelCount::STEREO)?.deinterleave_from(&audio)?;
    assert_eq!(planes, [0.5, 0.25, -0.5, 0.0]);
    Ok(())
}
```

## More

`cargo doc --open -p tutti-buffers` shows which view to use when, and every type.

The crate is `no_std` (with `alloc`). The `serde` feature saves and loads the channel types. The
`audioadapter` feature passes views to crates such as `rubato`. It needs Rust 1.100 or later; that
minimum is raised only in a minor release.

To work on the crate, see [CONTRIBUTING.md](https://github.com/tutti-audio/tutti-buffers/blob/main/CONTRIBUTING.md).

## License

Licensed under either of [Apache License, Version 2.0](https://github.com/tutti-audio/tutti-buffers/blob/main/LICENSE-APACHE) or [MIT license](https://github.com/tutti-audio/tutti-buffers/blob/main/LICENSE-MIT) at your option.

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in this crate by you, as defined in the Apache-2.0 license, shall be dual licensed as above, without any additional terms or conditions.
