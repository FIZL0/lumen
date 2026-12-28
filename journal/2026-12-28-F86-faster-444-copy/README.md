# F86 Faster 4:4:4 copy

fixed: the copy of a 4:4:4 VideoToolbox picture is faster. On the iPhone 15 Pro at 2556x1438 the copy Stage of a 4:4:4 Stream is 1.1 ms (was 5.7 ms in F83), and decode plus copy is 10.0 ms (was 13.3 ms). 120 fps is still not within reach with one picture at a time: the decode Stage alone is 8.7 ms, over the 8.3 ms a frame gets.

## What changed

Two causes. split_cbcr_8 pushed one byte at a time into two Vecs, which the compiler did not vectorise. download() first copied the whole CbCr plane out of the CVPixelBuffer with pack_rows, then split that copy.

`crates/lumen-decode/src/semi_planar.rs`: the split writes into sized slices, and takes a new borrowed PlaneView. 10-bit goes the same way. A new test covers wide padded rows (77 samples, 3 rows).

`crates/lumen-decode/src/videotoolbox.rs`: download() splits straight from the locked CVPixelBuffer, so CbCr is read once. 4:2:0 still packs its rows as before.

The renderer was not changed. An interleaved plane would need a new layout and shader in lumen-render, which is outside this task's files.

## Timing

Chroma split only (not the saved first copy), 2556x1438, best of 50.

| Depth | x86-64 desktop before | x86-64 desktop after | M3 before | M3 after |
| --- | --- | --- | --- | --- |
| 8 bit | 2.30 ms | 0.78 ms | 3.94-4.09 ms | 0.37-0.38 ms |
| 10 bit | 2.48 ms | 0.51 ms | 3.83 ms | 0.85-0.88 ms |

The desktop figures are a release build. The M3 figures are two runs each, same test, on a MacBook Air M3.

Command: `cargo test --release -p lumen-decode --test semi_planar -- --ignored --nocapture` (test time_split_at_2556x1438, ignored in the gate).

## Checks

- `semi_planar` tests pass, including the wide padded rows test.
- `videotoolbox_444` tests pass on the M3 (8 and 10 bit, real VideoToolbox).
- clippy for aarch64-apple-ios passes.
- `cargo check` for aarch64-apple-darwin passes.
- `cargo fmt -p lumen-decode` reformats unrelated files, so only the changed files were formatted.
- Spec review: nothing wrong in the code. It named the phone check as missing; that check is now done (below).

## Live check on the iPhone 15 Pro, 2026-12-28

Built on the Mac from this branch. Test host with software encoder, hevc_mode = 2, 2560x1440, LAN address. `scripts/iphone-check.sh phone` passed whole. The log shows the Stream asked for HEVC 4:4:4, with session OutputFormat { chroma: Yuv444, ten_bit: false }.

Stats at Full: 60 fps, 0 dropped, 35.5 Mbps, decode 8.8, copy 1.1, upload 2.7-2.8, present 0.6 ms, Host 14.5-15.1 ms. From the debug log over 3808 frames: decode median 8.72 (p95 9.13) ms, copy median 1.16 (p95 1.81) ms.

| Figure | F83 | F86 |
| --- | --- | --- |
| Stage decode | 7.6 ms | 8.8 ms (median 8.72) |
| Stage copy | 5.7 ms | 1.1 ms (median 1.16) |
| Stage upload | 1.3 ms | 2.7-2.8 ms |
| First line, decode plus copy | 13.3 ms | 10.0 ms |
| fps | 39 | 60 |

The decode and upload Stages were lower in F83, where the Host sent only 40 fps. The cause of the difference was not looked into.

Coloured text zoomed: sharp, colours right, by eye. Picture: `journal/2026-12-28-F86-faster-444-copy/stats-444.png`.

Gotcha: the phone was taken by another project's task twice between the runner's "it is free" and the lock. Take the lock first, before building.

State put back: phone lock released, Test host and its state removed, the comparison copy on the Mac deleted. This branch's lumen stays installed on the phone, paired with the removed Test host.

## Not verified

- A 10-bit 4:4:4 Stream from a Host on a device (only the sample picture on the Mac).
- 120 fps.
- A Stream on the Mac.
- Older iPhones and iPads.
