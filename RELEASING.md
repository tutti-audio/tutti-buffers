# Releasing

The crates of this repository (`tutti-buffers`, `tutti-events` and `tutti-spectrum`) depend on `tutti-units`, which is a git dependency until it is published, and crates.io refuses a crate with a git dependency. Release order: `tutti-units` (and the crates it names) first, then the crates here, which do not depend on each other (release-plz publishes them).
