# R69 app use after 122 landed changes

An App user pass on the desktop client (headless sway), started with scripts/app-user.sh. The Client was run against the Test host and the Apollo test host.

## Tried

- First start (fresh), Add by address, Pairing with the PIN, Stream.
- Typing a command, drag-selecting text and dragging a window on the Host.
- On the Apollo test host: opened Notepad and resized the window.
- Fullscreen Key combo from the Host list.
- Window half during a Stream: on the Test host, letterboxed and undistorted at 1080x960 as asked.
- Stats overlay, Cheat sheet, End Stream combo.
- Test host stopped: connect alert, Look again showed Offline with Wake, Wake sent, Host started again and the row went online by itself.
- Host restart mid-Stream: the Stream reconnected and typing worked.
- Paste as typing: ASCII worked. A non-ASCII character (é) in xterm on the Linux Test host cleared the line and ran what remained. Sunshine types non-ASCII with Ctrl+Shift+U then Enter, so the line clearing and Enter are worth knowing.
- Settings: Codec HEVC was refused (the Test host has none). Codec set back, with Colour 4:2:0 and Resolution 1280x720: streamed, hardware decoded.
- The Test host forgot every paired device (`host forget`). The row read "No longer knows this device", offered Pair, and moved to Found nearby; My computers read "None yet". That is B48's design. Pair opened the Pairing sheet (cancelled there).
- Apollo test host (0.4.6): Desktop streamed. A resize to half the screen relaunched at 960x1080 with a tall Virtual display; taskbar apps stayed open. End Stream returned to the Host list. Apollo was shut down with down.sh afterwards.

## Seen

- Apollo test host: Notepad and File Explorer opened on the VM's other screen, so no text was typed in Notepad. This is a quirk of the VM's two screens and was not traced to lumen.
- Apollo test host: the next Host display Key combo did nothing visible. The log shows the Host has no display list (404).
- Minor: the "Wake sent" message stays after the computer is back online.
- B58 (already open, parked): "Key combo prefix: As in input.toml" on a first start. Noted there, not filed again.

## Filed

- B121: after a failed connect to a stopped computer, the row stays online with no Wake until Look again.
- B122: the Cannot Connect alert shows raw technical text (the reqwest error chain, "RTSP: ... HEVC codec") with no advice.
- B123: a connect refused after launch leaves the app running on the Host. The row's words ("streaming to someone" for any open app) were already parked as B54, so B123 covers only closing the app.

## Not verified

- iPhone, iPad, Android and macOS/Windows paths in the changed files (home indicator, portrait on phones, VideoToolbox, iphone-check.sh, CI). This pass used the desktop app only.
- Window state (F84): the App user deletes its settings on stop, and scripts/window-remembered-check.sh is CI-only on macOS (T172 covers macOS and Windows).
- Sound (the headless session has no audio device), Clipboard sync with the Apollo test host, and Apollo's Virtual display app.
- scripts/network-drop-check.sh and scripts/wake-vm-check.sh were not run.
