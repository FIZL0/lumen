# T128: B80's app check on the Apollo test host (2026-12-25)

## Goal

Run B80's fix through the real app: start Streams with lumen from the Apollo test host while it plays sound. Each Stream must have picture and sound.

## What was done

The app logged no audio packet count and no decoded frame count, so `crates/lumen-app/src/session.rs` now logs two lines at info:

- "first audio packet from the Host", when the first packet arrives on the audio socket.
- "Stream ended", when a Stream ends, with `frames_decoded` and `audio_packets`. `frames_decoded` is summed over the Stream's whole one-second stats windows, so the last part-second is not counted.

They are info, not debug, because `app-user.sh` runs lumen with `LUMEN_LOG=info`. The `lumen.toml` that `app-user.sh` writes has `audio = false`, so nothing is played. The audio socket still pings and receives, so the packet count is real.

## Tone

As docs/test-host.md says: a PowerShell script writes a 10 s 48 kHz 16-bit stereo 1000 Hz WAV and loops PlaySync. A scheduled task runs it in the console session as `runner` (`schtasks /Create /IT /RU runner`, then `/Run`). Afterwards the task, the script and the WAV were deleted, then `scripts/apollo-host/down.sh` ran.

## Each run

1. `scripts/app-user.sh start apollo`.
2. Click the Host row to Connect.
3. Wait 12 s.
4. Screenshot. The Windows desktop showed.
5. Ctrl+Alt+Shift+Q to end the Stream.
6. Copy `lumen.log`.
7. `scripts/app-user.sh stop`, which unpaired lumen-app-user each time.

## Results

The five final runs in a row:

| run | frames decoded | audio packets | first audio after Stream start |
|-----|----------------|---------------|--------------------------------|
| 1 | 130 | 3542 | 0.30 s |
| 2 | 132 | 3542 | 0.32 s |
| 3 | 131 | 3542 | 0.30 s |
| 4 | 130 | 3558 | 0.30 s |
| 5 | 131 | 3534 | 0.32 s |

About 11 fps, because the Windows desktop is still. About 295 audio packets per second. Five ms packets would be 200 a second; the count includes all packets, FEC ones too.

## Earlier attempts

14 more Streams ran before the final five. All had picture and sound whenever the Stream started.

- First hand run: 180 frames, 4970 audio packets, about 16 s.
- First loop: run 2's `start apollo` failed. Its logs were overwritten by the next run, and the cause is unknown. The next run's `stop` unpaired a leftover "lumen-app-user (2)", so that failed start had probably paired a second Client, as in B81. Runs 3 to 5 passed.
- Second loop: runs 1 to 3 passed. Then the windows-vm container was stopped from outside this task (docker events: kill at 19:33:44Z, exit 143, SIGTERM). Nothing in this task or the runner's log stopped it. Runs 4 and 5 could not start. `up.sh` started it again.
- Third loop: passed 5 of 5. `start` deletes `target/app-user/*.log`, so only its printed summary lines were kept.
- Fourth loop: copied the logs to `target/app-user/t128/`. This is the record in the results above.

## Tried that failed

- `agent-runner device take apollo`. Apollo is a shared tool, not a device, and the runner keeps its lock itself.

## Not verified

- The cause of the one failed `start apollo`, since its logs were lost.
- Who or what stopped windows-vm at 19:33:44Z.
- The sound itself was not listened to, and the tone was not checked. Only that audio packets arrived. `audio_tone_live` checks the tone, and B80 ran that.
