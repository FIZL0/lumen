# R31: should a sideways phone Stream stop above the home indicator?

**Answer: no, keep the picture edge to edge. Hide the home indicator during a Stream instead (filed as F57).**

## What the references do
- voidlink (iOS, Integration branch): `VoidLink/Metal/MetalViewController.m:217` returns
  `prefersHomeIndicatorAutoHidden = YES`, and `SceneDelegate.m:128` forwards it to the stream view controller. The
  Metal view fills the whole view (`MetalView.m` sizes the drawable from `bounds`); no safe-area fit for the
  video. Only HUD/keyboard bars are anchored to `safeAreaLayoutGuide`.
- moonlight-qt: the only "safe area" code (`backend/systemproperties.cpp`, `getSafeAreaResolution`) picks a
  resolution that avoids a notch on desktop displays; it does not inset the picture on a phone.
- Neither client letterboxes the picture above the home indicator.

## Why not fit it in the safe area
- On a 2556x1179 iPhone held sideways the bottom inset is 21 pt (63 px). Fitting 1920x1080 above it shrinks the
  picture about 5% and leaves a black bar, for a thin line (the indicator) that iOS fades out by itself.
- The covered strip is the desktop's taskbar, but the indicator is a small bar drawn over the middle of it, not an
  opaque block. Losing the picture size costs more than it saves.

## What lumen lacks
- lumen never asks iOS to hide the indicator (`grep` for `prefers_home_indicator`, `HomeIndicator` finds nothing in
  `crates/` or `ios/`), so it stays visible during a Stream. winit's `WindowExtIOS` has
  `set_prefers_home_indicator_hidden` and `set_preferred_screen_edges_deferring_system_gestures`.
- Follow-up filed: **F57** (low): hide the indicator on the Stream screen only; the swipe-up then needs two swipes
  to leave, so the Edge menu stays the way out.

## What T66 skipped
"Stream held sideways kept clear of the home indicator": settled by this decision. The existing test in
`crates/lumen-app/tests/phone_layout.rs` (clear of the Dynamic Island and status bar, not the bottom) matches it.

## Not verified
- No iPhone run: whether the hidden indicator behaves as in voidlink with winit's UIKit view controller was not
  tried (needs the device; F57 should check on `iphone15`).
- References were read from fresh shallow clones of voidlink (Integration) and moonlight-qt, not `ref/`, which is
  absent in this worktree.
