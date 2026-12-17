# T75a: first run of the Mac checks (blocked)

Task T75a was to run the Mac group of docs/checks.md on the `mac` shared tool, using scripts/mac-check.sh. This was its first real run.

## What happened

- On 2026-12-17, scripts/mac-tool.sh exited with code 69 three times. The MacBook Air did not answer ssh, and Tailscale listed it as offline (asleep, lid closed).
- scripts/mac-check.sh was not run.
- `agent-runner device take mac` was refused, because `mac` is a shared tool, not a device.

## Bug found and fixed

- The runner gives a tool's check 10 seconds. mac-tool.sh could wait up to 90 seconds (ssh ConnectTimeout 60). So `agent-runner wait-for mac` reported "unknown: its check ran past 10 s" and resumed the session right away, before the Mac was free.
- mac-tool.sh now uses ConnectTimeout 8 and timeout 9, and answers in about 8 seconds.
- The runner runs the check from the main checkout, so this fix takes effect only after this branch merges. That is why the task ends blocked, waiting for a person to open the Mac's lid, rather than in another wait-for loop.

## Not verified

- Everything in the Mac group of docs/checks.md. The Mac was offline the whole session, so none of these were checked: the Host list, Stream, A / Super / Cmd+Tab / Ctrl+Esc reaching the Test host, lumen staying in front, the keys.swift build, and the screenshots.
- Whether an 8-second connect limit is enough for an awake Mac over a Tailscale relay. This is expected to be fine, but it has not been tested.

## Next step

Open the Mac's lid, confirm it is online, then run scripts/mac-check.sh and the Mac group of docs/checks.md.
