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

## Not verified

- Typing on a real phone or on the iOS Simulator into an xterm on a Linux Sunshine Host. No Host or Simulator streaming setup was reachable from this run, and the Windows VM was not started. Apollo on Windows is not the Linux case anyway.
- A person should type "lumen typed" with the phone's Soft keyboard into a terminal on a Linux Sunshine Host and see the words, not hex.
