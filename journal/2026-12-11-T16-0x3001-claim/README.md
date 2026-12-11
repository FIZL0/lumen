# T16 0x3001 clipboard control packet claim

Task T16 re-checks the `0x3001` control-packet claim in `docs/features.md` §3 (Clipboard sync) that T14 skipped, because the moonlight-common-c submodule was not cloned. `ref/artemis` has the submodule uninitialised, and `ref/moonlight-common-c` and `ref/apollo` are not fetched in this worktree.

## Method

- Fetched `ClassicOldSong/moonlight-common-c` at the commit Artemis pins, `c999436858471dfefa7617af3b7dc03ec1644ce4`.
- Fetched upstream `moonlight-stream/moonlight-common-c` (HEAD). It has no `0x3001` at all.
- Fetched `ClassicOldSong/Apollo` (HEAD `adc5c5a`).
- All three went into the session scratchpad. Grepped each for `0x3001` and `SET_CLIPBOARD`.

## Findings

- Artemis's moonlight-common-c fork defines `0x3001` only in the Gen7 encrypted table (`src/ControlStream.c:235`, index 13 at `:142`) and in `needsAsyncCallback` (`:1027`). The client never sends it. A received one has no handler and falls to `LC_ASSERT(false)` (`:1090-1094`).
- Apollo maps it (`src/stream.cpp:1036-1043`) only to log it and check the `clipboard_set` permission. It sets nothing.

## Result

- The claim "registered but unused" holds. It is now sourced with line numbers and reworded to say the packet is never sent, an incoming one is unhandled (assert), and Apollo's handler is a stub.
- Lumen consequence: use the HTTPS `actions/clipboard` endpoints, and do not send `0x3001`.

## Not verified

- Apollo was read at its current HEAD, not at a version a person's host runs. A newer or older Apollo might implement the handler.
- No live host was tried (offline rule).
