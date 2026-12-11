# T14 features line check

Task T14 ran the check that R2 skipped: re-open every line-number citation in `docs/features.md` and confirm it points at the code it names.

## Method

- Shallow-cloned `ref/voidlink` (Integration branch), `ref/artemis` and `ref/moonlight-qt` (no submodules; `ref/` is git-ignored) at voidlink e916dac, artemis c5cf27f and moonlight-qt c8b3e89.
- Opened all 81 `path:line` citations with a small script that prints the cited range, or the in-range matches of the named symbol, and judged each by hand.

## Result

- 73 were right. Some ranges start a line or two before or after the function; these were left as is.
- 8 were fixed:
  - §3 Game.java clipboard 2248-2354 → 2248-2405 (`getClipboard` starts at 2354 and runs to 2405).
  - §3 moonlight-qt `keyboard.cpp` paste combo 88-120 → 107-140 (`KeyComboPasteText` case).
  - §4 Game.java `selectMouseMode` 4115 → 4106-4168.
  - §5 Game.java 3240-3340 pointed at touch-context code. The `enableMultiTouchGestures` branch is 3101-3115 and `handleMultiTouchGesture` is 3303-3350.
  - §5 VoidLink `DataManager.swift` `TrackpadGestureMode` 79 → 80.
  - §10 moonlight-qt `computermanager.cpp` `:370` is `startPolling()`. The per-host thread is `startPollingComputer` at 405-421.
  - §12 Artemis `ComputerDetails.java` path was `computers/`; it is `nvstream/http/ComputerDetails.java`, permission bits 173-222.
  - §15 moonlight-qt `session.cpp` 272-406 is decoder probing. Codec choice and YUV444 negotiation are in `Session::initialize` 738-940.
- The prose claims were spot-checked only where the cited lines showed them. Examples: OTP hash order pin+saltHex+passphrase at `PairingManager` 215; pacer target 3 and 500 ms window at `pacer.cpp` 250-262; displayHz+5 at `session.cpp` 2235. All held.

## Not verified

- Path-only citations with no line number (e.g. `utils/PanZoomHandler.java`) were not opened.
- The "0x3001 registered but unused" claim lives in moonlight-common-c, an Artemis submodule that was not cloned, so it was not re-checked.
- The refs are today's HEADs, not necessarily the exact commits R2 read.
