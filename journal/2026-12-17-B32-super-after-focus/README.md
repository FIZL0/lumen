# B32: Super reaches the Host again after the window lost focus (2026-12-17)

Goal: fix B32, "Super never reaches the Host on Wayland". With Input grab on, Super (evdev 125) sent no LeftSuper
packet, and Super+T arrived at the Host as T with modifiers 00. Found by `scripts/desktop-check.sh` in a headless sway.

## What was done

1. Reproduced on main's code (commit ecd574f) by running `scripts/desktop-check.sh` (headless sway, local Test host in
   docker). It failed exactly as reported: "FAIL: the Host got Super (LeftSuper)" and "FAIL: the Host got T with Super
   held". Every other step passed. The Host's key log (`target/desktop-check/host-keys.txt`) showed for Super+T only
   `keyCode [8054] modifiers [00]` (T, no Super) and no 805B packet at all. Alt+Tab came as `8009 modifiers [04]`.
2. Cause: not the winit key mapping (winit 0.30 maps evdev 125 to KeyCode::SuperLeft, and lumen maps that to LeftSuper)
   and not the keyboard state. The combo engine drops Super whenever its Input grab is off. The shell turned the
   engine's grab off on `WindowEvent::Focused(false)` and never turned it back on at `Focused(true)`. sway sends the
   window a keyboard leave and enter when a new keyboard is added (the check's virtual keyboard, once per `vkbd.py`
   run). So after the first stats Key combo the engine stayed ungrabbed for the rest of the Stream. On a real desktop
   the same happens after any focus loss (click elsewhere and back): Input grab "Always" or "Fullscreen" stayed off for
   the rest of the Stream. Alt and Esc pass through without the grab, which is why only Super was lost.
3. Fix: new module `crates/lumen-app/src/shell/stream_focus.rs` (`lost`, `gained`, `set_engine_grab`). The shell's
   `Focused(false)` uses `lost`, `apply_grab_choice` uses `gained`, and `Focused(true)` now calls `apply_grab_choice`,
   so the grab comes back as the Input grab setting wants: Always; Fullscreen in a fullscreen window; Off leaves it to
   the Key combo.
4. Unit tests in `stream_focus.rs`: `super_reaches_the_host_after_focus_comes_back` (the path that dropped it: grab on,
   focus lost, Super dropped while ungrabbed, focus back, then Super gives LeftSuper and T carries the META modifier),
   `focus_lost_lifts_held_keys`, and `focus_back_follows_the_setting`.
5. After the fix, `scripts/desktop-check.sh` passes every step ("desktop-check: OK"), including "the Host got Super
   (LeftSuper)" and "the Host got T with Super held". `host-keys.txt` shows `805B modifiers [10]`, then `8054 modifiers [08]`.

## What failed first

None.

## Follow-ups filed

- B32 is fixed here; the desktop-check run is the Wayland evidence.

## Not verified

a. On the person's own Hyprland, and on X11, Windows and macOS. The headless sway check covers only the Wayland path.
   The change is shared shell code, so the other platforms were only compile-checked by the gate on Linux (the cfg arms
   are unchanged).
b. The cursor coming back locked when focus returns with Input grab Always. It was not checked by eye: the headless run
   has no mouse.
