# B7: audio output floods the log with POLLERR and goes silent (Linux, PipeWire)

B4 is the same report. B7 is the copy that came back after F10. The fix lands under B7, and B4 points here.

## What was wrong

cpal 0.17.3's ALSA output loop (`src/host/alsa/mod.rs`, `poll_descriptors_and_prepare_buffer`) returns an
error when poll reports POLLERR, and then polls again. It never calls `prepare()` on the PCM in that path.
After an underrun on PipeWire's ALSA plugin, the PCM stays in the XRUN state. Poll then returns POLLERR at
once, every time. The cpal thread spins, calls lumen's error callback tens of thousands of times a second,
and plays nothing more.

`crates/lumen-audio/src/output.rs` logged each error with `tracing::warn!`. The device period was one 5 ms
packet (240 frames). cpal makes the ALSA buffer two periods, so 10 ms.

## Before (main's code, 0e1b769, 2026-12-14)

- Live check against the Test host with audio played. This was a copy of `scripts/live-check.sh` with
  `--no-audio` removed, run with `LUMEN_LOG=warn`. It ran 4 times. One run had one "Buffer underrun/overrun
  occurred" warning, and decode fell to 46 fps for 2 s. The other runs had none. No POLLERR flood showed up.
  Each underrun is a race into the POLLERR path, so the live check does not show this reliably.
- Reproducer that forces underruns. A scratch program outside the repo plays a 440 Hz tone through
  `lumen_audio::AudioOutput` for 12 s, with logs on. It runs as `chrt -i 0 taskset -c 3 repro 12`, while
  20 `yes` busy loops share CPU 3 from 2 s to 8 s. SCHED_IDLE starves the audio thread, while PipeWire's
  real-time client thread keeps running. Two other attempts did not work. SIGSTOP of the process also stops
  PipeWire's in-process thread, so no underrun happens. Pinning without SCHED_IDLE did not starve it either.
- Result on main: 1,768,173 POLLERR warnings ("audio output error: A backend-specific error has occurred:
  `alsa::poll()` returned POLLERR"). They ran from 05:57:55.7 until the program ended at 05:58:04.8. So the
  output was still stuck 4 s after the load stopped. The jitter buffer skipped 860 packets, which means the
  device had stopped taking audio.

## Fix

- `recovery::ErrorGate` (new file `crates/lumen-audio/src/recovery.rs`, no device in it, tested offline):
  - Logs at most one line per 5 s (`LOG_EVERY`). The next line says how many errors were not shown.
  - Asks for one reopen when 8 errors come within 1 s (`STUCK_ERRORS` / `STUCK_WINDOW`). Underruns are
    logged but do not count: cpal recovers from those by itself, and reopening would only add silence. A
    lost device that floods errors is reopened by the same count; there is no special case for it.
  - Asks again only after `reopened()` is called.
- `crates/lumen-audio/src/output.rs`: a supervisor thread (`lumen-audio-output`) owns the cpal stream. The
  error callback sends a Reopen request. The supervisor drops the stuck stream and opens the default device
  again, at most once a second. If that fails, it retries each second, with one warn and then debug lines.
  The feeder thread and its ring of decoded samples are shared (Arc). They carry on across reopens.
- Device period is now 4 packets: 960 frames, which is 20 ms, so a 40 ms ALSA buffer. That is about one
  PipeWire quantum. I chose 4 packets over 2 because the bug shows under load, and the brief allowed 2 to 4.
  The cost is about 30 ms more device buffer, so more latency.
- Tests: `crates/lumen-audio/tests/recovery.rs`.

## After

- Same reproducer: 1 warning in total, then "audio output stuck; reopening the device" and "audio output
  reopened". The jitter buffer skipped 20 packets, against 860 before, so the device kept taking audio. The
  reopen came 6 s after the first POLLERR only because the test starves the whole process, the supervisor
  thread included, until the busy loops end.
- Live check against the Test host with audio played, `LUMEN_LOG=warn`, 10 s: 0 audio warnings, 60.0 fps
  average, latency about 9 ms.
- After the spec review (underruns no longer count, a stale reopen request waits out the 1 s backoff, no
  special case for a lost device) the reproducer ran again: 1 warning, reopened, 55 packets skipped.
- The reproducer is kept in `repro/` here (`main.rs`, `starve.sh`, and `Cargo.toml.txt` to rename to
  `Cargo.toml` in a scratch folder outside the repo, with the lumen-audio path set to the checkout under test).
- `cargo test -p lumen-audio`: all pass. The 5 new tests in `tests/recovery.rs` cover:
  - a 3 s flood of about 100k errors gives 1 log line and 1 reopen;
  - 100 underruns a second for 10 s never reopen and log 2 lines;
  - the count of lines not shown;
  - a stream that breaks again after a reopen is reopened again.
- `cargo clippy -p lumen-audio --all-targets`: clean.

## Why F10's check missed it

F10's check was unit tests for host lists and resolution, plus `scripts/live-check.sh`, which prints fps and
latency. Nothing counted warnings. Nothing checked whether audio kept playing. The gate has no audio device.
The bug needs an underrun that hits the POLLERR race, and a 10 s run on an idle machine seldom does that.
Later, T3 added `--no-audio` to the `--test-host` run, which hides the bug completely.

## Not verified

- Hearing that audio still plays on the person's machine after a reopen. No one listened here. The jitter
  buffer counters show that the device took audio again.
- macOS, Windows and phones were not run. The reopen path is shared code, but only Linux with ALSA was
  exercised.
- `scripts/live-check.sh` still passes `--no-audio` for `--test-host`. T35 is filed to drop it.
