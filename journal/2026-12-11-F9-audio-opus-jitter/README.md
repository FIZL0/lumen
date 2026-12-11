# F9: lumen-audio Opus decode, jitter buffer and cpal playback

Date: 2026-12-11. Code reached main as `6f1f823`. The fix below is on `task/F9` as `34d47b6`.

lumen-audio decodes Opus (opus1 crate, multistream) in stereo, 5.1 and 7.1. Decoded packets go
through a jitter buffer and play through cpal (default `playback` feature). When the device has
fewer channels than the stream, surround is downmixed to the device's channel count.

The default target is 4 packets of 5 ms (20 ms). The ceiling is 8 packets (40 ms). The 40 ms
figure is the ceiling, not the target.

Files: `crates/lumen-audio/src/{config,decoder,jitter,mix,output,stream}.rs`, `tests/jitter.rs`,
`examples/play_tone.rs`.

The earlier session ended before `done`. Its uncommitted plan edits were saved on a leftover
`leftover/F9` branch. The follow-up it described was already filed as F17.

## What changed this session

- Spec review found that one far-old stray packet (more than 1000 sequence numbers behind)
  cleared the buffer and restarted playback. Now such packets count as Late. The buffer restarts
  only after 3 of them arrive in sequence. A far jump forward still restarts at once.
- New test `stray_old_packet_is_late_but_a_run_restarts`. `tests/jitter.rs` now has 16 tests.

## Tests

- `cargo test -p lumen-audio`: 8 unit tests and 15 in `tests/jitter.rs` before the fix. All passed
  on re-run this session. With the new test there are 16 in `tests/jitter.rs`.
- `cargo run -p lumen-audio --example play_tone -- 2 --silent` opened the real default device
  here: 2 channels, 240-frame device buffer. It accepted 400 packets, 0 late, 0 concealed,
  1 underrun (the initial fill).

## Review points left as they are

- `lumen-audio` takes bare `(seq, payload)` because lumen-proto has no audio types yet. F4 (proto
  audio stream) and F10 (app) wire them up.
- The cpal callback decodes while holding the Mutex shared with `push`. Filed as C2 (low, after
  F17).
- The GLOSSARY edit, the `play_tone` example and the downmix were added on purpose. They support
  the brief's layouts and give a person a check they can run.

## Not verified

- Whether the tone is audible. The run here played silence. A person needs to listen to
  `cargo run -p lumen-audio --example play_tone` and `-- 6`.
- Playback against a real Sunshine or Apollo host (needs F4/F10 and a host).
- The Windows, macOS, iOS and Android cpal backends. Only Linux was built here.
