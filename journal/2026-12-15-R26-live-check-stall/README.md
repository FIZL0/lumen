# R26: what stalled `scripts/live-check.sh --test-host` on 2026-12-15

## Method

`run.sh` (here) runs the live check on its own container name and port (`lumen-test-host-r26`, 58989) so it
cannot clash with another agent's Test host. One baseline run, then 5 runs each with `cargo test --workspace`
started 5 s earlier in a separate target dir (so the live check's own `cargo build` did not wait on it).
The machine was already busy with other agents' gates: 1-minute load average 46 to 136 at the start of each run.
Full per-second output: `run-base-1.log`, `run-load-1.log` (the others were clean, their per-second lines are
summarised below).

## Results

| run | load1 at start | first second | worst later second | average | note |
|---|---|---|---|---|---|
| base | ~77 | 61 fps, 0 dropped | 60 fps | 60.0 | clean |
| load 1 | 46 | 65 recv / **46 decoded, 19 dropped**, decode 13.0 ms, latency 32 ms | 61 fps | **54.1** (587 frames in 11.2 s) | **last second 0.0 fps** |
| load 2 | 136 | 61 fps, 0 dropped | 60 fps | 60.0 | clean |
| load 3 | 91 | 61 fps, 0 dropped | 60 fps | 60.0 | clean |
| load 4 | 67 | 60.9 fps, 0 dropped | 60 fps (decode 0.6 ms at worst) | 60.0 | clean |
| load 5 | 50 | 62.9 fps, 0 dropped | 60 fps | 60.0 | clean |

The stall reproduced once in 5 loaded runs and 0 in 1 unloaded run (too few to rule out luck on the baseline).
Run 1 matches the 2026-12-15 symptoms: a degraded second with ~19 dropped frames and a 0 fps second, average
below 60 (54.1 here, 48.7 then). Both were in the stream's first or last second, never mid-stream.

## Findings

- The decoder is not slow: steady-state decode is 0.3 to 0.9 ms a frame in every run, even at load 136.
  The 13 ms decode in run 1 was a single second, the first.
- Frames were **received** at full rate (65 fps) in the bad second but only 46 were decoded and 19 dropped, so the
  loss is in lumen's decode/consume side (the thread being descheduled while the first keyframe and decoder
  setup compete with a cargo compile), not the network or the Host (host time 18.6 ms is also inflated, i.e. the
  Test host container was starved too).
- The 0 fps line and the 11.2 s duration in run 1: the final per-second tick landed after the 10 s window with
  no frames, so the whole process was stalled for about a second at the end (a stop-the-world descheduling, not a
  decoder fault). That fits CPU starvation by the concurrent build; run 1 was the cold start of the cargo test
  (it was compiling the most), runs 2 to 5 reused the target dir's built artefacts.
- Conclusion: load from other test gates is the likely cause. Evidence is one reproduction in six runs, plus the
  clean steady state; not proven with a controlled load (e.g. `stress-ng` pinned to all cores) and I did not
  profile which thread stalled.

## Follow-ups

- Queued: make the live check tolerant of a loaded machine (warm up the first second and drop the final partial
  second from the `--min-fps` average), so it stops failing on starvation; and print a note when the 1-minute load
  average is above the core count.

## Not verified

- That load is the cause rather than coincidence (1 of 5 loaded runs reproduced; no controlled load such as
  `stress-ng` was tried).
- Which thread stalled (no profiling or tracing was added: research task, no code change).
- Behaviour on the real Apollo host (`windows-vm` is never started by agents).
