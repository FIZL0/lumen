# T137 Host-to-client copy on X11: checked on this desktop

## Result

Passed. No fix is queued. Text copied in Notepad on the Apollo test host reaches the local clipboard on X11, after
Ctrl+C and after a focus loss alone. On X11 the fetch on focus loss works by itself, unlike on Wayland (B82).

## What was done

- `scripts/app-user.sh`, two settings for `start`:
  - `APP_USER_X11=1`: sway starts Xwayland. lumen runs without `WAYLAND_DISPLAY` and with sway's `DISPLAY`, so its
    window is an X11 window.
  - `LUMEN_LOG` is passed through. The default stays `info`. `debug` was needed for the clipboard log lines.
- Run: `scripts/apollo-host/up.sh`, then `LUMEN_LOG=debug APP_USER_X11=1 scripts/app-user.sh start apollo`. Virtual
  display was set to Off for the Host in its Host details sheet, so Notepad opened on the streamed display.
- `swaymsg get_tree` showed lumen's window with shell "xwayland" and an X11 window id.
- xclip 0.13 read display :1 of the nested sway. It is not installed here; the Arch package was unpacked in the
  scratchpad.

## Checks

1. Ctrl+C. The clipboard was empty before. In Notepad on the Host, typed "copied on x11 host 4471", Ctrl+A, Ctrl+C.
   After 1.5 s, with lumen still focused, `xclip -o -selection clipboard` gave "copied on x11 host 4471". Then
   `swaymsg workspace 2` at 00:40:04.536 UTC (lumen not focused). xclip still gave that line.
2. Focus loss alone. This went beyond the brief: in check 1 the fetch after Ctrl+C had already delivered the text, so
   this check isolated the focus-loss fetch. Typed "menu copy on x11 9035" and selected it. Copied with Notepad's
   Edit > Copy by mouse, so no copy key combo. Before leaving, xclip still gave the old line. After
   `swaymsg workspace 2` at 00:40:20.264, xclip gave "menu copy on x11 9035".

Log lines from `target/app-user/lumen.log`:

```
2026-12-26T00:40:03.166414Z DEBUG lumen_proto::http: host clipboard request set=false   (after Ctrl+C)
2026-12-26T00:40:04.549887Z DEBUG lumen_proto::http: host clipboard request set=false   (focus loss)
2026-12-26T00:40:20.265951Z DEBUG lumen_proto::http: host clipboard request set=false   (focus loss, menu copy)
```

Script regression: `start` with the Test host, with `APP_USER_X11=1` (shell "xwayland") and without it (shell
"xdg_shell"). Both opened lumen and showed the Stream.

## What failed along the way

- The first `start apollo` failed. Apollo did not take the PIN within 60 s. Its log said "Pair attempt failed due to
  Out of order call to getservercert" once. The same command worked the second time. The cause was not found.
- Right after that pairing Apollo restarted itself, and serverinfo took over 2 s. So the Host list said Offline until
  Look again.
- The first "notepad" typed in the Host's search box arrived as "notepppad". Later typing was exact. The desktop's
  load was above 20. The cause was not looked into.

## Not verified

- A standalone X server with a real window manager. This was sway's Xwayland.
- A clipboard manager on X11.
- What happens to the text after lumen quits.

## Left in place

- Nothing. windows-vm was already running when the task started (nobody held the Apollo tool; the runner said free).
  It was stopped with `down.sh`.
- Client `lumen-app-user` unpaired. Notepad closed without saving.
