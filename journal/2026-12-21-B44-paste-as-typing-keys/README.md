# B44 Paste as typing types plain text correctly on a Linux Sunshine Host

Result: fixed. Paste as typing now sends key presses for US ASCII, Enter and Tab; Unicode packets only for other characters.

## The report

Finding H2 in `docs/research/app-use-verdicts.md`. Pasting `echo pasted` in a shell on the Host typed 65, 63, 68..., each run as a command.

## Why B11's check missed it

B11's check was the unit tests in `mobile_keys` that plain ASCII commits become key chords and an emoji stays a text packet. They only call `MobileKeys::commit_text`, the Client's Soft keyboard path. Paste as typing had its own path, `clipboard::paste_as_typing`, which called `text_packets` directly. Worse, `tests/clipboard.rs` asserted that the paste equals `text_packets("héllo ✓")`, so the test suite held the bug in place.

## Reproduced

On main's code, with the new tests: `cargo test --locked -p lumen-app --test clipboard`

- `plain_ascii_is_pasted_as_key_presses ... FAILED` ("a Unicode packet was sent")
- `shifted_characters_enter_and_tab_are_pasted_as_key_presses ... FAILED`
- `every_printable_ascii_character_is_pasted_without_a_unicode_packet ... FAILED`
- `other_characters_are_pasted_as_unicode_packets ... FAILED`
- `16 passed; 4 failed`

Live on the Test host (real Sunshine in Docker), main's `paste_as_typing` with `echo pasted` and Enter sent 3 packets. The xterm shows "sh: 1: 65: not found" and so on, one per character. Picture: [before-main.png](before-main.png)

## Can lumen tell a Linux Host from a Windows one?

Not in general. In `ref/sunshine` and `ref/apollo`, serverinfo has no operating system field. The RTSP feature flags (pen/touch, controller touch) depend on settings and drivers and can be the same on both. Only Apollo on Windows gives a sign (`VirtualDisplayCapable` over HTTPS), and plain Sunshine, the Host this bug is about, gives none. So key presses go to every Host.

## The fix

- `crates/lumen-app/src/clipboard.rs`: `paste_as_typing` now types through `MobileKeys::commit_text`, the same path as the Soft keyboard, so there is one mapping and no second copy. It takes the Stream's `HostKeyboard` and first lets go of any key the Host still holds, because key presses with Ctrl held would be shortcuts. The Key combo already released them; the Edge menu and gestures did not. `\r\n` is one Enter.
- `shell/actions.rs` in lumen-app: passes the keyboard.
- lumen-proto `input.rs`: comments say when to use which packet. No behaviour change there, so `tests/input_packets.rs` needed no change.

## After the fix

- `cargo test --locked -p lumen-app -p lumen-proto --test clipboard --test input_packets`: 21 passed and 15 passed, 0 failed.
- Clippy on lumen-app: clean.
- Live on the same Test host, `clear; echo pasted` printed "pasted". Picture: [after-fix.png](after-fix.png)
- A 16,085-byte paste (a heredoc of random printable ASCII, near the 16 KiB limit), with all packets sent at once as the app does, arrived byte for byte the same (`cmp` of 16,046 bytes). Checked because key presses are many more packets than text was.
- In the real lumen window (`scripts/app-user.sh`, a headless sway and its own Test host): `echo pasted; echo Hi, 'B44' [ok] ~100%` on the system clipboard, a Stream opened, Ctrl+Alt+Shift+V pressed, then Enter. The Host's shell got the line exactly and printed "pasted" and "Hi, B44 [ok] ~100%". Picture: [after-real-window.png](after-real-window.png)

## How to run the live check

`crates/lumen-app/examples/soft_keyboard_live.rs` with `LUMEN_LIVE_PASTE=1` (new) goes through `paste_as_typing` and sends all packets at once. The Test host ran under its own name and port (`TEST_HOST_NAME=lumen-test-host-b44 TEST_HOST_PORT=59389`) and was removed afterwards with `down.sh`.

## Known limits

- Keys are US-layout. A Host with a non-US keyboard layout may get different punctuation, and swapped letters on layouts such as AZERTY.
- Caps Lock on at the Host swaps upper and lower case.
- Non-ASCII characters still show as hex codes in apps on a Linux Host that do not know Ctrl+Shift+U.

## Not verified

- A Linux Host desktop with a real uinput keyboard. The Test host types through X11; giving the container uinput would type into the person's own desktop.
- A Windows or Apollo Host. Agents may not run the Windows VM check.
- A Host with a non-US layout, or Caps Lock on.
