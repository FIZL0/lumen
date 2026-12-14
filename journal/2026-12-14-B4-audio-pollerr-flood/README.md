# B4: audio output floods the log with POLLERR (Linux, PipeWire)

B4 and B7 are the same report. B7 is the copy filed again after T3 saw it once more. The fix landed in
B7's commit de3e047 on this branch (task/B4). B4 adds no code.

Full details are in `../2026-12-14-B7-audio-pollerr-flood/README.md`.

## Before (main's code, 0e1b769, 2026-12-14)

- The reproducer (`repro/` in the B7 journal) plays a tone through `AudioOutput` while the audio thread is
  starved on one CPU for 6 s. It logged 1,768,173 "`alsa::poll()` returned POLLERR" warnings. The output
  stayed stuck after the load ended. The jitter buffer skipped 860 packets.
- The Live check against a Test host, with audio played, `LUMEN_LOG=warn`, 10 s, ran 4 times on main. One
  run had one underrun warning. No run had the flood. Each underrun is a race into the POLLERR path, so a
  short check seldom shows it.

## After (this branch)

- The same reproducer logged 1 warning, then reopened the device. The jitter buffer skipped 55 packets.
- The Live check gave 0 audio warnings and 60 fps. The task asks for fewer than 10 audio warnings.

## The three asks

- Recover after an xrun: a supervisor thread reopens a stuck stream.
- A device buffer that holds up: the device period is 4 packets, 20 ms, so the ALSA buffer is 40 ms.
- A rate-limited log: one line per 5 s.

## Not verified

- Nobody listened to the output here. The jitter buffer counters show that the device took audio again
  after a reopen. Whether sound still plays on the person's machine is not confirmed.
- Only Linux was run.
