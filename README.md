# tutti-buffers

[![CI](https://github.com/tutti-audio/tutti-buffers/actions/workflows/ci.yml/badge.svg)](https://github.com/tutti-audio/tutti-buffers/actions/workflows/ci.yml)
[![license](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue.svg)](#license)
[![rust 1.88+](https://img.shields.io/badge/rust-1.88%2B-orange.svg)](Cargo.toml)

Audio as it sits in memory: the sample formats a file, a device or a plugin port holds, what its channels are, and borrowed views and owned buffers over interleaved and planar runs of it, a mono run being a one-channel view.

A view carries its own channel count and counts in frames, so a buffer cannot be read at the wrong stride. Planar audio is one block with a stride, owned by a `PlanesBuf` and viewed as `Planes`; an `AudioBuf` adds the `SignalSpec` (channel map and sample rate). Converting between formats is `convert` over two slices, and between layouts is `Planes::interleave_into` and `PlanesMut::deinterleave_from` over a plane block and a slice, and every conversion follows one written rule: integer formats scale to and from the `[-1, 1)` float range, a float written to an integer rounds half to even and clips, and a mismatch is an error, never a short copy. The channel family lives here too: how many channels a buffer has (`ChannelCount`), what each one is (`ChannelMap`: speakers, ambisonic or discrete, with the standard `SoundSystem`s), and the largest block a processor is asked to render (`MaxBlock`).

It depends on [`tutti-units`](https://github.com/tutti-audio/tutti-units) (frame counts and sample rates) and a few small crates (`libm`, `thiserror`, `bytemuck`, and `serde` if you ask for it). It is `no_std` with `alloc`, so you can use it wherever you move audio between formats.

## Example

```rust
use tutti_buffers::{ChannelCount, PlanesMut, convert};

let pcm = [16384i16, -16384, 8192, 0]; // two stereo frames
let mut audio = [0.0f32; 4];
convert(&pcm, &mut audio)?;
assert_eq!(audio, [0.5, -0.5, 0.25, 0.0]);

let mut planes = [0.0f32; 4]; // left plane, then right plane
PlanesMut::new(&mut planes, ChannelCount::STEREO)?.deinterleave_from(&audio)?;
assert_eq!(planes, [0.5, 0.25, -0.5, 0.0]);
# Ok::<(), tutti_buffers::BufferError>(())
```

## Features

- `serde`: `Serialize` and `Deserialize` for `I24` (refused outside the 24-bit range) and for the channel types (`ChannelCount`, `ChannelMap`, `SoundSystem`, `SignalSpec`, `MaxBlock`, the ambisonic descriptors). Off by default.

## Minimum Rust version

Rust 1.88, built and tested by the `msrv` CI job. `rust-toolchain.toml` pins a newer toolchain for development. Raising it is a minor release.

## Releasing

`tutti-buffers` depends on `tutti-units`, which is a git dependency until it is published, and crates.io refuses a crate with a git dependency. Release order: `tutti-units` (and the crates it names) first, then `tutti-buffers`.

## License

Licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or [MIT license](LICENSE-MIT) at your option.

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in this crate by you, as defined in the Apache-2.0 license, shall be dual licensed as above, without any additional terms or conditions.
