# T45 The iPhone 15 Pro as a shared tool

Task T45 lets the agent runner use the iPhone 15 Pro as a shared tool. A task takes the phone with `--needs iphone15`.
A task that finds the phone busy or missing waits with `agent-runner wait-for iphone15`.

## What changed

- `scripts/iphone-tool.sh` (new): the tool's check. It exits 0 when the phone is free, 75 when busy (line 1 names the
  holder), and 69 when missing (line 1 says why). It only reads. It takes no lock.
  - Free means go-ios sees the phone on USB, and WebDriverAgent either answers at `IPHONE_WDA` (default
    `http://127.0.0.1:8100`), or is installed on the phone (`com.ryha.wda.xctrunner`).
  - The busy and not-on-USB states come from iFizBox's `tools/ui-15.sh state`.
- `runner.toml`: `[run.tools.iphone15]` with `check = "scripts/iphone-tool.sh"`, `label = "iPhone 15 Pro"`,
  `connect = "Plug the iPhone 15 Pro into the desktop's USB and wake it"`, and a `description` that points at
  `scripts/iphone-check.sh`, `docs/iphone.md` and `docs/checks.md`.
- `docs/iphone.md`: new section `## The phone as a shared tool`, after `## Who runs it`. It explains the exit codes,
  the shared lock, `IPHONE_ME` for an agent that holds the phone, and the settings.

## Decisions

- The check reuses `ui-15.sh`'s state. So there is one lock for lumen and iFizBox, with one 30-minute stale rule.
- "WebDriverAgent answers" counts as free, and so does "installed, so it starts on first use". WebDriverAgent runs
  only while someone has brought it up. A free, idle phone would otherwise show as missing.
- The check takes no lock, so a status look cannot hold the phone.

## Checks run

- The real phone on 2026-12-14: exit 75, line 1 `B662b`. An iFizBox task held the lock.
- A stub `ui-15.sh` that reports free, with WebDriverAgent up: exit 0, `free (WebDriverAgent answers)`.
- The same stub, with the WebDriverAgent address unreachable: exit 0, `free (WebDriverAgent installed, starts on first
  use)`. The `ios apps` listing included `com.ryha.wda.xctrunner`.
- The same stub with a fake UDID: exit 69, `go-ios could not list the phone's apps`.
- `IPHONE_UI=/nonexistent`: exit 69.
- `runner.toml` parses with `tomllib`.

## Hiccups

- One edit to `scripts/iphone-tool.sh` was made with `sed -i`, not the edit tool. It set the WebDriverAgent address
  from `IPHONE_WDA`. It was checked by reading the file.

## Not verified

- `agent-runner status` listing `iphone15` as free. The runner runs a tool's check in the main checkout, so the tool
  appears only after this branch merges. The phone was also held by iFizBox's `B662b` throughout.
- The free path on the real phone. It was run only with a stub for the lock state.
- `docs/checks.md` does not exist yet. T44 writes it, so the links to it are not yet live.
