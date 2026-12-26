# tutti-spectrum

[![license](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue.svg)](#license)
[![rust 1.100+](https://img.shields.io/badge/rust-1.100%2B-orange.svg)](https://github.com/tutti-audio/tutti-buffers/blob/main/Cargo.toml)

Keep the results of audio analysis in tables: which frequencies or notes are in a sound, moment by moment.

- Hold a spectrogram, or borrow one that you already have.
- Keep frequencies, note names and filter bands apart, so they cannot be mixed up.
- Read the strength and angle of each result of a Fourier transform.

It holds the tables; it does not compute them.

## Example

```toml
[dependencies]
tutti-spectrum = { git = "https://github.com/tutti-audio/tutti-buffers" }
```

A table of two moments and four frequencies, with one value set:

```rust
use tutti_spectrum::{Bin, ColumnCount, ColumnIndex, FrameCount, FrameIndex, Grid};

fn main() {
    let mut grid = Grid::<f32, Bin>::filled(0.0, FrameCount::new(2), ColumnCount::new(4));
    grid[(FrameIndex::new(1), ColumnIndex::new(3))] = 1.0;
    let peaks: Vec<f32> = grid.rows().map(|row| row.iter().copied().fold(0.0, f32::max)).collect();
    assert_eq!(peaks, [0.0, 1.0]);
}
```

## More

`cargo doc --open -p tutti-spectrum` shows every type.

The crate is `no_std` (with `alloc`). It needs Rust 1.100 or later; that minimum is raised only in a minor release.

To work on the crate, see [CONTRIBUTING.md](https://github.com/tutti-audio/tutti-buffers/blob/main/CONTRIBUTING.md).

## License

Licensed under either of [Apache License, Version 2.0](https://github.com/tutti-audio/tutti-buffers/blob/main/crates/tutti-spectrum/LICENSE-APACHE) or [MIT license](https://github.com/tutti-audio/tutti-buffers/blob/main/crates/tutti-spectrum/LICENSE-MIT) at your option.

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in this crate by you, as defined in the Apache-2.0 license, shall be dual licensed as above, without any additional terms or conditions.
