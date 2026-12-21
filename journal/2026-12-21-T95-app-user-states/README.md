# T95: app-user.sh sets up window sizes, clipboard, Test host trouble and a first start

Done: result fixed. `scripts/app-user.sh` now sets up the states the app user could not reach before: a window of
three sizes, clipboard text, a Test host that stops, restarts or forgets lumen, and a first start.

## What was done

- New file `scripts/desktop-check/app-states.sh`, sourced by `scripts/app-user.sh`. It holds `window`, `clipboard`
  and `host`, and the help in `scripts/app-user.sh help` lists them.
- `start fresh` is a first start: no settings, no Client identity, no Host.
- `docs/test-host.md` (the app-user section) lists the new commands and says why they exist.

## Decisions

- Resizing uses sway floating windows: tall 608x1080, half 960x1080, short 700x320, as in the by-hand pass. `full`
  was added to go back.
- `host forget` uses Sunshine's API unpair-all, with the password passed on stdin so that it is in no process list.
- `start fresh` writes no lumen.toml at all, so searches and sound are at lumen's defaults. The network namespace
  still hides every real Host.
- No new pairing command. The help names the existing `scripts/test-host/pin.sh PIN`.

## What failed on the way

- The size check first read sway's `geometry`, which is the natural size (always 1280x800), instead of `rect`.
- My first clicks after a stop missed: the "Paired with" message went away and the list moved up.

## Checked

- Live, with screenshots looked at (`journal/2026-12-21-T95-app-user-states/states.png`, left to right, top to
  bottom): fresh start; tall; half; short; an address pasted with Ctrl+V; Host stopped (Offline after Look again);
  started (green); forgotten ("no longer knows this device" alert); half-width during a Stream, upright; just after
  a restart (reconnecting notice); 5 s later the Stream is back with a new Host clock time; Paste as typing of the
  clipboard text in the Host's terminal.
- Ctrl+C in lumen, then `clipboard get`, printed the copied text.
- Empty clipboard, bad arguments, `host forget` on a stopped Host, and `window` with no session all fail with exit 1
  and a clear line.
- Pairing by PIN from the fresh start worked.
- `stop` with a stopped Test host left no container or runtime folder.

## Not verified

- None of this was used by an actual app-use pass. agent-runner queues those after the merge.
- shellcheck is not installed here; only `bash -n` was run.
