# T87: agent-runner's app user for lumen (2026-12-21)

Done: `[app_user]` in runner.toml, `scripts/app-user.sh` (start, input, shot, stop), and the shared parts of
`scripts/desktop-check.sh` moved to `scripts/desktop-check/session.sh`. `vkbd.py` can stay running and read
steps from a pipe; it knows key names, `key:COMBO` and `type:TEXT`, and sends modifiers.

## What was done

- `[app_user]` in runner.toml.
- `scripts/app-user.sh`: start, input, shot and stop, all listed by `scripts/app-user.sh help`.
- Shared parts moved from `scripts/desktop-check.sh` to `scripts/desktop-check/session.sh`.
- `scripts/desktop-check/vkbd.py` can stay running and read steps from a pipe, knows key names, `key:COMBO`
  and `type:TEXT`, and sends modifiers.

## Decisions

- systemd user service rather than pid files: stop is certain, the 3 h limit holds, and it also cleans up if a
  session dies.
- pasta network namespace rather than only turning the searches off in Settings, because an app user may turn
  them on.
- every/tokens left at agent-runner's defaults (20 changes, 400,000 tokens).

## What failed on the way

- The task was first blocked: agent-runner 0.130.0 had no app_user; 0.133.0 does.
- The first run typed "hello" for "Hello", and Ctrl+A typed an a, because of the missing modifiers. The same
  cause made desktop-check's Wayland shortcut lines prove nothing (0 of 3 with the old vkbd.py, 3 of 3 with the
  fixed one).

## Checked

By the commands alone, looking at each screenshot:

- start (26 s with a build); the Host list shows the Test host online.
- Click Add by address, type "Hello, World_1:~", Ctrl+A and retype, Esc closes it.
- Settings opens.
- A Stream opened by click, a command typed in the Host's terminal and run, its window dragged, stats Key
  combo, Ctrl+Alt+Shift+Q back to the Host list.
- Bad steps and a second start are refused with exit 1.
- stop (also twice) leaves no container, service, runtime folder or listening port.
- Nothing opened on the person's desktop (window list looked at while it ran).
- In lumen's network namespace: only lo; 1.1.1.1 and this desktop's own port 47989 refuse to connect.
- A 453-character text arrives whole; Shift held with `down:` selects.
- With Local network, Tailscale and Play sound turned on in Settings, "Look again" found no other Host, and a
  Stream logged that there is no audio device.
- The test gate passed.
- desktop-check.sh run twice after the change: everything passes on Wayland and Xvfb, and 6 Xwayland lines fail
  both times, so it ends with exit 1. These lines passed before only because the shortcuts could not fire; filed
  as T88. In the first run the Xvfb "no grab" control also failed once (the X server dropped the connection while
  starting, with the test gate running beside it); it passed in the second.

## Not verified

- An actual app-use pass by agent-runner (it queues those itself after the merge).
- Why Xwayland fails: that sway lacks the protocol for it is a likely cause, not proven (T88).
- The 3-hour limit was seen set on the service, not waited for.
