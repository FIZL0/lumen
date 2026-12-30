# lumen UX: screens and in-stream controls

Status: concept K1. Options A, B and C are published as a page (https://claude.ai/artifact/HJ8YsFfqySDGGccP5x48Kf,
source in `journal/2026-12-11-K1-ux-concept/concept.html`). Option A, Quiet stream, was picked on 2026-12-14. The app
was built on A from the desktop milestone (F10) on. The mock-ups on the page are hand drawn; code for part of A now exists (see
"Built and still to build (option A)" below).

## Shared by every option

- **Host list.** One row per Host, as a grouped list: My computers (paired Hosts), Found nearby, and Add by
  address. Discovery merges mDNS, Tailscale peers (F14) and added addresses, and dedupes them by uniqueid. A row
  shows its name and one plain line: the route lumen found it by, or Offline. Until the first search since launch
  ends, a saved Host says Looking… instead, and offers no Wake. An offline Host with a saved MAC address gets Wake,
  which works on a LAN only, and Host details says so. A Forgotten Host (one that answered 401) has an orange dot,
  reads No longer knows this device, and offers Pair. Its Host details and the failed-connect alert say it in plain words.
  After a Stream ends, also when the person ended it, lumen looks for that Host every 5 s until it answers, so its
  row turns online by itself (B45, B95: shell/look_again.rs, tests/host_look_again.rs).
- **Pairing.** The PIN is shown big and lumen chooses it, so nobody types it on the phone. Apollo also accepts a
  one-time code (OTP) when nobody sits at the Host. Cancel sends the unpair request.
- **Settings screen, in groups.** Opened with the gear on the Host list. Display (Resolution, Portrait, Frame
  rate, Scaling, Virtual display), Quality (Codec, Colour: 4:4:4 when able or 4:2:0 only, Automatic bitrate),
  Input (Touch, Input grab on desktop, Key combo prefix, Host key combos), Sound and clipboard, and Finding
  computers.
- **Stats overlay.** Three steps: off, one line (fps · ping · loss · decode ms), and full (adds codec, bitrate,
  Host ms and drops, and a line of per-stage times: the median ms over the last second of packets (first packet to
  whole frame), queue (waiting for the decoder), decode, copy (a hardware decoder's picture to CPU memory), redraw (waiting for the window to
  redraw), upload (to the GPU), present (rest of the redraw, incl. waiting for the window's surface), and how many
  decoded frames were replaced by a newer one before being shown; a stage nothing went through shows "–").
- **Slow link.** After 3 s of a picture that stands still because of loss, the Stream starts again at half its
  bitrate, repeated down to 2 Mbps. After a gap in the link (nothing lumen sends reaches the Host
  for a second or more, such as a Wi-Fi roam), lumen waits 8 s instead of 3 s, because the picture usually comes back
  by itself. The lower bitrate lasts for that Stream, also when the person chose the bitrate by hand. The setting
  itself does not change.
- **Toolkit.** egui on the existing wgpu presenter (F8), for the app screens and the overlays alike.

## Options

B and C were not picked and are kept for the record.

### A. Quiet stream (chosen)

Nothing is drawn over the desktop. Holding the prefix (Ctrl+Alt+Shift) for 0.5 s shows a cheat sheet of Key
combos. Letting go hides it.

- Phone: Trackpad mode by default. A Keyboard toolbar docked at the bottom while the Soft keyboard is hidden, whose keyboard button opens it. A three-finger tap also opens the keyboard.
  A toolbar with Esc, Tab, Ctrl, Shift, Alt, Super and the arrows, where modifiers stick until the next key. ⋯ opens
  your own combo buttons, Home to PrintScreen and F-keys. A swipe in from the left edge opens the action list.
- Files (build):
  - `crates/lumen-app/src/shell/ui/{hosts,pair,settings,look}.rs`
  - `crates/lumen-app/src/shell/overlay/{combo_sheet,stats,extra_keys,edge_menu}.rs`
  - `crates/lumen-app/src/shell/touch.rs` and `crates/lumen-app/src/mobile_keys.rs`
  - Actions and gestures from `lumen-input` (F6): `crates/lumen-input/src/gestures.rs`
- Trade-off: the least to build, and the desktop is never covered. A new user has to learn the prefix first. A
  one-time hint at the first Stream tells them.

### B. Connection bar

A slim bar slides down from the top centre when the pointer rests at the top edge, or on a phone when you swipe
down from the top. The prefix and cheat sheet still work as in A. The bar hides while Input grab is on, so the
pointer reaches the Host's top edge.

- Phone: the same toolbar and gestures as A. The bar takes the place of the edge menu.
- Files: A's files, plus `lumen-app/src/overlay/bar.rs` and the edge-hover logic.
- Trade-off: every action is visible and the pattern is familiar. But the top edge is where the Host keeps its
  panels, title bars and menu bar, so the bar gets in the way there. It is one more thing to build.

### C. Command palette

Prefix + Space opens a search over every lumen action, Key combo, Virtual display, display and setting. Holding
the prefix alone shows the most-used actions and their keys, so the palette is also the cheat sheet. On a phone,
a two-finger swipe down opens it as a sheet.

- Phone: the same toolbar and Trackpad mode as A. The palette takes the place of the edge menu. The sheet lists
  the main actions first, because typing on a phone is slow.
- Files: A's files, minus the separate cheat sheet, plus `lumen-app/src/overlay/palette.rs`.
  `lumen-input` needs a name and a description for every action so they can be searched (an addition to F6).
- Trade-off: one list serves desktop and phone, and it grows without layout work. But it is the most to build
  (a search field with focus and IME inside the Stream), and the common actions take an extra step.

## Recommendation: A

A keeps the desktop pixel for pixel. The README already makes the prefix the centre of control, and F6 builds
exactly that. A needs only the cheat sheet, the stats line and the phone toolbar on top of F6, which keeps F10
small. C can be added later behind prefix + Space once the action list grows past what one sheet holds, and
nothing in A would be thrown away for it.

## Built and still to build (option A)

Built:

- Source list on a computer (F78, concept K4 option A): at every window size, lumen's own screens
  take the 2012 Mac OS X look (`look::mac2012`), and the Host list becomes the source list at the left: MY COMPUTERS, FOUND
  NEARBY and SETTINGS (Stream, Keys, Clipboard, Finding computers). A click shows the chosen Host or setting in the
  pane on the right; a double click does what the Host's button does (Connect, Pair or Wake); Up and Down move through
  the list. In a window under 640 points wide the list and the pane show one at a time: the Source list narrows first
  (from 220 to 160 points, the pane keeps 480). A click on a Host or setting, or the gear, shows the pane, and the
  toolbar's "‹ List" button goes back; the chosen Host or setting stays while the window is resized, a double click
  still does what the Host's button does, and Search computers shows only with the list. With the list alone, lumen's
  message (e.g. "Paired with ...") is above it. If the chosen Host disappears, the list comes back. A pane under 388
  points wide also scrolls sideways. The toolbar has + (Add a computer), the gear (Settings), Wake when the chosen Host offers it, the title,
  and Search computers, which filters the list by name or address. The status bar has +, − (Forget, which asks
  first), the counts and Look again. A Host's pane has Connect, Pair or Wake, how it was found, its addresses, its
  Virtual display choice and Forget…; it has no app list and lumen does not launch apps from this screen. A Host
  with an App choice saved on this computer (by an earlier lumen, or in the UI lab's Phone layout) shows "Streams <app>" with Use Desktop, because Connect still uses that choice.
  The Settings panes are Stream (display, quality, sound), Keys (Key combo prefix, Input grab, Mouse when grabbed, Command key sends on a Mac, Touch, Host key combos),
  Clipboard and Finding computers. Add a computer, Forget and Pairing are sheets that drop from under the toolbar; the
  Connecting HUD, the connect alert and the Stream are as on phones. Phones, iPads at any window size and the UI lab's Phone layout
  keep the iOS 5 kit. Light and dark follow the system. Checked by pictures and a live run on Linux
  (journal/2026-12-28-F78-desktop-source-list); the Windows build under Wine; clicked through on GitHub's macOS
  (T187), not yet on real Windows, nor on a Retina Mac.
- Host list on phones, with discovery over LAN (mDNS), Tailscale and added addresses (F55, concept K3 option B): a grouped
  list of My computers, Found nearby and Add by address, with Add a computer behind + (it offers Pair, Pair with Apollo's one-time PIN, and Save without pairing). Each row has its name and
  one plain line. ⋯ or a long press opens Host details (on a computer, the Host's pane in the source list): Found by, the addresses, the Host's own Virtual display
  choice, Connect, Pair or Wake, Forget and Close. A tap on a row connects, pairs or wakes, as the row offers.
- Pairing sheet (F55, F64c; phones): a nav bar with the title and Cancel on the left, and no Cancel button at the bottom.
  The PIN lumen chose is shown in four boxes, with a spinner line, "Waiting for the computer…". The steps for
  Apollo's or Sunshine's web page are a grouped table, and the address row copies the address when tapped. A tap
  beside the sheet does nothing. On the very first pairing lumen makes its client certificate before it asks the
  Host to pair, because the Host refuses a PIN typed before that. Until then the boxes hold a grey skeleton and the
  line says "Making a PIN…" (`Pin::Making` in `shell/ui/pair.rs`, `UserEvent::PinReady`).
- Settings screen (F55, F64c; phones) in groups, as above. On a computer the settings are the source list's panes. ON/OFF switches. Short choices (Portrait, Scaling mode, Codec,
  Colour, Input grab, Mouse when grabbed, Command key sends) are segmented controls in their row. Long ones (Resolution, Frame rate, Touch, Key combo
  prefix) show their value and a chevron, and open a list of their own with a checkmark on the chosen one and a
  pointed back button, "Settings". Escape or Back goes from a list to Settings, then to the Host list. The settings
  are: Resolution (Follow window or fixed sizes), Portrait (Follow device, Off or Always; shown on phones too), Frame
  rate (Match this screen, 30, 60 or 120; 60 by default; Match this screen not on Android, as winit cannot read the
  refresh rate there), Scaling mode, Virtual display, Codec (Auto, H.264, HEVC or AV1) and Colour (4:4:4 when able
  or 4:2:0 only; F47), Automatic bitrate (or a slider when off, with a round knob and a value that can be typed),
  Touch, Input grab (desktop only), Mouse when grabbed (Absolute, the default, or Relative; desktop only: Absolute grabs only the keyboard, so the pointer can leave the window; Relative locks it to the window and sends how far the mouse moved; F89), Command key sends (Super, the default, or Ctrl; shown on a Mac, an iPad and an iPhone only; Ctrl sends Command to the Host as its Ctrl, so Cmd+C and Cmd+V copy and paste there; F91), Key combo prefix, Host key combos (a list of the person's own combos, each
  with its own page; F69), Clipboard sync, and Local network and Tailscale.
- Key combo cheat sheet, shown after the prefix is held for 0.5 s (`combo_sheet::HOLD`). It also lists the Host
  key combos, each with a digit: prefix + digit sends it. Digits count down from 0 (0, 9, 8...), so a combo keeps
  its digit on every Host unless a Host has many commands; digits bound to a Key combo or used by a Host command are skipped (F69).
- Fullscreen Key combo on desktop: it also works outside a Stream (Host list, pairing, connecting), the only Key
  combo that does. Ending a Stream leaves the window fullscreen or not, as it was, so the next Stream and the next
  run open the same way (F85; `is_fullscreen_combo` in `crates/lumen-app/src/shell/actions.rs`).
- Stats overlay in three steps: Off, One line, Full. Its Key combo or the three-finger swipe up (and the Stats row
  of the phone Edge menu) steps Off → One line → Full → Off. One line: fps · ping · drops · decode ms · latency,
  then the Stream's status (size, codec, decoder). Full: that line (drops included), then size · codec (decoder) ·
  the bitrate asked of the Host in Mbps · Host ms, then the status when it says something else. Before the Stream
  has started, the status line shows whatever the step. It shows drops where the concept said loss, and adds
  latency (`StatsLevel` and `overlay_lines` in `crates/lumen-app/src/stats.rs`, tests in
  `crates/lumen-app/tests/stats_overlay.rs`).
- Phone toolbar with Esc, Tab, Ctrl, Shift, Alt, Super and the arrows, where the modifiers latch: one full-width row
  44 points high on top of the Soft keyboard, scrolling sideways with momentum (a drag never presses a key),
  with the hide button fixed at the right end; it moves with the keyboard and rides down when it is hidden
  (B39) (`extra_keys.rs`, `mobile_keys.rs`).
- Trackpad mode: two-finger tap = right click, three-finger tap = show or hide the soft keyboard (it was the
  middle click; `three_finger_tap = "middle_click"` in the bindings file's `[gestures]` section brings that
  back), three-finger swipes = actions (`lumen-input` `gestures.rs`). Pinching zooms the picture and moving the
  pinching fingers pans it (Trackpad mode and Direct touch); Fit picture, or pinching back in, shows the whole
  picture again.
- Phone keyboard (F42, F74): while the Soft keyboard is hidden, the Keyboard toolbar stays docked at the bottom of
  the Stream screen, above the home indicator, and its keyboard button opens the keyboard. The round keyboard handle
  is gone (`KeyboardHandle` in `mobile_keys.rs` is no longer drawn). The ⋯ button on the toolbar opens the More
  keys as a second row of the same kind right above the first, scrolling by itself (B39): a button for each of
  the person's Host key combos (F69), one for each Key combo, then Home, End, PgUp, PgDn, Insert, Delete,
  PrintScreen and F1 to F12, with the
  latched modifiers applied to these keys (`extra_keys.rs`).
- Status bar (B135): on Android held sideways, the status bar is hidden during a Stream, and a swipe down from the top shows it for a moment. Held upright, the bar stays, and a desktop as tall as the screen is fitted below it (B147). On Android held upright, a Portrait desktop is also made to fit between the status bar and the docked Keyboard toolbar, so the taskbar shows (B146). On an iPhone held upright it is fitted the same way, clear of the Dynamic Island too (B153). On Android held sideways, the desktop ends above the docked Keyboard toolbar (B148b), and beside the navigation bar at the side when it has three buttons (B154); on an iPhone or iPad held sideways the desktop also ends above the docked Keyboard toolbar (B158), and keeps the screen's whole width.
- Edge menu (F43, F71): a swipe in from the left edge of the phone Stream screen opens a panel against that edge,
  the screen's full height and 300 points wide (at most 85% of the screen's width). It slides in from the left, and
  out the same way, over the dimmed Stream (F71; it was an iOS 5 action sheet from the bottom edge, F64e). It lists
  End Stream, Disconnect, Next display, Stats, Paste as typing, Ctrl+Alt+Del, Portrait and Fit picture, one to a row
  in both orientations, and Cancel, whether or not the person's bindings give each a Key combo. Disconnect goes
  back to the Host list but keeps the Host's app open, so the next Stream resumes it; End Stream also
  closes the app (F90). Disconnect runs at once, with no question, as nothing is lost. A tap on a row runs it and
  closes the menu; Cancel closes it, and so does a tap beside the panel. A tap on the panel between buttons does
  nothing. Rows scroll when they do not fit (B42); Cancel stays pinned at the bottom of the safe area, or just above
  the Soft keyboard. Rows stay clear of the Dynamic Island, home indicator and Soft keyboard, the panel's ground
  running under them. Under reduce motion it appears in place. A Touch gesture bound to Send Ctrl+Alt+Del, the Edge
  menu and the Key combo all send the same keys. Input grab and fullscreen are left out as on the ⋯ panel. A Host
  key combos section (F69) sits between lumen's actions and the Host commands; a combo there goes alone, latched
  modifiers dropped. The recogniser is `EdgeSwipe` in `shell/touch.rs`: a finger that starts within 20 points of
  the edge is held back from the trackpad until it moves 40 points right, and a tap or a drag or a second finger
  hands it on, so edge taps still reach the Host (`crates/lumen-app/src/shell/overlay/edge_menu.rs`, tests in
  `crates/lumen-app/tests/edge_menu.rs`, and the panel's in `tests/transitions.rs` and `tests/phone_layout.rs`).
  The swipe opened the old sheet on the iPhone 15 Pro (B42a). The panel is checked by pictures and offline tests;
  not yet on a phone. On Android the system Back opens the menu too, and Back again closes it (B139), because with
  gesture navigation Android takes the left-edge swipe as Back. In the End confirm, Back cancels. The code is in
  `shell/system_back.rs`, and its tests in `tests/android_back.rs`. Checked on the emulator, not yet on a real
  Android phone.
- Host permissions (F61): a notice for 6 seconds as the Stream's picture comes up, naming what the Host refuses
  (keyboard, mouse, touch, clipboard, with a direction where only one is refused). The Edge menu and the Key combo
  cheat sheet show the same line. Paste as typing is grey when the keyboard is refused, and by a Key combo or Touch
  gesture it says why (`crates/lumen-app/src/permissions.rs`).
- Pairing with Apollo's one-time PIN when nobody sits at the Host (F46): the link "Nobody there? Use Apollo's
  one-time PIN" on the pairing sheet swaps the PIN and steps for a two-field form in a grouped table, with the
  passphrase and the one-time PIN (F55, F64c), and pairs over the same address (`pair_otp.rs` in
  `crates/lumen-proto`, `shell/ui/pair.rs`). Checked against a real Apollo Host on the desktop
  (T52); not yet from a phone.
- Wake (F50, F55): an offline saved Host whose MAC address is saved shows a Wake pill on its row (on a computer, a Wake badge), and a Wake
  button in Host details (on a computer, the Wake button in the pane and the toolbar), where the note "Wake works on a LAN only" is. lumen saves the MAC the first time it Connects to
  the paired Host (only the HTTPS serverinfo gives it; pairing reads plain HTTP, which hides it), in lumen.toml as
  `mac` on the saved Host. Wake sends the magic packet (lumen-proto `wake`) to the LAN broadcast address and every
  known address of the Host; the Host list then says "Wake sent to NAME (Wake works on a LAN only). It shows as on here once it has started." After a Wake,
  lumen looks for that Host every 5 s until it answers, as it already does after a Stream, so no press of Look again is
  needed (`hosts.rs` `wake_host`, `shell/look_again.rs` `on_wake_sent`, `HostRow::offers_wake`, tests in
  `crates/lumen-app/tests/wake_row.rs`). Checked with simulated (`scripts/wake-check.sh`) and virtual (`scripts/wake-vm-check.sh`, T167) sleeping computers; not yet with a real one.
- Phone UI as a grouped list (F55), concept K3 option B, on phones: the Host list, the pairing sheet and the Settings screen
  restyled in egui, with the shared look in `shell/ui/look.rs` (larger type, 44-point touch targets, sheets that
  hang from the bottom of a phone's safe area and move up while a text field has the keyboard). Add by address is
  the Host list's last row, and + opens the same sheet. Checked with the picture tests and the iOS build; not yet on a phone.
- On phones, iPads at any window size and the UI lab's Phone layout, the look is the iOS 5 kit (F64a): buttons, sheets, alerts, the segmented control and the font, in
  `shell/ui/look/ios5.rs` and `shell/ui/look/fonts/`. Light is iFizBox's Classic and dark is Gunmetal, and both follow
  the device, on phones too, also when it changes while lumen runs (`shell/system_theme.rs`), checked in both on the
  iPhone 15 Pro and the Android emulator (B70). Motion stops under the system's reduce-motion setting (`shell/ui/look/motion.rs`). Checked by
  pictures and, in dark, on the iPhone 15 Pro (T91).
- The Host list in the kit (F64b, phones): a fixed nav bar, and Found nearby shows 2 skeleton rows while lumen searches and
  nothing has answered. A saved Host not known to be on shows a spinner where its dot goes. Nothing found is plain
  text. Look again is a button, dimmed with a spinner while a search runs. Checked by pictures and, in dark, on the iPhone 15 Pro (T91).
- The overlays over the Stream are in the iOS 5 kit too (F64e): the Keyboard toolbar rows,
  the Edge menu (a panel from the left edge since F71), and the Cheat sheet, Prefix hint and Stats overlay as dark
  see-through overlays. Actions, gestures and texts are unchanged. Checked by pictures and, all but the Cheat sheet
  and Prefix hint, on the iPhone 15 Pro (T91). The Edge menu panel (F71) is checked by pictures and offline tests;
  not yet on a phone.
- Moves and the connecting HUD (F64d): on phones, Settings and its lists push in and out, sheets slide up, the Edge menu
  slides in from the left (F71), alerts pop and fade out, and the HUD fades in. On a computer, sheets drop from under the toolbar (F78). A tap on a computer shows a dark box
  with a spinner, "Connecting to
  NAME" and Cancel, until the first picture, then it fades into the Stream. A failed connect is an alert with Cancel
  and Try Again, and Cancel leaves no message on the Host list. Nothing moves under reduce motion. Checked by pictures
  and a live connect in a headless sway; not yet on a phone.
- Switching apps on an iPhone during a Stream (B71): on return to lumen, the Stream starts again by itself within
  about a second. Held and latched keys are let go when leaving. After a trip under 3 s the Stream just goes on.
  Checked on the iPhone 15 Pro.

Still to build, with the follow-up task ids filed for them:

- One-time hint at the first Stream that names the Key combo prefix. F41
- Hardware decoding of 4:4:4 Streams (F51). Colour (chroma) asks for 4:4:4 when the Host can, but on
  Linux and Windows most devices decode it in software. macOS and iOS decode 4:4:4 HEVC with VideoToolbox (F83; tried on the iPhone 15 Pro only). F47
