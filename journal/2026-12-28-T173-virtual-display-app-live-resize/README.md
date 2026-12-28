# T173: live resize with Apollo's Virtual Display app on a real Apollo Host

Result: 3 of 4 cases pass. The setting-off case fails; it is filed as B119. No product code changed.

Setup: the Apollo test host (Apollo 0.4.6, windows-vm), started with `scripts/apollo-host/up.sh`. lumen was the build of this branch at main d75d45c4, run with `LUMEN_LOG=debug scripts/app-user.sh start apollo`. Each case: pick the app in Host details, Connect, wait about 9 s, shoot at 1920x1080, run `scripts/app-user.sh window half` (the window becomes 960x1080), then shoot for about 10 s. In the after shots only the left half of the picture is lumen's window; the right half is the empty screen. Portrait mode was at its default, Follow device.

## Results

| # | Virtual display | App | Result | Pictures |
|---|---|---|---|---|
| 1 | On (default) | Virtual Display (built-in) | PASS | 1-setting-on-before.jpg, 1-setting-on-after.jpg |
| 2 | Off | Virtual Display (built-in) | FAIL (B119) | 2-setting-off-before.jpg, 2-setting-off-after-FAIL.jpg |
| 3 | Off | Desktop | PASS | 3-desktop-off-before.jpg, 3-desktop-off-after.jpg |
| 4 | Off | Desktop, with the built-in app left running | PASS | 4-desktop-asked-before.jpg, 4-desktop-asked-after.jpg |

Case 1: lumen logged /cancel then /launch, and the Stream asked for 960x1080. The picture filled the window, with no bars and no line in any shot. The first shot about 3 s after the resize is still black: the picture had not come yet.

Case 2: lumen did relaunch the app (/cancel, /launch), and no line showed. But lumen asked for 1080x960, so the sides were swapped. The picture was wide, with black bars above and below in the 960x1080 window, and the bars stayed. This is the bug.

Case 3: lumen resumed (/resume, no /cancel), and no line showed. The bars before and after are expected: the VM's own screen is not 16:9 and keeps its shape. It also asked for 1080x960, which is right here because a physical screen stays wide.

Case 4: this is the live check of B115. T175 (live check of B115) is answered by case 4, so it needs no separate run. See "How case 4 was set up" below. lumen logged /resume on connect, then "the Host's app stays open and keeps the Virtual display's shape", then /resume. The picture had black bars, and the line "To get the new shape, close the app and open it again." showed at the top left in the first 4 of 8 shots, taken 1.2 s apart (one is kept here).

## Cause of B119

Read in the code, not proven by a fix. `launch_stream` in `crates/lumen-app/src/shell/stream.rs` gets its strategy from `Strategy::for_host(info, virtual_display)` in `crates/lumen-app/src/portrait.rs`, and that uses lumen's setting only. With the setting off it gives `RotateLocally`. With Follow device that makes `shown_orientation` Landscape, and `plan` then swaps the sides of a tall size.

B114 fixed only `SizeChange::choose`. Its journal named the Portrait mode gap, but not that this breaks a plain resize to a tall window.

## How case 4 was set up

lumen's End Stream always closes the app (/cancel), and `live-check` cannot pick an app. So to leave the built-in app running, lumen was killed (SIGKILL) in the middle of a Stream, as a crash would. Then lumen was opened again by hand in the same headless sway, with the same config. The marker file that `app-user.sh` leaves for "ended" was removed first. `lumen-reopened.log` is that second lumen. Its last lines (Broken pipe, event loop error) come only from the sway being stopped.

Trying an unpaired `http` serverinfo on port 27989 did not help. It said `currentgame 0` and SERVER_FREE while the app ran, so it does not show whether an app runs. The proof is that Connect used /resume, and the picture was the Virtual display's.

Afterwards the app was closed with End Stream, `scripts/app-user.sh stop` unpaired the Client `lumen-app-user`, and windows-vm was stopped with `scripts/apollo-host/down.sh`. It was stopped before the run too.

## Logs

`lumen.log` holds cases 1 to 3, and at its end the /launch at 08:02:05 that left the app running for case 4. `lumen-reopened.log` holds the rest of case 4. The logs do not name the app: which one was picked was seen in Host details. Both have the touch tick, frame time and hyper_util lines left out.

## Not verified

- Resizes to other shapes (tall and short windows).
- Portrait mode set to Always or Off, with the built-in app.
- A real phone being turned.
- The cause of B119, by a fix. The bug's text has its offline test and its live check.
- The offline tests were not run by hand. No code changed; the merge gate runs them.
