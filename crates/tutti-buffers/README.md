# tutti-buffers

[![CI](https://github.com/tutti-audio/tutti-buffers/actions/workflows/ci.yml/badge.svg)](https://github.com/tutti-audio/tutti-buffers/actions/workflows/ci.yml)
[![license](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue.svg)](#license)
[![rust 1.100+](https://img.shields.io/badge/rust-1.100%2B-orange.svg)](https://github.com/tutti-audio/tutti-buffers/blob/main/rust-toolchain.toml)

Audio as it sits in memory: the sample formats a file, a device or a plugin port holds, and borrowed views over mono, interleaved and planar runs of them.

A view carries its own channel count and counts in frames, so a buffer cannot be read at the wrong stride. Converting between formats and between layouts is a function over two views, and every conversion follows one written rule: integer formats scale to and from the `[-1, 1)` float range, a float written to an integer rounds half to even and clips, and a mismatch is an error, never a short copy. The channel family lives here too: how many channels a buffer has (`ChannelLayout`), which speaker each one feeds (`ChannelTopology`, with the standard `Bed` layouts), how to remix one into another (`Fold`), and the largest block a processor is asked to render (`MaxBlock`).

It depends on [`tutti-units`](https://github.com/tutti-audio/tutti-units) (frame counts and sample rates) and a few small crates (`libm`, `thiserror`, `bytemuck`, and `serde` if you ask for it). It is `no_std` with `alloc`, so you can use it wherever you move audio between formats.

## Example

```rust
use tutti_buffers::{convert, deinterleave, Interleaved, InterleavedMut, PlanesMut};
use tutti_buffers::ChannelLayout;

let pcm = [16384i16, -16384, 8192, 0]; // two stereo frames
let mut audio = [0.0f32; 4];
convert(
    Interleaved::new(&pcm, ChannelLayout::STEREO)?,
    InterleavedMut::new(&mut audio, ChannelLayout::STEREO)?,
)?;
assert_eq!(audio, [0.5, -0.5, 0.25, 0.0]);

let (mut l, mut r) = ([0.0f32; 2], [0.0f32; 2]);
let mut planes = [&mut l[..], &mut r[..]];
deinterleave(
    Interleaved::new(&audio, ChannelLayout::STEREO)?,
    PlanesMut::new(&mut planes)?,
)?;
assert_eq!((l, r), ([0.5, 0.25], [-0.5, 0.0]));
# Ok::<(), tutti_buffers::BufferError>(())
```

## Features

- `serde`: `Serialize` and `Deserialize` for `I24` (refused outside the 24-bit range) and for the channel types (`ChannelLayout`, `ChannelSet`, `ChannelTopology`, `Bed`, `MaxBlock`, the ambisonic descriptors). Off by default.
- `std`: `Read` and `Seek` for `std::io::Cursor<Wave<S>>`, which is `std`'s type. Off by default; the crate is `no_std` without it.

## Releasing

`tutti-buffers` depends on `tutti-units`, which is a git dependency until it is published, and crates.io refuses a crate with a git dependency. Release order: `tutti-units` (and the crates it names) first, then `tutti-buffers`.

## License

Licensed under either of [Apache License, Version 2.0](https://github.com/tutti-audio/tutti-buffers/blob/main/LICENSE-APACHE) or [MIT license](https://github.com/tutti-audio/tutti-buffers/blob/main/LICENSE-MIT) at your option.

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in this crate by you, as defined in the Apache-2.0 license, shall be dual licensed as above, without any additional terms or conditions.
