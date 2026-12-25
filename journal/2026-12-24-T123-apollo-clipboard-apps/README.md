# T123 App use on the Apollo test host: Host-to-client clipboard copy and multi-app lists

## What was done

- No code changed. R63 skipped two checks, because its app user (`scripts/app-user.sh`) only reaches the Test host
  (Sunshine, one app, no Clipboard sync). This task ran the real lumen app (release build of main as of this branch)
  in the same kind of headless sway, paired with the Apollo test host (Apollo 0.4.6, `scripts/apollo-host/up.sh`,
  then `down.sh` at the end).
- How: a scratch copy of `scripts/app-user.sh`, not committed. It pairs with Apollo through `lumen live-check`
  plus `scripts/apollo-host/pin.sh` (Client name `lumen-t123`). It runs lumen without the pasta network namespace,
  because the Apollo bridge address (172.17.0.x) is not reachable from it. lumen's config had only the Apollo Host,
  with LAN and Tailscale searches off. A follow-up (T124) is filed to add this to `scripts/app-user.sh`, so later app-use tasks can do it with a script.
- Multi-app lists: PASS.
  - The Host's "..." menu, App drop-down, listed three apps: "Desktop (default)", "Steam Big Picture", "Virtual Display".
  - Picked Virtual Display, closed the menu, reopened it: the choice was kept.
  - Connect: the Stream started (1920x1080, software decoding). Apollo's log said "Session resuming for app [Virtual Display]".
  - Apollo's Virtual Display app adds a virtual Host display beside the VM's own (Apollo's doing, not lumen's), so
    the Host desktop had two. Notepad later opened on the one that was not streamed.
- Host-to-client clipboard copy: FAIL on Wayland (sway).
  - In the Stream, opened Notepad from the Host's taskbar search. Its window was on the other Host display, out of
    sight, but it had the keyboard, so the keys went to it blind: typed "copied on the host 7731", Ctrl+A, Ctrl+C.
    The Host clipboard held that text (read with Get-Clipboard in the console session through a scheduled task).
  - Moved sway's focus to an empty workspace, as a person switching to another app.
  - lumen did fetch. Its debug log shows "host clipboard request set=false" and no "could not read the Host clipboard" line.
    A curl GET of `/actions/clipboard` with the same Client identity returned the text with HTTP 200.
  - But the local clipboard stayed empty (wl-paste: "Nothing is copied").
  - Cause: lumen fetches on focus loss (`crates/lumen-app/src/shell/stream_input.rs`, `WindowEvent::Focused(false)`) and sets
    the local clipboard when the reply comes, when the window no longer has keyboard focus. smithay-clipboard 0.7.3, which
    egui-winit uses on Wayland, drops a store silently when the seat has no keyboard focus (`src/state.rs` line 116,
    `if !seat.has_focus`). Wayland lets only a focused client set the selection. So on Wayland, Host-to-client copy never lands.
  - X11, Windows and macOS were not tried. Filed as a bug (see the task list below).
- Client-to-Host direction (extra, cheap): put "from the client 4242" in the local clipboard, then gave lumen focus again.
  lumen sent it ("set=true" in the log), and Apollo's clipboard returned it. PASS.

## What failed along the way

- The first try at the fetch, at info log level, showed nothing in lumen's log. Restarted with `LUMEN_LOG=debug`
  (lumen takes only plain levels: error, info, debug, trace) to see the request. The restart paired a second Client
  (Apollo named it `lumen-t123 (2)`), hence two Clients to unpair. The Host clipboard still held the Notepad text,
  so the second session only had to move focus away.

## Not verified

- Host-to-client copy on X11, Windows, macOS, iOS and Android: no such session here. The bug is Wayland-specific by its cause.
- Steam Big Picture and Desktop as launched apps: only Virtual Display was launched.
- Clipboard sync with Apollo's permissions withheld.

## Left in place

- Apollo test host stopped (`down.sh`).
- Both `lumen-t123` Clients unpaired through `/api/clients/unpair`. Apollo still lists `lumen-t116-a`, `lumen-live-check`,
  `lumen-live-check (2)` and `lumen-live-check (3)`. This task did not make them.
- Notepad closed.
- Scratch scripts and screenshots are in the session scratchpad only.
- No PINs, keys or certificates recorded here.

## Follow-ups filed

- B82: Host-to-client copy never lands on Wayland (Clipboard sync, `crates/lumen-app/src/shell/stream_input.rs`).
- T124: the app user can stream from the Apollo test host (`scripts/app-user.sh`, `docs/test-host.md`).
