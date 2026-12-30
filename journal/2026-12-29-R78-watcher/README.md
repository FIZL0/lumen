# R78: the watcher look (2026-12-29)

Looked at lumen as built against the README goals: the README goals and platform sections, the plan (open tasks and the Parked section), the docs/features.md inventory, docs/person-ledger.md (its entries end on 2026-12-18, none on scrolling, the Command key or audio), the recent journals (R70 on 2026-12-28 and the 2026-12-29 ones), a read-only code search for desktop remote-use gaps, spot checks of the scroll, audio and slow-link code, the winit 0.30.13 source (PixelDelta is in physical pixels on Wayland and macOS) and a search of the cpal 0.17.3 iOS host (no interruption or route handling).

## Queued
- B155: trackpad scrolling in a Stream goes twice as fast on a scale-2 screen; scroll.rs multiplies winit's physical-pixel PixelDelta by a fixed factor. Fix: divide by the window scale factor. Read from code, not seen live.
- F91: a Settings choice "Command key sends" (Super, the default, or Ctrl), shown on macOS and iOS only, so Cmd+C and Cmd+V copy and paste on a Linux or Windows Host. Key combo prefix and Host key combos keep working.
- B156 (low, needs iphone15): on the iPhone, Stream sound may stay silent after Siri or a phone call; neither lumen-audio nor cpal handles the interruption. Reproduce on the iphone15 rig first, then reopen the output when the interruption ends.

## Already queued, skipped
- B86: Host list finds no computers (the person's report, still open).
- Parked app-use findings B49 to B67 (Parked, not started).

## Seen, not queued (smaller)
- Play sound on the Host too, or mute on focus loss: host_audio is always false.
- No computer rename or address editing.
- Bitrate halved on a slow link does not climb back until the Stream ends.
- Default output device change on Windows is likely not followed (not verified).
- AltGr under the Windows grab may send an extra Ctrl (speculation from code, not verified).
- Desktop IME is not enabled in a Stream.
- Images are not synced by Clipboard sync.
- The Auto codec never picks AV1.
- No reverse scroll or scroll speed setting.
- Apple Pencil and pen events are never sent.

No notify was needed: no person action.

## Not verified
- Nothing was built, run or streamed. All three queued tasks rest on reading code.
- The "Seen, not queued" list comes from the code search and was not all re-checked.
- B156's text ends with a line the plan tool added on its own, pointing at B71 (the Stream after an app switch). That is not this fault; a note on B156 says so.
