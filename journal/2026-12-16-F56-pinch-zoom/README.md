# F56 — pinch to zoom and drag to pan the Stream picture on a phone (2026-12-16)

## What was done

A wide Host picture fitted upright on a phone is too small to read, so the phone can now zoom it. Pinch with two fingers to zoom; move the pinching fingers to pan.

- `lumen-render` `placement.rs`: new `Zoom`, a factor from 1 to 8 over the fit, with the centre point of the picture at the window centre. `Zoom::zoom_at` keeps the picture point under the fingers in place. `Zoom::pan` moves it. `Zoom::rect` gives the picture rectangle. `Zoom::apply` gives a `Placement` whose rectangle is the part of the window the picture covers and whose new `crop` field is the part of the picture shown. A zoomed picture still smaller than the window along an axis stays centred there; a bigger one always covers the window. Pan clamps at the edges, and panning past an edge is not stored up for later. `Placement` lost `Eq`, because `crop` is `f32`.
- `lumen-render` presenter: a `zoom` field and `fit_placement()`. `placement()` applies the zoom, and smooths sampling when zoomed unless Scaling is sharp fit. The shader applies the crop before the rotation (`shader.wgsl`).
- `lumen-input` `gestures.rs`: a `Pinch` recogniser with `PinchConfig::slop_px`, `PinchMove {ratio, from, to}`, `active()` and `deciding()`. A pinch is the spread of the two fingers changing by the slop, and by more than their midpoint travelled. Midpoint travel of half the slop, and more than the spread change, decides it is a scroll instead.
- `lumen-app` `shell/touch.rs`: `TouchTrackpad::set_picture(fit, window)`, `zoom()`, `fit_picture()`, and `TouchResult::zoomed`. While a two-finger touch is undecided, its updates are held back from the Host. Then they go either to the Touch mode recogniser (scroll, two-finger tap) or are dropped (pinch, after letting go of any drag). Pinch slop is 30 points.
- `StreamView` gained `crop`, so Direct touch and Touch passthrough land on the zoomed picture.
- `shell/mod.rs` syncs `presenter.zoom`. A new Stream starts fitted. A restart of the same Stream keeps the zoom.
- New action `FitPicture` (`fit_picture`), default Key combo prefix+F, shown as "Fit picture" on the ⋯ panel and the edge menu. It resets to the fit. Pinching in past the fit also lands exactly on the fit.
- Tests:
  - placement unit tests: clamps, pan inside the picture, reset, crop, resize;
  - `Pinch` unit tests;
  - `crates/lumen-app/tests/pinch_zoom.rs`: a pinch zooms and sends no click or scroll; pan; side-by-side scroll still scrolls; taps and the two-finger tap still click; Direct touch lands on the zoomed picture; Fit picture; Touch passthrough leaves pinches to the Host; and a headless GPU render of a 1920x1080 Stream in a 1179x2556 window, zoomed 3x, compared pixel by pixel against the 1:1 render through the touch mapping. That render ran on this machine's GPU (radv).

## Decisions

- Reset is the Fit picture Key combo or button, and pinching back in. There is no double-tap reset, because a one-finger double tap is already a double click on the Host in every Touch mode.
- Touch passthrough does not zoom. It gives every finger, pinches too, to the Host, by definition.
- Direct touch still moves the Host pointer to the first finger as it lands, before a second finger can come. That is harmless: it is not a click.

## Tried and failed

The first version let the Trackpad start scrolling before the pinch was recognised. That sent the Host small back-and-forth scroll packets. It is fixed by holding a two-finger touch back until the pinch recogniser decides.

## Not verified

On a real phone (iPhone or Android), none of this has been checked:

- how the pinch feels;
- whether the 30-point slop is right;
- whether scrolling with two fingers feels delayed by the hold-back (about 15 points of travel).

This needs a person with the phone. The iPhone harness was not used, because a pinch needs two real fingers.
