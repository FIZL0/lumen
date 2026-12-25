# T122 Rerun of the tone part of audio_tone_live on the Apollo test host

## What was done

- No code changed. This task ran the tone part of `audio_tone_live` on the Apollo test host (Apollo 0.4.6, 172.17.0.2:27989).
  T121 skipped it, because no tone was played in the VM.
- Started the Apollo test host with `scripts/apollo-host/up.sh`. Built `audio_tone_live` (debug).
- Tone: a PowerShell script, copied into `C:\lumen-apollo`, wrote a 10 s, 48 kHz, 16-bit stereo 1000 Hz WAV.
  It played the WAV in a loop with PlaySync. The loop stops by itself after 10 minutes.
  It ran as a scheduled task in the console session, as user `runner`, as `docs/test-host.md` says.
- Run 1: fresh Pairing folder and a random PIN. `pin.sh` gave the Client `lumen-live-check (4)` every permission.
  The first launch in that run got "403 Permission denied". That is the race fixed on main by T120.
  This branch's example predates T120's grant wait.
- Run 2: same Pairing folder, listening for 1000 Hz. Passed.
  - First audio packet after 0.34 s.
  - Tone at -11.6 dBFS on both channels. 0.978 of the energy at the tone on the left, 0.974 on the right.
  - 11 windows of 100 ms: 0 silent, 10 with the tone, 1 other sound.
  - 220 Opus packets, 0 lost, 0 errors. Encryption 0x5.
- Second pass at 1000 Hz: passed again. -11.8 dBFS, 0.975 on both channels, 10 of 10 windows with the tone, 200 packets, 0 lost.
- Negative control: listened for 1500 Hz while the VM played 1000 Hz. It failed after 30 s, as it must.
  307 windows, all "other sound", none with the tone. 6142 packets, 0 lost, 0 errors.
- So the Live check holds. The Stream carries the VM's sound, and lumen decodes it.

## What failed along the way

- First try: `pin.sh` said "PIN accepted for lumen-live-check" but could not grant permissions.
  `audio_tone_live` said the PIN was probably wrong. Nothing new was paired.
- The VM then stopped (docker stop, exit 143) in the middle of a second try ("No route to host").
  Cause: the docs task D10, in the other slot, ran `clipboard_live` on the same Apollo test host at the same time.
  It paired under the same name, `lumen-live-check`, so its Pairing took this task's PIN. When D10 finished, it ran `down.sh`.
  This is the same kind of clash as T121 with T120. Neither T122 nor D10 was marked as needing the apollo tool,
  so the runner ran both at once.
- Once D10 ended, `up.sh` ran again, and everything worked.

## Not verified

- Nothing for the check itself.
- The lumen app itself, not the example, playing sound from Apollo, was not part of this check.

## Left in place

- The scheduled task `lumen-t122-tone` is stopped and deleted, and its PowerShell is killed.
  The script and WAV are deleted from `C:\lumen-apollo`.
- Unpaired `lumen-live-check (4)` through the web UI's `/api/clients/unpair`.
- Clients still paired: `lumen-t116-a`, `lumen-live-check`, `(2)`, `(3)`, all with every permission. This task did not make them.
- `scripts/apollo-host/down.sh` stopped the VM. `tool.sh` gives 69.
- VB-CABLE stays installed, as T119 left it.
