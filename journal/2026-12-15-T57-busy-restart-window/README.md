# T57: the busy-computer restart (F54a) in the app window, against the Test host

Date: 2026-12-15. Branch `task/T57`.

F54a checked the restart only with `lumen live-check`, which has no window. This runs the app window path too: the "starting it again" status in the App shell (shell/mod.rs), then the restart. No code changed. Only this journal and docs/checks.md changed.

## What was done

- [restart-window.sh](restart-window.sh) starts its own Test host, as container `lumen-test-host-t57` on port 62989.
- It pairs a fresh identity with `lumen live-check --config` in a scratch XDG_CONFIG_HOME. The PIN was not printed.
- It runs `lumen connect 127.0.0.1:62989` (release build, `LUMEN_LOG=info`) in a headless sway. The sway output is 1280x720, with its own XDG_RUNTIME_DIR and Wayland socket, so this desktop was not touched. lumen runs in a systemd user scope.
- After 10 s it loads the computer for 6 s, the way the Audio check does with `BUSY_TARGET=all` (T51, F54a). Every lumen thread is pinned to the last CPU, and the scope's CPU weight is 1. Twenty busy loops at CPU weight 10000 run on that CPU beside it. Then lumen gets its CPUs and weight back.
- grim takes screenshots before the busy stretch. After it, grim takes 80 of them as fast as it can, about 0.1 to 0.25 s apart (14 s in run 2). Then one more 6 s later.
- At the end everything stopped: lumen, sway, and the Test host through `down.sh`, which kept the container state.

## Runs

- Run 1 took screenshots every 0.6 s. Run 2 took dense screenshots. Both passed the same way.
- Run 2's log lines, verbatim:

```
2026-12-15T16:42:39.552809Z  INFO lumen_app::shell: setting up the Stream width=1280 height=720 rotation=None
2026-12-15T16:42:55.601694Z  WARN lumen_proto::control: the control stream was not served (lumen got no CPU time) seconds=5.992392063140869
2026-12-15T16:42:57.602543Z  WARN lumen_proto::control: the Host stopped answering after lumen got no CPU time: the Stream is lost stalled_seconds=5.992392063140869
2026-12-15T16:42:57.609094Z  INFO lumen_app::shell: setting up the Stream width=1280 height=720 rotation=None
2026-12-15T16:42:57.609106Z  INFO lumen_app::shell: the Host dropped the Stream while this computer was busy; starting it again
2026-12-15T16:42:57.661702Z  INFO lumen_app::session: asking the Host for the video codec=H.264 chroma="4:4:4"
```

- Run 1 had the same lines:

```
2026-12-15T16:40:41.319988Z  WARN lumen_proto::control: the control stream was not served (lumen got no CPU time) seconds=5.990823268890381
2026-12-15T16:40:43.320951Z  WARN lumen_proto::control: the Host stopped answering after lumen got no CPU time: the Stream is lost stalled_seconds=5.990823268890381
2026-12-15T16:40:43.324351Z  INFO lumen_app::shell: setting up the Stream width=1280 height=720 rotation=None
2026-12-15T16:40:43.324534Z  INFO lumen_app::shell: the Host dropped the Stream while this computer was busy; starting it again
```

  The stall was 5.99 s. The restart came at 16:40:43.32, 2 s after the busy stretch ended. The first new picture was decoded about 0.5 s later.

## Screenshots

- [1-before.png](1-before.png): the Test host's xterm and xclock, before the busy stretch.
- [2-restarting.png](2-restarting.png): 16:42:57.77, 0.16 s after the restart. The status box at the top left reads "This computer was too busy and the Host dropped the Stream: starting it again…". It is still fading in, faint, and wrapped to about 170 px. The top-left corner at 3x is [2-restarting-zoom.png](2-restarting-zoom.png).
- The next screenshot, at 57.91, no longer has the status. It is replaced once the new Stream starts, so it was on screen for about 0.3 s.
- [3-back.png](3-back.png): 20.5 s after the busy stretch. The picture is back. The xclock's second hand has moved: the 81 screenshots after the busy stretch hold 29 different pictures, changing about once a second as the clock ticks, so the picture is live (only this last one is kept here). lumen is still running, at the same 1280x720 size.

## Result

- The check passes. lumen says it is starting the Stream again, in the log and in the window, and the picture comes back.
- Finding: the message is on screen for only about 0.3 s, still fading in, so a person can hardly read it. Filed as a follow-up: B21.

## What failed along the way

- The script as run appended `resolution`, `fps` and `audio = false` to the end of lumen.toml. They landed inside the last `[[hosts]]` table, so lumen ignored them. That line was taken out of the kept script afterwards. The Stream followed the 1280x720 window anyway and asked for 60 fps.
- Audio was on and failed to open: ALSA said "Host is down", because the scratch XDG_RUNTIME_DIR hides PipeWire. No sound played. This did no harm to the check.

## Not verified

- Apollo. Agents must not start the windows-vm container, and the Test host is Sunshine.
- X11, and Windows or macOS windows. Only a headless sway on Wayland was used, not a real desktop session.
- A real busy computer. The busy stretch was a starved cgroup on one CPU.
- Sound coming back in the window. Audio could not open in the scratch runtime dir. The Audio check (scripts/audio-check.sh, `BUSY_TARGET=all`) checks sound after the restart without a window (F54a).
