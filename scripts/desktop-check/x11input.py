"""Keys, mouse and screenshots on a standalone X server (Xvfb), for scripts/desktop-check.sh.

The X11 counterpart of vkbd.py and vpointer.py: input goes in through XTEST, as a real keyboard and mouse
would, and a passive key grab on the root window stands in for a window manager's shortcuts.

Usage (DISPLAY names the check's own Xvfb; never the person's own display):
  uv run --no-project --with python-xlib python -I x11input.py STEP...
Steps run in order:
    focus           wait (up to 20 s) for a top-level window, give it the input focus and put the pointer in
                    its middle; prints "focused 0xID WxH"
    shortcuts       grab Super+T, Alt+Tab and Super+Esc on the root window, as a window manager binds its
                    shortcuts; the "report" step says which of them fired
    tap:CODE        press and release the key with Linux key code CODE (KEY_A 30, KEY_LEFTMETA 125, ...)
    down:CODE       press it
    up:CODE         release it
    move:DX,DY      relative pointer motion
    click:BTN       press and release X button BTN (1 left, 2 middle, 3 right)
    scroll:N        N wheel notches down (negative: up)
    wait:MS         wait MS milliseconds
    shot:PATH       write the whole screen to PATH as a binary PPM
    report          print "fired:NAME" for each shortcut that fired (super-t, alt-tab, super-esc), then "done"
"""

import sys
import time

from Xlib import X, XK, display
from Xlib.ext import xtest

# Linux key codes are X key codes less 8 (the evdev rules every X server uses today).
EVDEV_OFFSET = 8


def top_level(d):
    """The first viewable child of the root window: with no window manager, the client's own window."""
    for child in d.screen().root.query_tree().children:
        attrs = child.get_attributes()
        geo = child.get_geometry()
        if attrs.map_state == X.IsViewable and geo.width > 1 and geo.height > 1:
            return child, geo
    return None, None


def shortcut_grabs(d):
    """Passive grabs on the root window, as a window manager makes for its shortcuts."""
    root = d.screen().root
    grabs = {}
    for name, keysym, mods in (
        ("super-t", XK.XK_t, X.Mod4Mask),
        ("alt-tab", XK.XK_Tab, X.Mod1Mask),
        ("super-esc", XK.XK_Escape, X.Mod4Mask),
    ):
        code = d.keysym_to_keycode(keysym)
        # NumLock (Mod2) and CapsLock (Lock) change the state; grab every mix, as window managers do.
        for extra in (0, X.LockMask, X.Mod2Mask, X.LockMask | X.Mod2Mask):
            root.grab_key(code, mods | extra, False, X.GrabModeAsync, X.GrabModeAsync)
        grabs[(code, mods)] = name
    d.sync()
    return grabs


def main(steps):
    d = display.Display()
    grabs = {}
    fired = []

    def drain():
        while d.pending_events():
            ev = d.next_event()
            if ev.type == X.KeyPress:
                for (code, mods), name in grabs.items():
                    if ev.detail == code and ev.state & mods == mods:
                        fired.append(name)

    for step in steps:
        cmd, _, arg = step.partition(":")
        if cmd == "focus":
            deadline = time.monotonic() + 20
            win, geo = top_level(d)
            while win is None and time.monotonic() < deadline:
                time.sleep(0.2)
                win, geo = top_level(d)
            if win is None:
                print("no window", flush=True)
                return 1
            win.set_input_focus(X.RevertToPointerRoot, X.CurrentTime)
            d.screen().root.warp_pointer(geo.x + geo.width // 2, geo.y + geo.height // 2)
            d.sync()
            print(f"focused {win.id:#x} {geo.width}x{geo.height}", flush=True)
        elif cmd == "shortcuts":
            grabs = shortcut_grabs(d)
        elif cmd in ("tap", "down", "up"):
            code = int(arg) + EVDEV_OFFSET
            if cmd in ("tap", "down"):
                xtest.fake_input(d, X.KeyPress, code)
            if cmd in ("tap", "up"):
                xtest.fake_input(d, X.KeyRelease, code)
            d.sync()
            time.sleep(0.03)
        elif cmd == "move":
            dx, dy = (int(v) for v in arg.split(","))
            # detail 1: relative motion.
            xtest.fake_input(d, X.MotionNotify, detail=1, x=dx, y=dy)
            d.sync()
            time.sleep(0.03)
        elif cmd == "click":
            xtest.fake_input(d, X.ButtonPress, int(arg))
            xtest.fake_input(d, X.ButtonRelease, int(arg))
            d.sync()
        elif cmd == "scroll":
            n = int(arg)
            button = 5 if n > 0 else 4
            for _ in range(abs(n)):
                xtest.fake_input(d, X.ButtonPress, button)
                xtest.fake_input(d, X.ButtonRelease, button)
                d.sync()
                time.sleep(0.05)
        elif cmd == "wait":
            time.sleep(int(arg) / 1000)
        elif cmd == "shot":
            screen = d.screen()
            w, h = screen.width_in_pixels, screen.height_in_pixels
            raw = screen.root.get_image(0, 0, w, h, X.ZPixmap, 0xFFFFFFFF).data
            # 32 bits per pixel, BGRX: keep RGB.
            rgb = bytearray(w * h * 3)
            rgb[0::3] = raw[2::4]
            rgb[1::3] = raw[1::4]
            rgb[2::3] = raw[0::4]
            with open(arg, "wb") as f:
                f.write(f"P6\n{w} {h}\n255\n".encode())
                f.write(rgb)
        elif cmd == "report":
            d.sync()
            drain()
            for name in fired:
                print(f"fired:{name}", flush=True)
            print("done", flush=True)
        else:
            print(f"unknown step {step}", file=sys.stderr)
            return 2
        drain()
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
