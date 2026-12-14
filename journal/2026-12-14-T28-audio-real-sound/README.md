# T28: decoded audio carries real sound (Test host tone check)

Date: 2026-12-14. Branch `task/T28`.

T28 runs the check T26 skipped: that the decoded Stream audio carries real sound. T26 streamed a silent desktop from
Apollo, so only packets were counted. The check was meant for Apollo in the `windows-vm` container, but it was run
against the Docker Sunshine Test host instead. The tone check was NOT run against Apollo (see Not verified).

## What changed

- `crates/lumen-proto/examples/audio_tone_live.rs`: a Live check. It pairs, launches the Desktop app, receives the
  Stream's audio and decodes it with lumen-audio's Opus decoder. It looks at 100 ms windows per channel: loudness, and
  how much of the energy sits at the tone frequency (Goertzel). It passes when 1 s in a row holds the tone on both
  channels.
- `scripts/test-host/audio-tone-live.sh`: starts its own Test host (container `lumen-test-host-tone`, base port 59989),
  pairs a fresh identity in a temp folder, runs the example, and loads PulseAudio's `module-sine` into Sunshine's
  Stream sink once it exists. The container is removed at the end.
- `scripts/test-host/Dockerfile`: two entrypoint fixes.
  - The stale PulseAudio pid file in the kept state folder (`$HOME/.run/pulse`) is deleted before PulseAudio starts.
  - `TEST_HOST_PORT` is passed on Sunshine's command line, because sunshine.conf is written only on first start.
- `docs/test-host.md`: a new section for the tone check, the two entrypoint fixes, and a note that the tone check
  plays a sound while the Desktop live check does not.

## Why the Test host and not Apollo

- `windows-vm` is off-limits to agents: the VM uses too much of the person's PC.
- The Opus/RTP audio path is the same protocol on both Hosts. Sunshine's audio code is what Apollo is a fork of.

## What failed along the way

- First run: the check hit port 57989. The slot's state folder held sunshine.conf from an earlier port, so Sunshine kept
  that port. The fix passes the port on the command line.
- Second run: 0 audio packets. PulseAudio never started. The kept `.run/pulse` held a stale pid file (27), and
  PulseAudio refused to start with "Daemon startup failed". Deleting that file by hand in the container let PulseAudio
  start, and `pactl list short sinks` then showed the null sink. The entrypoint now deletes the file.

## Result

Two passing runs, both the same:

- First audio 2.0 s after the control stream. The tone was heard at once.
- Left and right at -9.1 dBFS, with 0.975 of the energy at 1000 Hz.
- 200 Opus packets, 0 lost, 0 errors. Encryption 0x5.

Negative control, `PLAY_HZ=1500` while listening for 1000: 310 windows, all loud, none with the tone. The check failed
after 30 s, as it should.

## Cleanup

- The container was removed at the end of each run.
- The temp pairing folder was deleted.
- Another agent's `lumen-test-host` container from slot s1 was left untouched.

## Not verified

1. The same check against Apollo in the Windows VM. Agents may not start that VM. A person would need to play a sound
   there, and that is left for a person.
2. Hearing the sound through speakers. lumen's playback output (cpal) was not used. Only the decoded samples were
   measured.
3. 5.1 and 7.1 audio. Only stereo was checked.
4. Real Hosts and Tailscale. The rules forbid them.
