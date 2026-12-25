# B82 Host-to-client copy on Wayland: fetch after a copy key combo

## What was done

- Fixed the Host-to-client copy on Linux Wayland. Text copied on an Apollo Host now reaches the local clipboard.
- The cause: lumen fetched the Host clipboard only when the Stream window lost focus. The reply came back when the
  window had no keyboard focus. smithay-clipboard 0.7.3 (the Wayland clipboard in egui-winit) drops a store silently
  when the seat has no keyboard focus. Wayland lets only a focused client set the selection.
- The brief's "still broken after B44" note does not apply. B44 was Paste as typing, a different direction. Its check
  tested key presses for pasting. It never tested the Host-to-client fetch, so it could not catch this.
- Code, `crates/lumen-app/src/clipboard.rs`:
  - `is_copy_combo` spots a key-down packet for Ctrl+C, Ctrl+X, Ctrl+Insert or Shift+Delete. Shift is allowed, so
    Ctrl+Shift+C in terminals counts. Alt or Super held means it is not a copy combo.
  - `ClipboardSync::key_sent` turns a copy combo into a new request, `HostRequest::FetchAfter(COPY_FETCH_DELAY)`, with
    the delay at 300 ms. It fires at most once per 300 ms, so key repeats of a held combo do not pile up. It fires only
    while the Host lets this Client read its Host clipboard.
- Code, `crates/lumen-app/src/shell/clipboard_sync.rs`: the clipboard worker sleeps the delay, then fetches. Requests
  asked meanwhile wait behind it, in order.
- Code, `crates/lumen-app/src/shell/mod.rs` and `shell/actions.rs`: every key packet to the Host now goes through
  `LumenApp::send`, which calls `keys_sent`. `engine_outputs` in `shell/actions.rs` uses it too, and so do the
  keys that skip the Key combo engine (`MappedKey::Direct` in `shell/stream_input.rs`, after the spec review).
- Detection works on the packet the Host gets. So a Mac's Cmd+C mapped to Ctrl+C counts, and so do soft keys and the
  person's own Host key combos.
- The fetch on focus loss is kept, for the platforms where it works.
- Why packet-level and 300 ms: my decision. 300 ms gives the key time to cross the network and the Host app time to
  copy. It is short enough that a person rarely leaves the window sooner. Known limit: if the person leaves within
  300 ms on Wayland, the text still does not land.
- Tests, `crates/lumen-app/tests/clipboard.rs`: 4 new tests.
  - Copy and cut combos fetch soon.
  - Other keys, Ctrl+V, Shift+Insert, Ctrl+Alt+C, Super+C and key-up fetch nothing.
  - A held combo fetches once per delay.
  - Nothing happens without Clipboard sync or the read permission.
  - `cargo test -p lumen-app --test clipboard`: 29 passed.
- Live check (the brief's Check): headless sway on this desktop, with the Apollo test host (`scripts/apollo-host/up.sh`,
  then `down.sh`). A scratch driver script, based on the ideas in `scripts/app-user.sh`, not committed. T124 adds Apollo
  to `app-user.sh`. lumen ran without pasta. It paired as Client `lumen-b82` through `lumen live-check` and
  `scripts/apollo-host/pin.sh`. One sway session, both builds in turn with the same pairing.
  - Before, main's code (release build of main at e362426): in Notepad on the Host, typed "copied on the host 8201",
    Ctrl+A, Ctrl+C, then `swaymsg workspace 2`. lumen's debug log had "host clipboard request set=false" at 01:12:02,
    the fetch on focus loss. `wl-paste` said "Nothing is copied". FAIL, as T123 saw.
  - After, this branch's build: Notepad, typed "fixed build copy 5530", Ctrl+A, Ctrl+C, `swaymsg workspace 2`. The log
    shows two fetches: 01:12:42.54 (after Ctrl+C) and 01:12:44.41 (focus loss). `wl-paste` said "build copy 5530".
    PASS. Notepad had lost the first typed word, because the typing started before Notepad had the focus after a click
    on its taskbar button. The clipboard held exactly what Notepad copied.

## What failed along the way

- The first click to start the Stream with the fixed build landed on the Host desktop and took focus from Notepad. I
  clicked Notepad's taskbar button first. Nothing else.

## Not verified

- X11, Windows, macOS, iOS and Android: no such session here. The fetch on focus loss still runs there. The new fetch
  only adds one.
- The Host clipboard content before the main-build run was not read on the Host side. T123 had already shown with
  `Get-Clipboard` and curl that the Host holds the text and returns it with HTTP 200. The fixed run shows the fetch
  returns it.
- A Host app slower than 300 ms to copy is not covered. The focus-loss fetch still comes after, but on Wayland it
  lands too late.

## Left in place

- Apollo test host stopped (`down.sh`).
- Client `lumen-b82` unpaired through `/api/clients/unpair`. Apollo still lists `lumen-t116-a` and `lumen-live-check`
  (1-3). This task did not make them.
- The nested sway's runtime folder `/run/user/1000/lumen-b82` holds the unpaired test Client identity. It is left in
  place. It is on tmpfs, so it goes with the next reboot.
- Scratch scripts and screenshots are in the session scratchpad only.
- No PINs, keys or certificates recorded here.
