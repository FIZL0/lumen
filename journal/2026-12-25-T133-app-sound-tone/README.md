# T133: sound inside the app's Streams, tone-checked (2026-12-25)

## Goal

Run the check T128 skipped: listen to, or tone-check, the sound inside the app's Streams. T128 only counted received audio packets. `audio_tone_live` checks the tone, but it reads the packets, not the app's sound.

## What was done

- `APP_USER_SOUND=1` in `scripts/app-user.sh start` makes lumen play the Stream's sound (lumen.toml `audio = true`) into a PipeWire null sink named `lumen-app-user-sound`. PipeWire's ALSA plugin is pointed at it with `PIPEWIRE_ALSA='{ target.object="lumen-app-user-sound" }'`, so the speakers never get the sound. `pw-record` records the sink's monitor to `target/app-user/sound.wav` (48 kHz, 16-bit, stereo) until `stop`, and `stop`'s cleanup unloads the sink. Without `APP_USER_SOUND`, nothing changes.
- `scripts/tone-check.py FILE.wav HZ` (needs numpy) checks a WAV for a tone, in 100 ms windows. A window holds the tone when each channel is louder than -40 dBFS, its loudest frequency is within 1 % of HZ, and at least 0.9 of its energy is within 1 % of HZ plus the Hann window's 20 Hz main lobe. Ten windows in a row pass.

The band is wider than `audio_tone_live`'s exact Goertzel bin on purpose. The app's adaptive playback rate shifts pitch by up to 0.5 %. See "Tried that failed".

## Tone

The Apollo test host's Windows VM played a 10 s 48 kHz 16-bit stereo 1000 Hz WAV in a loop, as docs/test-host.md says. A scheduled task ran a PowerShell script in the console session (`schtasks /Create /IT /RU runner`, then `/Run`). Afterwards the task, the script and the WAV were deleted, then `scripts/apollo-host/down.sh` ran. `up.sh` had started the Apollo test host for this run.

## Each run

1. `APP_USER_SOUND=1 scripts/app-user.sh start apollo`.
2. Click the Host row to Connect.
3. Wait 12 s.
4. Screenshot. The Windows desktop showed in run 3.
5. Ctrl+Alt+Shift+Q to end the Stream.
6. `scripts/app-user.sh stop`, then `scripts/tone-check.py target/app-user/sound.wav 1000`.

## Results

Five runs in a row, all tone-check OK:

| run | frames | audio packets | tone windows | longest tone run | loudest frequency | weakest share | level (dBFS) |
|-----|--------|---------------|--------------|------------------|-------------------|---------------|--------------|
| 1 | 130 | 3524 | 111 | 75 | 993.1 to 1004.4 Hz | 0.939 | -18.5 |
| 2 | 132 | 3534 | 111 | 85 | 993.1 to 1003.8 Hz | 0.915 | -14.1 |
| 3 | 130 | 3540 | 108 | 49 | 993.1 to 1000.6 Hz | 0.930 | -15.6 |
| 4 | 130 | 3542 | 111 | 59 | 995.0 to 1000.6 Hz | 0.963 | -16.0 |
| 5 | 130 | 3516 | 93 | 71 | 994.4 to 1000.6 Hz | 0.979 | -14.6 |

- Each run had 2 to 4 windows marked "other sound": short dips, likely from the VM's 10 s PlaySync loop restarting or from concealed packets. Not investigated.
- Negative control: tone-check at 1500 Hz on runs 1 and 5 failed, with 0 tone windows.
- Sink count after the runs: 0.

## Tried that failed

- An exact-bin Goertzel version of the check. The 1000 Hz tone came out at 1000 to 1005 Hz, so it lost up to half its share: 45 tone windows and 68 "other sound" windows. The per-window loudest frequency showed 1000.0 drifting to 1005.0 Hz, which is the adaptive playback rate at work.
- A band-only version (the share rule without the loudest-frequency rule). It also passed a 1020 Hz control. The loudest-frequency rule was added; now 1020 Hz and 1500 Hz fail.
- The first set of five runs, in worktree s1. The runner moved the session to worktree s2 after `agent-runner wait-for apollo`, which killed run 1. Its `lumen-app-user` service was still running and was stopped with `systemctl --user stop lumen-app-user.service`; that ran the cleanup, which unloaded the sink. The service's `nested_env` sets `XDG_RUNTIME_DIR` to its own folder, so `start_sound` sets `PIPEWIRE_RUNTIME_DIR` and `PULSE_SERVER` to the user's real runtime folder.

## Not verified

- Nobody listened. The check is by tone-check only.
- The cause of the 2 to 4 "other sound" windows per run.
- `APP_USER_SOUND=1` without `apollo` (the Test host mode, in a pasta namespace) was not run. PipeWire's unix socket does not depend on the network namespace, but that is not tested.
