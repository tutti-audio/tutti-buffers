# Releasing

`tutti-buffers` depends on `tutti-units`, which is a git dependency until it is published, and crates.io refuses a crate with a git dependency. Release order: `tutti-units` (and the crates it names) first, then `tutti-buffers`.
