# T66: phone layout check by picture

## Did

- New test `crates/lumen-app/tests/phone_layout.rs` (5 tests).
- Stream view: uses the app's own plan (`PortraitChoice::FollowDevice.plan` with phone=true,
  `Strategy::RotateLocally`) and lumen-render's Presenter drawing a synthetic 1920x1080 4:4:4 desktop
  (grey, white block top-left) into 1179x2556 and 2556x1179 Rgba8Unorm targets, for all three Scaling
  choices. Checks: the bright corner is top-left, the picture is wider than tall, the bars match the
  placement and hand-computed rects for each Scaling choice (upright: rows 946..1609 full width; sideways
  Smooth and Sharp: columns 230..2326 full height; sideways Whole steps: 1:1 at 318,49), and the picture
  is clear of the top and side insets. The phone plan's rotation is also asserted to be None.
- The spec review's points: added the direct rotation assert and the hand rects for all three Scaling
  choices (which found that Whole steps held sideways shows the desktop 1:1, not fitted; the first
  comment claiming every choice fits was wrong). Kept the bottom inset out of the Stream check (see
  below, R31), and the small shell module (needed to reach the private screens).
- Self-test: renders Cw90, Ccw90 and Half and asserts the upright check rejects each.
- Host list and Edge menu: drawn with egui-wgpu at one pixel a point, 393x852 upright (insets top 59,
  bottom 34) and 852x393 sideways (insets left/right 59, bottom 21). Every pixel outside the Safe area
  (1 px margin) must match the background, and the Edge menu must reach all four Safe area corners.
- To reach the private screens the shell got a small doc-hidden module `shell/phone_shots.rs`.
  `shell/ui/shots.rs` (the unit tests' offscreen drawing helper) is now compiled outside tests too and
  gained `draw_in` (given insets) and `Gpu::from_parts`.
- Without a GPU adapter the tests print SKIP and pass (`LUMEN_REQUIRE_GPU` makes them fail), like
  lumen-render's `decoded_frames.rs`.

## Check run

- `cargo test -p lumen-app --test phone_layout` passed (5 tests, on this desktop's radv Vulkan).
- Forced the phone plan's rotation to `Rotation::Cw90` in the test: it failed with
  `stream-upright-Smooth: the bright corner is at ["top right"], not the top left`, and the bars test
  failed too. The forcing was reverted.
- The PNGs were looked at by eye: upright and sideways Streams letterboxed and upright, Host list and
  Edge menu clear of the insets.

## Tried, and what failed

- First run: the safe-area check flagged the background at (18,0) as 28 vs 27. egui-wgpu dithers, so a
  ±2 per channel tolerance was added.
- Held sideways, the Stream picture (full height 1179) reaches under the home indicator (bottom 21 points
  = 63 px). The Stream is drawn edge to edge like full-screen video, so the Stream check holds it clear of
  the status bar and Dynamic Island only, not the home indicator. Whether a sideways Stream should stop
  above the home indicator is left as a follow-up question (filed as R31, low).

## Not verified

- On a machine without a GPU adapter the check is skipped, not failed: the gate passes there without
  drawing.
- The real iPhone: the B25 upright check in `docs/checks.md` stays for the iPhone rig.
- Android screen sizes and insets were not drawn (only the iPhone 15 Pro's).
- The egui screens are drawn at one pixel a point, not the phone's 3x.
