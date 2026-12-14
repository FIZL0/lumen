# B11 Soft keyboard text typed as hex codes on a Linux Host

## The report

T32's iOS Simulator check of the Soft keyboard typed "lumen typed" into the Stream of a test host. The Host's xterm got one line per character with its hex code ("6c", "75", ...), each followed by Enter, so the shell ran them as commands. The Soft keyboard sent committed text as Unicode text packets. Sunshine on Linux types those with Ctrl+Shift+U, the hex code, then Enter, which an xterm does not understand.

## Reproduced

The cause was obvious from the code. In `crates/lumen-app/src/mobile_keys.rs`, `MobileKeys::commit_text` kept a character as a key chord only when it was Enter or Tab, unless a modifier was latched. Every other ASCII character went into a text packet. The line matches the report exactly: the Host gets text packets for ASCII.

New tests were added first, on main's code:

- `cargo test -p lumen-app --lib mobile_keys`
- `plain_ascii_commit_becomes_key_chords ... FAILED`: left was one text packet with bytes "lu T!" (`[108,117,32,84,33]`), right the expected key chords.
- `emoji_and_accents_stay_text_packets_between_keys ... FAILED`: left was one text packet "a👋éb".
- `test result: FAILED. 12 passed; 2 failed`

## The fix

- `crates/lumen-app/src/mobile_keys.rs`: drop the filter. Every character with a US-layout key goes as a key chord, with Shift added for shifted characters. Runs of characters with no key stay UTF-8 text packets. The latch behaviour is unchanged: a latch covers the first character.
- Old tests that assumed ASCII went as text were updated. They now use é or ü for the text path.
- `crates/lumen-app/src/shell/soft_keys.rs`: the test `typed_text_and_backspace_go_through_the_latches` changed "hé" to "é" for the same reason.

## Decision

Keys are US-layout even if the Host's keyboard layout is not US. This is what Moonlight's clients do. On a non-US Host layout, some punctuation would type a different character.

## After the fix

- `cargo test -p lumen-app --lib mobile_keys`: `test result: ok. 14 passed; 0 failed`.
- `cargo test -p lumen-app`: passes.

## Live check on the virtual test host

- New live-check example `crates/lumen-app/examples/soft_keyboard_live.rs`. It is not a test; it is for lumen's virtual test host only. It pairs, launches Desktop, opens the control stream and sends the packets `MobileKeys::commit_text(<text>)` makes, then Enter.
- Run the test host with `TEST_HOST_LOG_LEVEL=debug scripts/test-host/up.sh`, then run `cargo run -p lumen-app --example soft_keyboard_live -- 127.0.0.1 57989 <pairing-dir> "<text>" [<PIN>]`. The first time, run `scripts/test-host/pin.sh <PIN> lumen-live-check` beside it.
- The screen was captured with `docker exec lumen-test-host sh -c 'DISPLAY=:99 xwd -root -silent'` and ImageMagick (`magick ... -crop`).
- Before (main's logic: the old filter line put back for one build, then removed again): "lumen typed" went as 3 packets (text packets plus Enter). The Host's xterm showed one hex code per line: "6c", "75", "6d", "65", "6e", "20", "74", "79", "70", "65", "64", each run by sh as a command ("sh: 2: 6c: not found"), the same as T32 saw on the iOS Simulator. Picture: ![before-main.png](before-main.png)
- After (the fix): "lumen typed" went as 24 packets (11 key taps and Enter) and the xterm showed "$ lumen typed" (then "sh: 1: lumen: not found", which is expected). Picture: ![after-fix-lumen-typed.png](after-fix-lumen-typed.png). Then "echo lumen typed: Hello, World! 1+1=2" (86 packets) printed "lumen typed: Hello, World! 1+1=2" exactly, so uppercase letters, punctuation and shifted symbols arrive right. Picture: ![after-fix.png](after-fix.png)
- The test host was taken down afterwards with `scripts/test-host/down.sh`.

## Not verified

- Typing on a real phone (or the iOS Simulator / Android emulator) through the app's actual Soft keyboard into a Linux Sunshine Host. The live check above drives the same `commit_text` path and the real Sunshine, but not the platform's keyboard glue. That glue is unchanged by this task, and T32 already checked it delivers text.
- A Windows (Apollo) Host. Agents may not start the Windows VM.
- A Host with a non-US keyboard layout, or Caps Lock on. Keys would type different characters there, the same as in Moonlight's clients.
