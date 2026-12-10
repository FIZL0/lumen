# T2: virtual test host (2026-12-10)

## What was done

- `scripts/test-host/Dockerfile`: builds on LizardByte's Sunshine image, pinned by digest. Adds Xvfb, openbox,
  xterm, xclock, and PulseAudio. The start script is embedded in the Dockerfile as a heredoc.
- `scripts/test-host/up.sh`: builds the image, starts `lumen-test-host`, and waits for serverinfo.
- `scripts/test-host/down.sh`: removes the container. `--purge` also deletes the state folder.
- `scripts/test-host/pin.sh`: enters a pairing PIN through the web UI API. This file was not in the brief's list; see
  decisions.
- `.gitignore`: added `/scripts/test-host/state/`.
- `docs/test-host.md`: how to run the test host.

Lint: shellcheck (via `uvx --from shellcheck-py shellcheck`) is clean on up.sh, down.sh, pin.sh and on the
start script embedded in the Dockerfile (one SC1091 info for the runtime-mounted credentials file, marked).

## Decisions

- **Port base 57989.** The person's own Sunshine runs on this machine at 47989. The brief's check URL
  (`http://127.0.0.1:47989/serverinfo`) would have hit it. The test host uses 57989 and up.sh refuses to start
  if a port is taken.
- **Base image pinned by digest.** The check sees the same Sunshine each time. Updating means changing the digest.
- **Credentials from a mounted file, not the environment.** `docker inspect` shows environment variables.
- **No `/dev/uinput`.** Uinput devices would appear on the real desktop, so input from a stream would reach this
  machine's own desktop.
- **Desktop-only app list.** lumen is a desktop client, not a gaming client, so the default game entries are left out.
- **`pin.sh` added beyond the brief's file list.** The scripted pairing flow needed it: the PIN is entered by a
  separate step while the client waits.

## What failed along the way

- The first `pin.sh` POST got HTTP 400: "pairing_id must contain exactly 32 hexadecimal characters". This Sunshine
  version requires choosing a waiting request from `GET /api/pin`. The script was changed to do that.
- A stale pairing session then returned 409: "A pairing session with this uniqueid already exists". It cleared
  only after the container was restarted.
- The first test passed the wrong device name, so `pin.sh` timed out.

## Verification

- `up.sh` started the container. `curl http://127.0.0.1:57989/serverinfo` returned serverinfo XML with hostname
  `lumen-test-host`.
- Full pairing was run with a throwaway Python client in the session scratchpad. The result was PairStatus 1 and
  applist `[Desktop]`.
- A screenshot of display `:99` showed the xterm and xclock.
- `down.sh` removed the container. A curl to the port was refused afterwards.
- `down.sh --purge` from a fresh state folder worked.
- `bash -n` passed on the scripts.

## Not verified

- The Apollo-in-windows-vm notes in `docs/test-host.md`: optional, the VM is shared and has no Apollo ports
  published, and it was not tried.
- A full video stream (RTSP, ENet, RTP) against the test host. lumen has no streaming client yet; that is the
  later desktop live-check task.
- Input injection on the virtual display. There is no uinput, by design.
- Non-Linux Docker hosts.
