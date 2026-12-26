# T140: lumen --lab on Windows and macOS

Outcome: `lumen --lab` works on real Windows and real macOS. On GitHub's CI machines (Windows Server 2025, and macOS 26
on Apple Silicon) both windows open in the Desktop and the Phone layout, the Fake Host shows on the Host list, and all
6 lab tests pass (pairing and Streams). Under Wine on this desktop every part of the Windows build was also clicked
through. The MacBook Air did not answer ssh in any try, so a hands-on pass on it is a note on T75a.

Follow-ups: B89 (quitting waits forever on a network task that never yields, seen under Wine only), B90 (a console
window opens beside the app on Windows), T37 reopened (GitHub starts CI jobs again), and the note on T75a.

## On real Windows and macOS (GitHub CI)

- New: the CI workflow's `lab_only` input and its "UI lab" job, with scripts/lab-run.sh. It runs the lab's tests, then
  opens `lumen --lab` in each layout with one Fake Host in lab.toml and pictures the screen after 20 s.
- Start it: `gh workflow run ci.yml -R FIZL0/lumen --ref main -f lab_only=true`. Pictures: the lab-run-* artifacts.
- Run 51880378707, 2026-12-26 UTC: both jobs green. 6 of 6 tests on each, the one that hangs under Wine too.
- GitHub had refused every job over billing (T37, last tried 2026-12-18). It starts them now; the repo is public.
- Pictures: ci-windows-desktop.png, ci-windows-phone.png, ci-macos-both-layouts.png. The CI screen is only 1024 x 768,
  so the windows overlap and the Phone window is cut off at the bottom.

## Under Wine

Built lumen.exe for x86_64-pc-windows-gnu, as a debug build, cross-compiled and linked on this desktop. First with
`--no-default-features`, which opens fine. Then with FFmpeg: FFMPEG_DIR pointed at a folder made from BtbN's
ffmpeg-n8.1-latest-win64-lgpl-shared-8.1 include and lib, with the d3d11.h, d3d12.h, d3d12sdklayers.h,
d3d12video.h and initguid.h stubs that scripts/check-targets.sh uses. WINEPATH pointed at its bin folder.

It ran in a throwaway WINEPREFIX, inside a headless sway with its own XDG_RUNTIME_DIR and WLR_BACKENDS=headless.
It ran in Wine's own virtual desktop, started with `wine explorer /desktop=lab,1920x1080 lumen.exe --lab`. The mouse
and keys came from scripts/desktop-check/vpointer.py and vkbd.py. Pictures came from grim. A small Win32 program read
the real window sizes. Graphics went through this desktop's GPU, via Wine's Vulkan.

Checked, and passed:

- Both windows open. The app is 1280 x 800 and the Lab window 440 x 820 (Win32 read them).
- A Fake Host added shows under Found nearby.
- A Sunshine Fake Host paired with "Type lumen's PIN".
- The Stream shows the test pattern. D3D11VA is refused under Wine, so FFmpeg decodes in software.
- In the Phone layout during a Stream, the client area is exactly 393 x 852 and does not resize.
- A mouse drag from the left edge opens the Edge menu. End Stream asks for its confirm.
- The phone Host list. An Apollo Fake Host paired with its one-time PIN. Its Stream is upright and fills the phone window.
- File a task, with a stand-in runner (LUMEN_LAB_AGENT_RUNNER, a small .exe that writes its arguments down). Nothing was
  filed. Text with quotes, & and % arrived whole, and the picture was saved and right.
- Switching back to Desktop works. Closing the Lab window ends lumen.
- After a restart, both Hosts are there, paired, at the same addresses.
- Turning a Fake Host off during a Stream: the app says "The Host stopped answering ... reconnecting".
- The lab's files are in %APPDATA%\lumen-lab\config on Windows (lab.toml, app\, hosts\, pictures\).

Unit tests: `cargo test -p lumen-app --test lab`, built for Windows and run under wine. 5 of 6 passed, run once each.
`a_host_added_paired_connects_straight_away_and_is_kept_in_the_labs_own_files` hung in most runs. It passed in 1 of 3 repeats,
so all its own checks can pass; the hang comes after them.

## How to repeat it

1. Build lumen.exe for x86_64-pc-windows-gnu with FFMPEG_DIR and WINEPATH as above. For the no-FFmpeg build, use
   `--no-default-features`.
2. Make a throwaway WINEPREFIX. Start a headless sway with its own XDG_RUNTIME_DIR and WLR_BACKENDS=headless.
3. In that sway, run `wine explorer /desktop=lab,1920x1080 lumen.exe --lab`.
4. Drive it with scripts/desktop-check/vpointer.py and vkbd.py. Take pictures with grim.
5. For the Phone layout, pick it in the Lab window's Layout.
6. For the test, build `cargo test -p lumen-app --test lab` for x86_64-pc-windows-gnu and run it under wine. Expect the
   hang under Findings.

## Findings

- The quit hang (B89). A Stream's video and audio receive tasks spin in UdpSocket::recv, which keeps returning
  WouldBlock. Under Wine, once the Host's UDP port is closed, the connected UDP socket gets an FD_CLOSE event. A bare C
  program showed it from WSAEnumNetworkEvents, though Winsock documents that only for connection-oriented sockets.
  recv then gives WSAEWOULDBLOCK. mio turns that flag into "read closed", which tokio never clears, so its recv loop
  never waits. The last step is read from the mio 1.2.6 and tokio 1.54.1 source; it was not traced. The tokio
  runtime waits for these tasks after the test body is done, so the test hangs.
- The app shows the same under Wine. After a Fake Host was turned off during a Stream, lumen was closed. The window went
  away, but lumen.exe was still running over 20 s later.
- Real Windows did not do this: the same test passed there, in the one CI run.
- A console window opens beside the app (B90). lumen.exe is a console program: PE subsystem 3, and crates/lumen-app
  has no windows_subsystem.
- The Phone layout's Stream size for a Sunshine Fake Host is 852 x 480, not upright. This is by design: crate::portrait
  uses Strategy::RotateLocally, and only an Apollo Fake Host with a Virtual display makes a tall desktop. So the
  392 x 852 to 400 x 864 figure in docs/ui-lab.md holds for Apollo only. docs/ui-lab.md now says so.

## Tried that failed

- Separate X11 windows in a floating sway: the Lab window showed a white area on its right. Win32 said its client area
  was the right 440 x 820, so sway and Wine disagreed. Wine's virtual desktop does not show it.
- Wine leaves stale pictures of moved windows on its virtual desktop. The pictures were taken after the windows settled.
- scripts/mac-tool.sh: tried four times over the session, and it exited 69 each time. The MacBook Air did not answer
  ssh, either asleep or off the network. No other Mac is reachable. Nothing on this Linux desktop runs a macOS app window.

## Decisions

- Wine, not the windows-vm. AGENTS.md allows the windows-vm only as the Apollo test host, so it was not used. Wine
  allows clicking through the lab here; CI then covered real Windows. The only Windows computer on the tailnet is a work
  laptop; it is offline and not for testing.
- Not waiting for the MacBook Air. CI covered macOS, and T75a already waits for that Mac, so clicking through the lab
  there went into T75a as a note.
- The CI job stays in the repo, as these are the two systems this machine cannot run. It starts only by hand.
- The hang is filed as B89 and not fixed here. This task changed no app code.

## Pictures

Named as they are in this folder:

- wine-desktop-paired.png: a paired Sunshine Fake Host in the Desktop layout.
- wine-desktop-stream.png: the Stream's test pattern.
- wine-phone-edge-menu.png: the Phone layout with the Edge menu open.
- wine-phone-apollo-stream-filed.png: the Phone layout with an Apollo Fake Host's Stream, from the File a task step.

## Follow-ups

- T75a: note added, with the lab check for the Mac (both windows open, a Fake Host added and paired, the test pattern,
  Phone 393 x 852 and back, Hosts kept after a restart; throwaway HOME, LUMEN_LAB_AGENT_RUNNER=/bin/echo, screenshots).
- B89 (low): on quit, give the tokio runtime a short time limit (shutdown_timeout), so a task that never yields cannot hold lumen open.
- B90 (low): build the Windows release as a windowed program, and attach to the parent console so terminal commands still print.
- C12 was dropped: filed under the wrong kind letter, and re-filed as B90.
- docs/ui-lab.md and docs/checks.md now say what Windows and macOS have and have not run.

## Not verified

- Clicking through the lab on real Windows or macOS: layout switch by hand, the PIN box, Edge menu, File a task. The
  tests cover pairing, Streams and the Edge menu's touch there; Wine covers the clicks for the Windows build.
- A real GPU on Windows (CI has none), D3D11VA, and high-DPI scaling on either.
- That real Windows never shows the receive spin behind B89: one passing run only.
- A Slow link under Windows by hand. Only the test that hangs at its end Streams over one.
