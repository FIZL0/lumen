# T93: Portrait notice on a live Apollo Host

Date: 2026-12-28. Result: passed. The Portrait notice showed in a live Stream from an Apollo Host whose
Virtual display driver was not ready. No product code changed.

The notice is the line over the Stream: "Portrait has no tall desktop here: the Host's virtual display driver
is not ready. Check it in Apollo."

## Setup

- Host: the Apollo test host, Apollo 0.4.6 in this desktop's windows-vm, started with
  `scripts/apollo-host/up.sh`.
- Client: a release build of this branch, run with `LUMEN_LOG=debug scripts/app-user.sh start apollo`
  (headless sway, 1920x1080). Virtual display on (the default).
- Driver state, made for real in the VM over ssh (the line is in docs/test-host.md), in PowerShell:
  `Stop-Service ApolloService; Disable-PnpDevice -InstanceId 'ROOT\DISPLAY\0000' -Confirm:$false; Start-Service ApolloService`
  The device is "SudoMaker Virtual Display Adapter". After about 12 s, serverinfo said
  VirtualDisplayDriverReady false. Enable-PnpDevice in place of Disable-PnpDevice put it back, and then it
  said true.
- serverinfo was asked as a paired Client over HTTPS (port 27984) with the Client's certificate and key
  (cfg/lumen/identity under $XDG_RUNTIME_DIR/lumen-app-user while app-user runs), and `?uniqueid=0123456789ABCDEF`.
  The Client had Permission 119480064 (all). By its source, Apollo always says true to a Client with no action permission (not tried).

## Results

Times are UTC. Screenshots were about 0.33 s apart, so the times are that exact. One run of each case.

| Case | What was done | Result |
|------|---------------|--------|
| Baseline | Driver ready. Ctrl+Alt+Shift+R (Portrait mode) in a Stream | Relaunched at 1080x1920, a real tall desktop. No notice in the log. PASS |
| 1 | Driver not ready. Portrait mode turned on in the middle of a wide Stream | No new Stream. The picture turned a quarter. The notice was at the top left from 20:16:14.04 to 20:16:20.12 (screenshot), gone at 20:16:20.45: about 6 s. Picture: journal/2026-12-21-T93-portrait-notice-apollo/notice-turned-mid-stream.jpg. PASS |
| 2 | Same Stream, turned wide, then tall again | The notice did not come back. It shows once a Stream. PASS |
| 3 | New Stream, turned tall at 20:17:34.3, then wide while the notice was up | Notice in the screenshot at 20:17:36.79, gone with the turn at 20:17:37.14. Timeline: journal/2026-12-21-T93-portrait-notice-apollo/turned-wide-timeline.jpg. PASS |
| 4 | Portrait mode set to Always in Settings. lumen's window 608x1080, then Connect | Logged at 20:18:12.94 at set-up. The notice was shown from 20:18:14.65 to 20:18:20.18 (the time started with the picture), gone at 20:18:20.51. One line, in the black bar above the picture. Pictures: journal/2026-12-21-T93-portrait-notice-apollo/notice-tall-window.jpg and tall-window-timeline.jpg. PASS |
| Control | Driver enabled again. Same as case 4 | Asked for 608x1080, a tall desktop. No new notice line in the log. PASS |

journal/2026-12-21-T93-portrait-notice-apollo/lumen.log has the session's set-up, notice, start, end, /launch
and /cancel lines; the rest of the log is left out. The notice's place in every screenshot of cases 1 and 2 is
in case-1-timeline.jpg and case-2-timeline.jpg, in the same folder.

## What went wrong

- The first try of case 3 did not stream. Ending the Stream took about 11 s: lumen sent /cancel three times,
  5 s apart, with "Ending the Stream..." on screen. The click for the new Stream came too early. Apollo's log
  shows "HDR revert failed for display \\.\DISPLAY1" just after the disconnect. It looks as if Apollo is slow
  to answer while it restores the physical display, but this was not proven. The wait was kept, and case 3
  was run again.
- Stopping the service while disabling the device worked at the first try. A later stop printed "Waiting for
  service to stop" for a while, then ended.

## Afterwards

- The driver was enabled again.
- lumen-app-user was unpaired with `scripts/app-user.sh stop`.
- windows-vm was stopped with `scripts/apollo-host/down.sh` (it was stopped before the run too).

## What the Apollo source says (read only, not run on a Host)

Read from Apollo v0.4.6 source:
- serverinfo's VirtualDisplayDriverReady is `vDisplayDriverStatus == OK` (src/nvhttp.cpp, about
  line 933). It is set only in the answer to a paired Client, and only if that Client has any
  action permission. Otherwise it always says true.
- VirtualDisplayCapable is always true on Windows, so the "cannot make a virtual display" text
  cannot come from Apollo 0.4.6 on Windows.
- The status comes from opening the SudoVDA driver device (src/process.cpp initVDisplayDriver,
  src/platform/windows/virtual_display.cpp openVDisplayDevice). It is tried up to 5 times when
  Apollo loads its apps, and again at launch only if the launch asks for a Virtual display, headless
  mode is on, the app is set to one, or there is no active display.

## Not verified

- The other text, "Portrait has no tall desktop here: this Host cannot make a virtual display". Apollo 0.4.6 on
  Windows always says VirtualDisplayCapable true, so this text cannot be reached on that Host.
- A restart notice covering the Portrait notice in a live Stream. Only unit tests cover it.
- A real phone held upright against such a Host. Only the offscreen pictures of F60a exist.
- A driver that fails by itself, rather than being disabled.
- X11, Windows and macOS.

## Earlier history (2026-12-21, blocked)

The check was first planned on 2026-12-21 and could not run. The T490 test bench was off the tailnet, and
there was no installed Apollo to use. The desktop's windows-vm was then banned. T116 (2026-12-24) lifted the
ban for the Apollo test host, which made this run possible on 2026-12-28.
