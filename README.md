# tutti-buffers

[![CI](https://github.com/tutti-audio/tutti-buffers/actions/workflows/ci.yml/badge.svg)](https://github.com/tutti-audio/tutti-buffers/actions/workflows/ci.yml)
[![license](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue.svg)](#license)
[![rust 1.100+](https://img.shields.io/badge/rust-1.100%2B-orange.svg)](Cargo.toml)

Views of audio data in memory, in time and in frequency, and of the timed events beside it. The crates are `no_std` (with `alloc`), have no `unsafe`, and depend on [`tutti-units`](https://github.com/tutti-audio/tutti-units) for their units.

## Crates

| Crate | What it is |
|---|---|
| [`tutti-buffers`](crates/tutti-buffers) | The time domain: sample formats, channel layouts, and borrowed and owned buffers for interleaved and planar audio, with spec'd conversions between formats and layouts. |
| [`tutti-spectrum`](crates/tutti-spectrum) | The frequency domain: one frame of a spectrogram, a frames by columns grid, and the column axis (frequency bin, pitch class, coefficient, band) as part of the type; the magnitude and phase of a bin. |
| [`tutti-events`](crates/tutti-events) | Timed events in a block: a sorted read view, a write view over fixed capacity that refuses instead of growing, and an owned buffer, generic over the payload; the same shapes as the audio views, and the bridge between a block's offsets and absolute frames. |

## What belongs here

This repository holds the views of audio data and their shapes: sample formats, channel layouts, borrowed and owned buffers, the grids and axes of a spectrum, and the timed events of a block, each with its own checks and conversions (how many channels a buffer has, how a sample converts between formats, which column of a spectrogram is a pitch class, the magnitude of a bin). A check that is a fact about a view, such as a block's shape or a grid's width, belongs here.

It holds no algorithm over the views. A filter, a transform, a resampler or a detector goes to [tutti-dsp](https://github.com/tutti-audio/tutti-dsp), which takes the views from here; a policy an algorithm chooses (a sidechain with no key connected passes) stays in that algorithm's crate. Quantities and their units are [tutti-units](https://github.com/tutti-audio/tutti-units)', and real-time primitives are [tutti-rt](https://github.com/tutti-audio/tutti-rt)'s.

In the stack, the crates here depend only on tutti-units, and tutti-dsp is built on them.

## Minimum Rust version

Rust 1.100, the toolchain `rust-toolchain.toml` pins. Raising it is a minor release.

## License

Licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or [MIT license](LICENSE-MIT) at your option.

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in these crates by you, as defined in the Apache-2.0 license, shall be dual licensed as above, without any additional terms or conditions.
