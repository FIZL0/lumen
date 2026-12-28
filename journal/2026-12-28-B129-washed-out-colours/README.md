# B129: washed-out colours on an HDR-capable Wayland desktop

Date: 2026-12-28. Branch `task/B129`, taken in a control session.

The person reported washed-out colours in Settings and in the Stream on this desktop (Hyprland, RADV).

## Cause

- `Gpu::new` took the first non-sRGB surface format. On this desktop the Wayland surface lists `Rgba16Float` first (`vulkaninfo`), before the 8-bit formats.
- wgpu's `SurfaceColorSpace::Auto` gives a float surface a linear colour space. lumen and egui write encoded sRGB values, so the sRGB curve was applied twice.
- The UI and the Stream share the surface, so both were wrong.

## Fix

`surface_format` picks `Bgra8Unorm` or `Rgba8Unorm` first, then another non-sRGB format that is not float, then whatever is there.

## Checked (reproduced: before the fix, main shows the wrong colours)

The lumen window on this desktop, captured with grim, most common stripe colours (designed: 2b2e33 and 303338):

| | stripes |
|---|---|
| before | 72757b, 787b81 |
| after | 2b2e33, 303338 |

Pictures: before.png, after.png. Unit test: `a_float_surface_format_is_the_last_choice`.

## Not verified

- A Stream with the fixed build: not connected to a Host here. It is drawn on the same surface.
- macOS and Windows: not run. Both list an 8-bit format, and that is still what is picked.
- lumen crashed when its window was closed during these checks. That is B67, not this.
