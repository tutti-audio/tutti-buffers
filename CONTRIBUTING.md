# Contributing to tutti-buffers

## What belongs here

This repository holds the views of audio data and their shapes: sample formats, channel layouts,
borrowed and owned buffers, the grids and axes of a spectrum, and the timed events of a block,
each with its own checks and conversions (how many channels a buffer has, how a sample converts
between formats, which column of a spectrogram is a pitch class, the magnitude of a bin). A check
that is a fact about a view, such as a block's shape or a grid's width, belongs here.

It holds no algorithm over the views. A filter, a transform, a resampler or a detector goes to
[tutti-dsp](https://github.com/tutti-audio/tutti-dsp), which takes the views from here; a policy an
algorithm chooses (a sidechain with no key connected passes) stays in that algorithm's crate.
Quantities and their units are [tutti-units](https://github.com/tutti-audio/tutti-units)', and
real-time primitives are [tutti-rt](https://github.com/tutti-audio/tutti-rt)'s.

In the stack, the crates here depend only on tutti-units among the tutti repositories, and
tutti-dsp is built on them.

## Checks

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets --all-features --locked -- -D warnings
cargo test --workspace --all-features --locked
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --all-features --locked
cargo deny check
```

`.github/workflows/ci.yml` also builds each crate for targets with no `std` and for
`wasm32-unknown-unknown`, checks the minimal dependency versions, and checks what each package
holds. The `fft` feature of `tutti-spectrum` needs `std`.

Each README's Rust examples are compiled as tests through a `ReadmeDoctests` item in the crate's
`lib.rs`. The repository README and the `[dependencies]` blocks are not checked. A README's `rev`
of `tutti-units` must be the one in `Cargo.toml`; move them together.

## Unsafe code

The crates have no `unsafe`, with one exception: the `audioadapter` feature of `tutti-buffers`
allows it for the `unsafe impl` that the traits require. There is no `unsafe` block.

## Benchmarks

`cargo bench -p tutti-buffers --bench convert` measures float to integer conversion.
`cargo bench -p tutti-spectrum --bench magnitude` compares `magnitude` and `phase`, which use
`libm`, with `Complex::norm` and `Complex::arg`.

## Minimum Rust version

Rust 1.100, the toolchain `rust-toolchain.toml` pins. Raising it is a minor release.

## Releasing

See [RELEASING.md](RELEASING.md).
