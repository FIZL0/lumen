# F86 Faster 4:4:4 copy

fixed: the copy of a 4:4:4 VideoToolbox picture is faster on this x86-64 desktop: the chroma split takes 0.78 ms at
2556x1438 (8 bit; 2.30 ms before), and 0.51 ms (10 bit; 2.48 ms before). Not run on the iPhone 15 Pro yet: the phone
was held by another project. F83 measured the Stage copy on the phone at 5.7 ms for 4:4:4 against 1.0 ms for 4:2:0.

## What changed

Two causes. split_cbcr_8 pushed one byte at a time into two Vecs, which the compiler did not vectorise. download() first
copied the whole CbCr plane out of the CVPixelBuffer with pack_rows, then split that copy.

`crates/lumen-decode/src/semi_planar.rs`: the split writes into sized slices, and takes a new borrowed PlaneView. 10-bit
goes the same way. A new test covers wide padded rows (77 samples, 3 rows).

`crates/lumen-decode/src/videotoolbox.rs`: download() splits straight from the locked CVPixelBuffer, so CbCr is read
once. 4:2:0 still packs its rows as before.

The renderer was not changed. An interleaved plane would need a new layout and shader in lumen-render, which is outside
this task's files.

## Timing

Release build, 2556x1438, best of 50, chroma split only (not the saved first copy):

| Depth | Before | After |
| --- | --- | --- |
| 8 bit | 2.30 ms | 0.78 ms |
| 10 bit | 2.48 ms | 0.51 ms |

Command: `cargo test --release -p lumen-decode --test semi_planar -- --ignored --nocapture` (test
time_split_at_2556x1438, ignored in the gate).

## Checks

- `semi_planar` tests pass, including the wide padded rows test.
- clippy for aarch64-apple-ios passes.
- `cargo check` for aarch64-apple-darwin passes.
- `cargo fmt -p lumen-decode` reformats unrelated files, so only the changed files were formatted.

## Live check on the iPhone 15 Pro

not run yet: the phone was held by another project.

## Not verified

- The copy Stage on the phone (pending).
- A 10-bit 4:4:4 Stream on a device.
- A Mac: mba does not answer ssh (connection timed out).
