# tutti-buffers

[![CI](https://github.com/tutti-audio/tutti-buffers/actions/workflows/ci.yml/badge.svg)](https://github.com/tutti-audio/tutti-buffers/actions/workflows/ci.yml)
[![license](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue.svg)](#license)
[![rust 1.100+](https://img.shields.io/badge/rust-1.100%2B-orange.svg)](../../Cargo.toml)

Types for audio held in memory: sample formats, channel layouts, and borrowed and owned buffers for interleaved and planar audio, with conversions between them.

A view carries its own channel count and counts in frames, so a buffer cannot be read at the wrong stride. Planar audio is one block with a stride, owned by a `PlanesBuf` and viewed as `Planes`; an `AudioBuf` adds the `SignalSpec` (channel map and sample rate). Converting between formats is `convert` over two slices, and between layouts is `Planes::interleave_into` and `PlanesMut::deinterleave_from` over a plane block and a slice, and every conversion follows one written rule: integer formats scale to and from the `[-1, 1)` float range, and a float written to an integer rounds half to even and clips. `convert`, `interleave_into` and `deinterleave_from` return an error if the two lengths differ; they never copy part of the data. The same shapes exist for events: `Events`, `EventsMut` and `EventBuf` hold a block's timed values of any type `T`, sorted by offset and inside the block, with a capacity fixed at creation so a push on the audio thread never allocates. The channel family lives here too: how many channels a buffer has (`ChannelCount`), what each one is (`ChannelMap`: speakers, ambisonic or discrete, with the standard `SoundSystem`s), and the largest block a processor is asked to render (`MaxBlock`).

It depends on [`tutti-units`](https://github.com/tutti-audio/tutti-units) (frame counts and sample rates) and a few small crates (`libm`, `thiserror`, `bytemuck`, and `serde` if you ask for it). This crate is `no_std` and needs only `alloc`.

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
- `audioadapter`: [`audioadapter`](https://docs.rs/audioadapter) 5.0's `Adapter` for `Planes` and `Interleaved` and `AdapterMut` for `PlanesMut` and `InterleavedMut`, for every `Sample` format, so a view goes straight to a crate that takes `&dyn Adapter<S>` (`rubato`'s resamplers take `&Planes` in and `&mut PlanesMut` out). `audioadapter` is `no_std`, so the feature needs no `std`; it is the one place the crate allows `unsafe`, for the `unsafe impl` the traits require (no `unsafe` block). Off by default.

## Minimum Rust version

Requires Rust 1.100 or later. The minimum is raised only in a minor release.

## License

Licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or [MIT license](LICENSE-MIT) at your option.

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in this crate by you, as defined in the Apache-2.0 license, shall be dual licensed as above, without any additional terms or conditions.
