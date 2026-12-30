# lumen glossary

The words for each thing in lumen: what the person says, what the app shows and what the code calls it, with
a plain definition and the words to avoid. Kept by `agent-runner glossary` (add, show, forget); no implementation
detail. (Format after mattpocock/skills domain-modeling, MIT.)

## Language

**Host**:
A computer running Sunshine or Apollo that lumen connects to and streams.
_Said_: the computer, the PC
_On screen_: computer (My computers, Found nearby, Add a computer)
_In code_: lumen-proto http.rs, discover.rs
_Avoid_: server, PC

**Client**:
lumen itself, on the phone or computer you stream to.
_Said_: the app, lumen
_On screen_: lumen
_In code_: lumen-app
_Avoid_: viewer

**Pairing**:
The one-time PIN step that makes a host trust this client.
_Said_: pair, the PIN
_On screen_: Pair
_In code_: lumen-proto pair.rs, lumen-crypto
_Avoid_: login

**Stream**:
The live video, audio and input link to a host's desktop.
_Said_: connection, session
_On screen_: Stream
_In code_: lumen-proto rtsp.rs, video.rs, audio.rs
_Avoid_: session

**Discovery**:
How lumen finds hosts: mDNS on a LAN, Tailscale peers, and addresses you add.
_Said_: finding hosts
_On screen_: Hosts
_In code_: lumen-proto discover.rs
_Avoid_: scan

**Key combo**:
The prefix keys plus a key that run a lumen action instead of going to the host.
_Said_: shortcut, hotkey
_On screen_: Key combo
_In code_: lumen-input combos
_Avoid_: hotkey, shortcut

**Input grab**:
When every key, Super and Alt+Tab included, goes to the host.
_Said_: grab, capture
_On screen_: Grab input
_In code_: lumen-app grab
_Avoid_: capture

**Portrait mode**:
Streaming a tall desktop, by asking the host for a rotated resolution, or, on a host that cannot turn its screen (Sunshine), by turning the picture in the window.
_Said_: portrait, rotate
_On screen_: Portrait
_In code_: lumen-app portrait.rs
_Avoid_: rotation

**Virtual display**:
An Apollo screen that matches the client's size and orientation.
_Said_: virtual screen
_On screen_: Virtual display
_In code_: Apollo feature
_Avoid_: fake monitor

**Trackpad mode**:
On a phone, the screen acts as a laptop trackpad moving the host's pointer.
_Said_: touchpad
_On screen_: Trackpad
_In code_: lumen-input touch
_Avoid_: touchpad, mouse mode

**Test host**:
A throwaway Sunshine host in a container on this machine, used for live checks.
_Said_: virtual environment
_In code_: scripts/test-host
_Avoid_: virtual environment, fake host

**Apollo test host**:
A throwaway Apollo Host in this desktop's Windows VM, used for Live checks of Apollo-only features.
_Said_: Apollo test host
_On screen_: Apollo test host
_In code_: scripts/apollo-host, [run.tools.apollo]
_Avoid_: windows-vm, Apollo VM

**Live check**:
A check that streams from a real or test host, outside the offline test gate.
_Said_: real test
_In code_: scripts/live-check.sh, scripts/iphone-check.sh
_Avoid_: integration test

**Person ledger**:
The running record of what the person said and answered, and the runner improvements it suggests.
_Said_: the watcher's notes
_In code_: watcher W1
_Avoid_: log

**Scaling mode**:
How the host's picture is sized when it does not match the window: smooth fit, sharp fit, or whole-number scaling; a picture that matches is always shown pixel for pixel
_Said_: scaling, stretch, sharp pixels
_On screen_: Scaling
_In code_: lumen-render ScalingMode, Placement
_Avoid_: zoom, stretch

**Jitter buffer**:
The short wait that puts audio from the host back in order and covers gaps before it plays; kept under 40 ms
_Said_: audio buffer, lag
_On screen_: Audio buffer
_In code_: lumen-audio JitterBuffer, JitterConfig
_Avoid_: audio queue, delay buffer

**Clock drift**:
The host's and this device's audio clocks running at very slightly different speeds, so the jitter buffer slowly fills or empties; lumen follows it by playing a fraction of a percent faster or slower
_Said_: audio slowly getting out of sync, crackles after a while
_On screen_: none
_In code_: lumen-audio DriftControl, AudioStream::playback_rate
_Avoid_: skew, desync

**Touch gesture**:
A multi-finger tap or swipe on a phone or tablet that clicks or runs the same action a key combo runs
_Said_: two-finger tap, three-finger swipe
_On screen_: Gestures
_In code_: lumen-input gestures (Gesture, GestureMap, TouchCommand)
_Avoid_: swipe action, touch shortcut

**Pairing cancel request**:
The request a Client sends when a Pairing fails or is given up partway, so the Host forgets the half-finished Pairing and a new try is not refused.
_Said_: cancel the pairing, unpair
_On screen_: (none)
_In code_: lumen_proto::pair::cancel_pairing
_Avoid_: unpair (that removes a finished Pairing)

**Control stream**:
The Stream's always-on message link to the Host that carries input, keep-alive pings, frame requests and the Host's end-of-Stream notice.
_Said_: the connection
_On screen_: none
_In code_: lumen-proto control.rs ControlStream
_Avoid_: control channel, ENet connection

**Input packet**:
One keyboard, text, mouse, scroll, touch or pen event as the host receives it over the control stream
_Said_: input event
_In code_: lumen_proto::input::InputPacket, key_packet, text_packets
_Avoid_: input message, event packet

**Host clipboard**:
The copy-and-paste text on the Host computer, which an Apollo Host lets a Client read or set during that Client's Stream
_Said_: clipboard
_On screen_: Clipboard
_In code_: HostClient::clipboard_text, HostClient::set_clipboard_text, ClipboardRefusal
_Avoid_: remote clipboard, server clipboard

**Host list**:
The first screen: the paired Hosts under My computers, the other Hosts found under Found nearby, and Add by address.
_Said_: host list
_On screen_: lumen (the first screen): My computers, Found nearby, Add by address
_In code_: HostRow, merge_hosts, HostsScreen
_Avoid_: server list, machine list

**Cheat sheet**:
The list of Key combos shown in the Stream while the prefix alone is held for half a second.
_Said_: cheat sheet
_On screen_: Ctrl+Alt+Shift + (the sheet's heading)
_In code_: overlay::combo_sheet
_Avoid_: help overlay, shortcut list

**Stats overlay**:
The one line of Stream numbers in the top-left corner, turned on and off with a Key combo.
_Said_: stats overlay
_On screen_: fps · ping · dropped · decode · latency line; in Full, also the Stage line
_In code_: overlay::stats, StreamStats, StatsCounter, FrameTimes
_Avoid_: HUD, OSD

**Stage**:
One part of a frame's way from its first packet to the window: packets, queue, decode, copy, redraw, upload, present.
_Said_: stage
_On screen_: packets 0.4 · queue 0.1 · … · present 1.2 ms · 4 replaced
_In code_: frame_times::Stage, StageStats, FrameTimes
_Avoid_: phase, step

**Follow window**:
The resolution setting where the Stream is the window's size in pixels; a resize asks the Host for the new size once the window settles.
_Said_: resolution follows window
_On screen_: Follow window
_In code_: ResolutionChoice::FollowWindow, ResizeTracker
_Avoid_: auto resolution, native resolution

**Soft keyboard**:
The keyboard a phone or tablet draws on its screen, as opposed to a hardware keyboard plugged in or paired.
_Said_: on-screen keyboard
_On screen_: Keyboard
_In code_: soft_keyboard, SoftKey, KeyboardBridge
_Avoid_: virtual keyboard, IME

**App shell**:
The window, its screens and its event loop: the one part of lumen that each platform starts, the same on desktop and phones.
_Said_: the app
_In code_: shell, shell::run, android_main, lumen_main
_Avoid_: desktop window (for the shared code), frontend

**Extra-keys row**:
The row of buttons above a phone's soft keyboard in the Stream screen for keys soft keyboards lack; Ctrl, Shift, Alt and Super stick until the next key
_Said_: extra-keys row
_On screen_: Esc Tab Ctrl Shift Alt Super ← ↑ ↓ →
_In code_: ExtraKey, MobileKeys
_Avoid_: accessory bar, key bar

**Input round trip**:
How long the host takes to acknowledge a packet on the control stream while input is being sent, as the live check reports it.
_Said_: input latency
_On screen_: input round trip
_In code_: lumen-app live_check Summary::input_round_trip
_Avoid_: input lag, ping

**System-key grab**:
The part of Input grab that takes the keys the local system keeps for itself (Super, Alt+Tab, Ctrl+Esc) so they reach the Host
_Said_: grab Super and Alt+Tab
_On screen_: System keys stay local
_In code_: SystemKeyGrab, GrabBackend
_Avoid_: keyboard hook, shortcut inhibit

**Clipboard sync**:
Copied text going both ways between this device and an Apollo Host during a Stream: what you copy here reaches the Host when you come back to the Stream window, and what you copied on the Host lands here when you leave it
_Said_: clipboard sync, shared clipboard
_On screen_: Clipboard sync (Settings, Sound and clipboard)
_In code_: ClipboardSync, ClipboardMode, Settings::clipboard_sync, lumen-app clipboard.rs
_Avoid_: clipboard sharing, clipboard forwarding

**Paste as typing**:
A Key combo that types this device's copied text on the Host as keystrokes; the way to get text onto a Sunshine Host, which has no clipboard to sync
_Said_: type the clipboard, paste
_On screen_: Paste as typing
_In code_: Action::PasteAsTyping, paste_as_typing
_Avoid_: type clipboard, auto-type

**Host display**:
One physical screen of the Host that a Stream can show; the next display Key combo moves the Stream to the next one, on Hosts that list their displays
_Said_: display
_On screen_: Next Host display
_In code_: HostDisplay, HostDisplays, displays()
_Avoid_: monitor, screen, output

**Keyboard toolbar**:
The phone Stream screen's bar: one full-width scrolling row, 44 points high, on top of the Soft keyboard while it is shown and docked at the bottom above the home indicator while it is hidden, holding the extra-keys row and the more button, with the button that opens or hides the keyboard fixed at its right end
_Said_: soft keyboard toolbar button
_On screen_: a full-width row, on top of the Soft keyboard or at the bottom of the screen, scrolling sideways, with the keyboard picture button fixed at its right end; it rides up and down with the keyboard
_In code_: overlay::extra_keys, extra_keys::Tap, soft_keys::SoftKeys, soft_keyboard::height, soft_keyboard::toolbar_bottom
_Avoid_: accessory bar, key bar, IME bar

**Prefix hint**:
A note shown once, at the first Stream, that names the Key combo prefix; lumen remembers it was shown.
_Said_: one-time hint
_On screen_: Hold Ctrl+Alt+Shift to see the Key combos
_In code_: overlay::hint, AppConfig::prefix_hint_shown, take_prefix_hint
_Avoid_: tip, tutorial, onboarding

**More keys panel**:
The panel the ⋯ button on the keyboard toolbar opens: a button for each of the person's Host key combos first, then one for each Key combo, then Home, End, PgUp, PgDn, Insert, Delete, PrintScreen and F1 to F12
_Said_: the ⋯ button, combo buttons and F-keys
_On screen_: ⋯
_In code_: MoreKey, more_keys, Tap::More
_Avoid_: accessory bar, function row

**Audio check**:
A Live check that records the sound lumen plays from the Test host and checks the tone's pitch, level and gaps, before and after a CPU-busy stretch, so nobody has to listen.
_Said_: check audio by recording, not listening
_In code_: scripts/audio-check.sh
_Avoid_: listening test, ears check

**Touch mode**:
What a touch screen does in a Stream: Trackpad mode, Direct touch (the pointer jumps to the finger) or Touch passthrough (touches reach the host as touches)
_Said_: touch mode
_On screen_: Touch
_In code_: more_settings::TouchChoice, Settings::touch
_Avoid_: mouse mode

**Chroma**:
How much colour detail the Stream carries: 4:4:4 keeps coloured text sharp, 4:2:0 halves colour detail for less bitrate
_Said_: chroma, 4:4:4
_On screen_: Colour: 4:4:4 when able, 4:2:0 only
_In code_: ChromaChoice, Settings::chroma, choose_yuv444
_Avoid_: colour mode, YUV mode

**Edge menu**:
The list of lumen actions a swipe in from the left edge of the phone Stream screen opens
_Said_: edge menu
_On screen_: panel from the left edge with End Stream, Disconnect, Next display, Stats, Paste as typing, Ctrl+Alt+Del, Portrait, Fit picture and Cancel
_In code_: EdgeSwipe, shell::overlay::edge_menu, EdgeMenuTap, shell::ui::look::ios5::left_panel
_Avoid_: action drawer, side menu

**Wake**:
Turning on an offline Host from lumen by a network message to its saved hardware address; works on the Host's LAN only
_Said_: wake
_On screen_: Wake
_In code_: wake::wake, magic_packet, MacAddress
_Avoid_: WoL, power on

**One-time PIN**:
A 4-digit PIN that Apollo's web page makes, together with a passphrase, so a Client can pair within 3 minutes without anyone typing a PIN at the Host.
_Said_: OTP, one-time code
_On screen_: Nobody there? Use Apollo's one-time PIN; One-time PIN; Passphrase; Pair with the one-time PIN
_In code_: lumen_proto::pair_otp, pair_otp, otp_auth, ui::pair::Action::UseOneTimePin
_Avoid_: OTP, one-time password

**Settings screen**:
The screen with every setting, in groups (Display, Quality, Input, Sound and clipboard, Finding computers), opened with the gear on the Host list. On a computer, the same settings show in the pane beside the Source list instead, as Stream, Keys, Clipboard and Finding computers.
_Said_: settings
_On screen_: Settings
_In code_: shell/ui/settings.rs, SettingsOutcome
_Avoid_: preferences, options, More

**Host details**:
A sheet with one Host's addresses, how it was found, its own Virtual display choice, and Connect, Pair, Wake and Forget; opened with the dots on its row or a long press. On a computer, the same details show in the pane beside the Source list, with no sheet.
_Said_: details
_On screen_: the ⋯ button on a row (a phone)
_In code_: Sheet::Details, details_sheet
_Avoid_: info, properties

**Busy-restart notice**:
The line over the Stream saying the Host dropped it while this computer was too busy and lumen started it again; it stays a few seconds after the picture is back
_Said_: the 'starting it again' status
_On screen_: This computer was too busy and the Host dropped the Stream: starting it again…
_In code_: StatusNotice, NOTICE_FOR, with_notice
_Avoid_: toast, banner

**Picture zoom**:
Making the Host's picture larger than its fit on a phone by pinching, and moving around it, so small text can be read; Fit picture shows the whole picture again
_Said_: pinch to zoom, zoom in
_On screen_: Fit picture (the button and Key combo that undo it)
_In code_: lumen-render Zoom, lumen-input Pinch, Action::FitPicture
_Avoid_: scaling, magnifier

**Reconnect notice**:
The line over the Stream saying the Host went away by itself (a Host restart or a network change) and lumen is starting the Stream again; this computer is not blamed. It also shows while lumen waits for a stopped Host to come back.
_Said_: reconnecting
_On screen_: The Host stopped answering (it restarted, or the network changed): reconnecting…
_In code_: StatusNotice::link_restart, StatusNotice::restart, SessionEvent::HostStopped, host_stop
_Avoid_: busy-restart notice, toast

**Host commands**:
Named commands an Apollo Host's owner set up (such as Lock screen or Sleep) that lumen can ask the Host to run during a Stream
_Said_: server commands, Apollo server commands
_On screen_: Host commands (in the Edge menu and the Key combo cheat sheet); Run “Sleep” on the Host?
_In code_: lumen_proto::server_commands, server_commands::HostCommands, HostCommand, Session::run_host_command
_Avoid_: server commands, server cmds, macros

**App user**:
An agent that uses the real lumen like a person would, closed off from the person's desktop with only the Test host in reach, and files what it finds.
_Said_: app user, app-use pass
_In code_: [app_user] in runner.toml, scripts/app-user.sh
_Avoid_: bot, tester

**Skeleton row**:
A grey stand-in for a row whose content is still being looked for.
_Said_: skeleton
_In code_: look.rs Group::skeleton
_Avoid_: placeholder, shimmer

**Kit**:
The shared pieces lumen's own screens are drawn with, in iOS 5's look.
_Said_: the iOS 5 kit
_In code_: shell/ui/look.rs, shell/ui/look/ios5.rs
_Avoid_: theme, skin

**Choice list**:
A screen of its own with every choice of one setting, a checkmark on the chosen one, opened from the setting's row on the Settings screen.
_Said_: the list of a setting
_On screen_: Resolution, Frame rate, Touch, Key combo prefix (Settings)
_In code_: shell/ui/settings.rs ChoiceList
_Avoid_: drop-down, picker, menu

**Portrait notice**:
The line over the Stream saying why Portrait mode has no tall desktop on an Apollo Host that cannot make a Virtual display now; it shows once a Stream, for a few seconds
_Said_: why is portrait wide
_On screen_: Portrait has no tall desktop here: the Host's virtual display driver is not ready. Check it in Apollo.; Portrait has no tall desktop here: this Host cannot make a virtual display.
_In code_: portrait::no_tall_desktop_reason, portrait::PortraitNotice
_Avoid_: toast, banner

**Connecting HUD**:
The dark box with a spinner over the Host list from the tap on a Host until the Stream's first picture shows; it then fades into the Stream
_Said_: the connecting screen
_On screen_: Connecting to NAME, Cancel
_In code_: ui/connecting.rs Connect
_Avoid_: loading screen, splash

**Forgotten Host**:
A saved Host that was paired but no longer knows this Client; it needs Pairing again.
_Said_: the computer forgot lumen
_On screen_: No longer knows this device
_In code_: HostRow::forgot_us, AppConfig::host_forgot_us
_Avoid_: unauthorized Host

**Host permissions**:
What an Apollo Host lets this Client use, such as the keyboard, the mouse, touch and the clipboard; its owner sets them for each Client, and Sunshine has none
_Said_: what the computer lets me do
_On screen_: The Host does not let this device use: …
_In code_: lumen-app permissions.rs Refused, lumen-proto ServerInfo::allows
_Avoid_: access rights, privileges

**Held frame**:
On iPhone, a Stream frame not drawn on arrival because an earlier picture already has the screen refresh it would make; the next frame replaces it, or it is drawn for the refresh after.
_Said_: a frame that waits its turn
_In code_: pacing::Pacer, screen_time
_Avoid_: queued frame, dropped frame

**Host key combo**:
Keys the person chose to send to the Host together, such as Super+D, added on the Settings screen; unlike a Key combo it does nothing in lumen itself
_Said_: own key combos, host combos
_On screen_: Host key combos (Settings, the Edge menu and the Key combo cheat sheet)
_In code_: host_combos::HostCombo, shell/ui/host_combos.rs
_Avoid_: macro, shortcut

**Slow link notice**:
The line over the Stream saying the picture stood still because the network carries less than the Stream's bitrate, and lumen is starting the Stream again at half of it
_Said_: the stream wouldn't update
_On screen_: The connection is too slow for this picture: starting it again at a lower bitrate…
_In code_: SlowLink, StatusNotice::slow_link, lower_bitrate
_Avoid_: toast, reconnect notice

**Top refresh rate**:
The fastest rate the phone's screen can show pictures at; lumen asks for it while something on its screens moves or a Stream shows, and not while idle
_Said_: 120 Hz
_In code_: refresh_rate::RefreshRate, refresh_rate::Wanted, Pacer::refresh_every
_Avoid_: frame rate, fps

**End confirm**:
On a phone, the small popup that asks before End Stream in the Edge menu ends the Stream; End ends it, Cancel goes back
_Said_: popup asking before ending the Stream
_On screen_: End the Stream?
_In code_: overlay::end_confirm, EndConfirm
_Avoid_: quit dialog, exit prompt

**Option icon**:
The small one-colour picture beside an option in the Edge menu that shows at a glance what it does
_Said_: icon
_On screen_: (a small picture beside an Edge menu option, no words of its own)
_In code_: look::icons::Glyph, icons::paint, edge_menu::icon
_Avoid_: glyph (in text for people), symbol, emoji

**App choice**:
The app of a Host's applist that a Connect to that Host starts; Desktop when none is chosen or the chosen one is gone
_Said_: which app a Host streams
_On screen_: App (Host details on a phone), Desktop (default); in the Source list's pane, Streams <app> with Use Desktop, when a choice is saved
_In code_: app_choice, Settings::app_hosts, app_host_ui, HostsAction::ListApps
_Avoid_: game, program, title

**Nested Host**:
A second Sunshine on this desktop that streams a hidden desktop session of its own and types through a real virtual keyboard that only that hidden session reads
_Said_: Sunshine in a nested headless Wayland session
_On screen_: nested Host
_In code_: scripts/nested-host/check.sh, grab-only.c
_Avoid_: nested Sunshine, second test host

**Typing pace**:
How fast Paste as typing hands its keys to the Host: a few at a time, so the Host's keyboard keeps up and loses none
_Said_: pace the paste
_In code_: clipboard::TypingPace, TYPING_BATCH, TYPING_EVERY, Session::type_packets
_Avoid_: rate limit, throttle

**UI lab**:
lumen's own app window run against Fake Hosts inside lumen, with a switch between the phone and the desktop layout and a Lab window to add Fake Hosts and file what the person sees as a task; desktop builds only
_Said_: UI lab, lumen --lab
_On screen_: lumen UI lab
_In code_: lab.rs, shell/lab_window.rs, lumen --lab
_Avoid_: sandbox, simulator, demo mode

**Fake Host**:
A pretend Sunshine or Apollo computer that runs inside lumen in the UI lab: it is found, pairs, lists apps and streams a test pattern like a real one, offline; not the Test host, which is a real Sunshine
_Said_: fake Host
_On screen_: Fake Hosts, Add fake Host
_In code_: lab/host.rs FakeHost
_Avoid_: mock host, test host, simulated server

**Phone layout**:
In the UI lab, the app window sized and laid out as an iPhone's screen, with its safe areas, the mouse acting as a finger, and the phone-only parts (keyboard toolbar, Edge menu)
_Said_: phone layout, phone view
_On screen_: Layout: Phone / Desktop (Lab window)
_In code_: lab::Layout::Phone, shell::phone_layout()
_Avoid_: mobile mode, phone mode

**Picture slide**:
Moving the Host's picture, at the same size, into the part of a phone's window above the Keyboard toolbar while the Soft keyboard is up, so the pointer is in the middle of what can be seen
_Said_: focus the mouse in the middle of the new viewport
_On screen_: the Host's picture moves up with the Soft keyboard, and back when it hides
_In code_: lumen-render Slide, TouchTrackpad::set_keyboard, stream_input::slide_picture
_Avoid_: lift, scroll, shift

**Black bars**:
The black strips a Host puts on two opposite sides of the Stream when its desktop has another shape than the Stream
_Said_: black bars
_In code_: black_bars::BlackBars
_Avoid_: letterbox, borders

**Local cursor**:
The mouse pointer this computer draws, as against the Host's own pointer, which is part of the Stream's picture
_Said_: local cursor
_In code_: shell::local_cursor::LocalCursor
_Avoid_: client cursor, second pointer

**New shape notice**:
The line over the Stream after a resize or a turned phone when the Host's app was kept open, so the Virtual display keeps its old shape; it shows once a Stream, for a few seconds
_Said_: how to get the new shape
_On screen_: To get the new shape, close Notepad and open it again.
_In code_: resolution::SizeChange, Streaming::shape_notice
_Avoid_: toast, banner

**Window state**:
How a desktop window was left: its size and whether it was fullscreen or maximized, kept so that the next run opens the same way
_Said_: remember the window size
_On screen_: (none)
_In code_: window_state, WindowState, WindowMemory, window.toml
_Avoid_: window geometry, session restore

**Held session**:
The session of a connect that never became a Stream, which the Host keeps for about 10 s; it takes no new one meanwhile, so the next connect waits
_Said_: the Host keeps the first try's session
_On screen_: (none)
_In code_: held_session, HeldSession
_Avoid_: stale session, zombie session

**Source list**:
The column at the left of lumen's window on a computer, listing the Hosts (My computers, Found nearby) and the settings; what is chosen in it shows in the pane beside it. In a window under 640 points wide the list and the pane take turns: a click on a Host or setting shows the pane, and "‹ List" in the toolbar goes back to the list.
_Said_: source list
_On screen_: MY COMPUTERS, FOUND NEARBY, SETTINGS, ‹ List (small windows)
_In code_: shell/ui/hosts/desktop.rs, look::mac2012
_Avoid_: sidebar, navigation

**Foundation test host**:
The Test host for the next display Key combo: Foundation-Sunshine in a Windows VM with two or three displays, run on the T490 with scripts/apollo-host/foundation.sh. It is the one Host that lets a Stream switch between its displays.
_Said_: two-display Foundation-Sunshine Host
_On screen_: Foundation test host
_In code_: scripts/apollo-host/foundation.sh
_Avoid_: Foundation VM, two-display host, Foundation-Sunshine test host

**Disconnect**:
Leaving a Stream while the app stays open on the Host, so the next Stream goes on where it stopped; End Stream closes the app
_Said_: leave the stream but keep the app open
_On screen_: Disconnect
_In code_: Action::Disconnect, leave::Leave
_Avoid_: quit, suspend

**Mouse when grabbed**:
What the mouse does while Input grab is on: Absolute leaves the pointer free, as with no grab; Relative locks it to the window and sends the Host how far it moved
_Said_: absolute or relative mouse, mouse under grab
_On screen_: Mouse when grabbed: Absolute, Relative
_In code_: MouseChoice, GrabMouse, grab_mouse
_Avoid_: pointer lock mode, mouse capture

**Command key sends**:
What the Command key of a Mac, or of an iPad's or iPhone's hardware keyboard, is to the Host: Super or Ctrl
_Said_: make the Command key send Ctrl
_On screen_: Command key sends: Super, Ctrl
_In code_: CommandChoice, command_key, set_super_sends_ctrl
_Avoid_: key remapping, swap modifiers
