# F17: adaptive jitter buffer in lumen-audio

Date: 2026-12-11. Sizes the jitter buffer target to the output device's real callback size and to the
measured packet arrival jitter. Slow clock drift between host and device is corrected by changing the
playback speed a little, so no whole packets are skipped. Check: `crates/lumen-audio/tests/adaptive.rs`.

## What was done

- New `AudioStream::adaptive(OpusConfig, AdaptiveConfig)`, next to the fixed `AudioStream::new`.
  `AdaptiveConfig` defaults: 40 ms most latency, one packet of margin, playback speed changes at most 0.5 %.
- `src/adaptive.rs`:
  - `ArrivalJitter`: each packet's delay is its arrival time minus the time its sequence number puts it at.
    The spread is the highest minus the lowest delay over the last 5 s, kept in 500 ms slices.
    `lateness` is the lateness of the newest packet.
  - `CallbackSize`: the largest of the last 128 device callbacks, as seen from `fill`.
  - `target_for`: target = callback size + spread + margin, rounded up to whole packets, capped one packet
    under the maximum. The maximum is 40 ms of packets.
  - `DriftControl`: a PI controller on the lowest buffer level just after each callback, over 0.5 s windows.
    It aims at the margin and sets the playback speed.
- `src/resample.rs`: `RateReader`, linear interpolation over decoded samples at a speed near 1.
  At exactly 1 it copies the samples unchanged, so the fixed stream behaves as before.
- `src/jitter.rs`: new `set_config`, `ready` (packets in a row up to the first gap) and `trim_to`
  (drop the oldest slots before the first playback). New `JitterStats::trimmed`: overflow drops before
  the first playback are now counted as trimmed, not skipped, because nothing of the stream was heard.
  The spec review found that the first version also trimmed when restarting after a mid-stream
  underrun, which skips unheard audio; now trimming happens only before the first playback, and drops
  after it are skipped as before (test `start_trim_never_drops_audio_after_playback_began`).
- Stream: `push_at(seq, payload, Instant)` takes an arrival time (`push` uses now). New methods
  `buffered()` (packets held plus decoded samples; a gap before an early packet does not count),
  `arrival_jitter()`, `playback_rate()` and `jitter_config()`.
  First playback waits for 8 callbacks and 0.5 s of packets, so the jitter and callback estimates settle.
  The start is trimmed to a target lowered by the newest packet's lateness.
- Test `tests/adaptive.rs`: an event simulation with simulated time. It does not sleep and uses no device.
  It uses real Opus packets.

## Results

Peak buffered level and underruns per case:

| Case | Peak buffered | Underruns |
|---|---|---|
| 960-frame callbacks, 4 ms jitter | 30 ms | 0 |
| 10 callback phases | 35 ms or less | 0 |
| 960 frames, 6 ms jitter | 30 ms | 0 |
| 1024 frames (PipeWire default quantum), 4 ms jitter | 34 ms | 0 |
| 480 frames, 10 ms jitter | 25 ms | 0 |
| Varying 256-768-frame callbacks, packets arriving in pairs | 38 ms | 0 |
| Device clock +500 ppm over 60 s | 34 ms or less | 0 (0 skipped) |
| Device clock -500 ppm over 60 s | 34 ms or less | 0 (0 skipped) |

- The drift cases: mean speed 0.9995 (device +500 ppm fast) and 1.0005 (device 500 ppm slow).
- Peak buffered is measured once audio is first heard; before that the buffer may fill to its maximum
  and is trimmed to the target at the start. Skipped packets are 0 in both.
- Concealed and skipped stay at 0 in all cases.
- The old fixed 20 ms buffer in the same conditions underruns. With 6 ms jitter it underruns 2 times across
  10 phases. With +500 ppm drift it underruns 3 times in 30 s.
- The lumen-audio test suite takes about 10 s.

## What failed along the way

- Pure proportional drift control: the end speed swung by ±0.05 % with network jitter. Switched to PI.
  The mean over the second half now matches the drift.
- Half a packet of margin: the buffer ran dry 6 times in the +500 ppm case. Back to one packet.
- The level overshot after start (peak 40-42 ms), because playback started on too few arrival samples.
  Fixed by the 0.5 s warm-up, and by subtracting the newest packet's lateness from the start target in one step.
- Measuring depth with gap slots counted showed 40 ms when a packet arrived before its predecessor.
  `buffered()` now counts only audio actually held.
- Limit found: 20 ms callbacks with 8 ms jitter and one packet of margin do not fit strictly under 40 ms at
  start. The peak touches exactly 40 ms, with no underruns. The test uses 6 ms for that case.

## Not verified

- Real playback through PipeWire or ALSA (cpal) on a real host. Nothing calls `AudioStream::adaptive` yet.
  lumen-app must use it, with `push_at` arrival times. `AudioOutput` is unchanged. This needs a desktop
  session with a live host. This runner has no host in tests, by rule.
- Whether a 0.5 % speed change is inaudible on music. It was not listened to. The reasoning is only that
  it is about a twelfth of a semitone and changes slowly.
- Real-world jitter distributions (bursty Wi-Fi, Tailscale relays). They were only simulated, as uniform
  delays and pairs.
