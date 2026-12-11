# F5: input packets

Task F5 adds the input packet encoder to `lumen-proto`: `crates/lumen-proto/src/input.rs`, following docs/protocol.md section 8.

## What changed

- `crates/lumen-proto/src/input.rs`:
  - Key down and up. The platform-neutral `Key` enum has the same variant names as `lumen_input::Key`, plus F13-F24, the numpad keys, NumLock and IntlBackslash. Each key maps to a Windows virtual key, sent as `0x8000 | VK`. Keys that use the 0xE0 prefix set the extended-key modifier bit 0x10, as moonlight-qt does.
  - UTF-8 text, split into chunks of at most 32 bytes on character boundaries.
  - Absolute mouse, which sends width-1 and height-1. Relative mouse, split into several packets when a delta is wider than i16.
  - Mouse buttons.
  - High-resolution vertical scroll (120 is one notch) and horizontal scroll.
  - Touch and pen. `PenEncoder` remembers the tool and buttons, so a pen move goes out as unreliable only when they did not change. This follows moonlight-common-c `LiSendPenEvent`.
  - A modifier key's own event has its own bit cleared (docs/protocol.md 8.2); other held modifiers are encoded as given. No other GFE fixups.
  - No gamepad packets.
- The existing `ControlStream::send_input(channel, bytes, reliable)` sends the packet as control message 0x0206. The existing `ControlCipher` seals it, so there is no second encryption layer. (A duplicate `send_input_packet` was removed after the spec review.)
- `crates/lumen-proto/tests/input_packets.rs`: 15 tests. They pin the bytes for each kind. The expected bytes were worked out by hand from the struct layouts in moonlight-common-c `src/Input.h` and the byte-order calls in `src/InputStream.c`. One test decrypts the sealed 0x0206 message with the Client IV. All pass.

## Decisions

- Clipboard: docs/protocol.md 9.5 says Apollo's clipboard is the HTTPS `/actions/clipboard` pair. Control message 0x3001 stays out of the base client. So `input.rs` encodes no clipboard message. The HTTP calls belong in `http.rs`, which is outside this task's files, and are filed as a follow-up.
- Own `Key` enum in lumen-proto, not a dependency on lumen-input. This keeps lumen-proto free of a new crate dependency and avoids Cargo.lock churn. lumen-app maps between the two 1:1.
- No batching or coalescing of mouse motion or scroll. That is a sender policy for lumen-app and lumen-input.

## Tried that failed

- `ref/moonlight-common-c` was not fetched in this worktree, because moonlight-qt's submodule was empty. It was cloned shallowly into `ref/`, which is git-ignored.

## Not verified

- The bytes were not checked against a live Sunshine or Apollo host. No real hosts are used in the tests. This needs F10's live check.
- The bytes come from reading the reference source, not from a packet capture. No captures exist yet (docs/protocol.md section 13).

## Verification

- `cargo test -p lumen-proto --test input_packets`: 15 pass.
