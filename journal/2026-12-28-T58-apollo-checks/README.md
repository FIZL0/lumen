# T58: the Apollo checks by hand, against the Apollo test host

Result: every open Apollo line in docs/checks.md passed on 2026-12-28, but two cases beside them failed. Clipboard
sync from a Host copy done without a Key combo, then coming back to the window, overwrites the Host's text (B127).
A freeze of about 25 s brings the Stream back on the Host's physical display, not the Virtual display (B128). The
shared windows-vm check that let another project use the VM during this run is filed as T185.

Date: 2026-12-28
Branch: task/T58

## Task

Run the Apollo group of docs/checks.md by hand: the checks that need an Apollo Host, and the iPhone checks that need
one (clipboard sync, Touch passthrough, one-time PIN pairing). Write each result into docs/checks.md.

## Setup

- Host: Apollo 0.4.6 test host in windows-vm, started with `scripts/apollo-host/up.sh`.
- Desktop: release build of this branch (no product code changed), `LUMEN_LOG=debug scripts/app-user.sh start apollo`:
  headless sway, Wayland, 1920x1080, H.264 4:4:4 with software decoding.
- Phone: iPhone 15 Pro, app built from this branch on Linux, over the LAN (APOLLO_HOST_BIND).

## Scripts in this folder

- `apollo.sh`: the Host's side: setup, conf, state, setclip, freeze, restart, teardown.
- `probe.ps1`: a window on the streamed display that writes to a file what Windows really got: typed text,
  clipboard, touch and mouse counts, its screens, and a ticking clock.
- `freeze.ps1`: suspends Apollo's process (NtSuspendProcess on sunshine.exe) for some seconds, then resumes it.
- `grant.sh`: gives a Client paired with a one-time PIN all permissions, as a normal Pairing gets.
- `paste.txt`: the text pasted in check 3.

## Desktop results

Times are UTC.

1. Host commands (F59): two commands set as server_cmd in Apollo's sunshine.conf, not clicked in its web page. The
   cheat sheet (Ctrl+Alt+Shift held) lists them as 1 and 2. 2 ran: Apollo logged "Executing server command:
   T58 second" and the command's file was written. host-commands-sheet.jpg
2. Clipboard sync (F12): this computer to the Host when focus comes back: right, with umlauts, Japanese and a check
   mark. Host to this computer by Ctrl+C and by Ctrl+X in the Stream: right. Copied on the Host without a Key combo,
   then leaving the window: does not arrive on Wayland (known, B82). New: coming back overwrites the Host's text
   with this computer's older text (bug a, B127).
3. Paste as typing (B44): paste.txt (231 characters: symbols, a tab, umlauts, Japanese, euro, emoji, 4 lines) three
   times, and a 3807-character, 60-line text once. The text in Windows was identical each time.
4. Restart Apollo mid-Stream (B46): Restart-Service at 19:47:56.5, done 19:47:57.5. lumen showed "The Host stopped
   answering (it restarted, or the network changed): reconnecting…". New /launch at 19:48:01.6, Stream started
   19:48:02.4, the clock in the picture ticking again by 19:48:05. restart.jpg
5. Freeze 25 s (B47): frozen 19:48:34.6 to 19:48:59.6. lumen noticed after 4 s and kept asking; /resume at
   19:48:59.6, picture live again by 19:49:02. But it showed the Host's 1280x800 physical display, not the Virtual
   display (bug b, B128). freeze.jpg
6. Video encryption (F24a): Apollo set to lan_encryption_mode = 2, which refuses a Client that does not encrypt.
   The picture came. Apollo's log has encryptionEnabled:7 (control, video, audio) and "Video encryption enabled".
   Everything after this ran encrypted, the phone too.
7. Virtual display follows the window (F10): windows of 960x1080, 608x1080, 700x320 and 1920x1080. Windows listed its
   Virtual display at exactly that size each time, and the picture filled the window.
8. Portrait (F11, T33): Ctrl+Alt+Shift+R mid-Stream gave 1080x1920; again gave 1920x1080. A Stream started in a tall
   window gave 608x1080 (the last picture in virtual-display-setting.jpg). The iPhone upright got 1178x2556.
   resize-and-portrait.jpg
9. A Host's own Virtual display setting (F48): Off in Host details: Windows had only its physical 1280x800 display,
   and the Stream showed it with black bars. On: a 1920x1080 Virtual display. Saved per Host in lumen.toml.
   virtual-display-setting.jpg. (A first try at On missed its click and was redone.)
10. Unpaired on Apollo, then Connect (B48): "Cannot Connect to ...: The computer no longer knows this device. Pair
    with it again to connect.", with Pair and Cancel. unpaired.jpg
11. One-time PIN with a dead first address (B69): lumen.toml was edited to put a documentation address that never
    answers before the real one. lumen was reopened, Pair, and a one-time PIN from otp.sh: "Paired with ...".
    otp-second-address.jpg

## iPhone results

iphone.jpg, left to right: Soft keyboard, Edge menu, Run question, Host text pasted, iOS paste question, last touch
run.

12. One-time PIN pairing (F46): typed with the Soft keyboard form, and paired. grant.sh gave the Client its
    permissions before the first Connect.
13. Soft keyboard (T32): "Hello from iPhone 15, it's (T58) @ 100%: ok? Grüße €" arrived identical. It was typed
    through WebDriverAgent into the Soft keyboard's text input.
14. Host commands in the Edge menu (F59): both listed. "Run “T58 first” on the Host?", Run, and the command ran.
15. Clipboard (F12, UIPasteboard): Host text fetched by Ctrl (sticky) + C, then Paste as typing typed it back
    identical, so it was in the phone's clipboard. Phone to Host: text copied outside lumen (by WebDriverAgent),
    then back to lumen. iOS asks "lumen would like to paste from ..."; after Allow Paste the Host had it.
16. Touch passthrough (F49): Apollo logged only touch packets, no mouse packets. The Windows window counted 16 touches
    for the last 16 taps. (Windows makes its own mouse clicks out of touches, so the probe counted those too.)

## Odd, not explained

The probe window (this check's own tool) hung once, about 20 s after the first touch taps, and Windows closed it
(exit 0xCFFFFFFF, no event logged). The Stream stayed live. Restarted, the probe took 20 more taps with no hang, so
nothing seen ties it to touch.

## What went wrong on the way

- windows-vm was in use by another project's task for the first 40 min (T185 is the follow-up), and the iPhone was
  busy for 5 min. T58 waited for both.
- A multi-line Windows Forms text box ignores Ctrl+A, so the first Ctrl+C test copied nothing.
- A first Virtual display On click missed; check 9 was redone.

## Bugs filed

- B127: check 2's Wayland clipboard overwrite (plan item, `clipboard.rs`).
- B128: check 5's freeze, where the Stream shows the physical display (`launch_or_resume.rs`, `shell/stream.rs`).
- T185: the shared windows-vm lock, so `tool.sh` answers busy while another project holds the VM.

## Put back

Apollo's sunshine.conf restored, both Clients unpaired, the VM's files and scheduled task deleted, LAN ports dropped,
VM stopped, and the phone's lock given back. lumen stays on the test phone with a saved Host that no longer knows it.

## Not verified

- Clicking the commands and the one-time PIN in Apollo's web page itself: the commands were set in its config file,
  and the PIN and permissions through its API.
- Clipboard sync on X11, and with Windows and macOS Clients, in this run.
- A finger on the phone: touches and keys went through WebDriverAgent.
- That the video packets on the wire are encrypted: no packet capture. The proof is that Apollo refuses unencrypted
  Clients in that mode, and its log.
- A real freeze (sleep, hang) of a Host, rather than a suspended process.
- Sound during these Streams.
- Virtual display with the phone turned: T177 did that.
