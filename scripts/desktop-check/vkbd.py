"""A virtual keyboard for a nested Wayland compositor, for scripts/desktop-check.sh and
scripts/app-user.sh.

It presses keys by their Linux key codes (KEY_* in linux/input-event-codes.h) with the standard US keymap, so the
client gets the same key codes a real keyboard sends. The compositor does not work out Super, Alt, Ctrl and Shift
from a virtual keyboard's presses, so each press or release of one also sends the modifiers now held. One keyboard serves the whole run (wtype makes a new one per call,
and remaps every key to a code of its own).

Usage (WAYLAND_DISPLAY names the nested compositor; never the person's own):
  uv run --no-project --with pywayland python -I vkbd.py STEP...
    down:KEY    press KEY and keep it down: a Linux key code, or a name (KEYS below: a, ctrl, enter, f1, ...)
    up:KEY      release it
    tap:KEY     press and release
    key:COMBO   press names joined by + together, then release them: key:ctrl+alt+shift+s
    type:TEXT   type TEXT (printable ASCII)
    wait:MS     wait MS milliseconds
    -           (last) print "ready", then read more steps from stdin, one per line, until it closes; each line is
                answered with "done", or "error: ..." and nothing pressed. The keyboard stays there meanwhile, so
                the focused window keeps its keyboard focus.
"""

import os
import subprocess
import sys
import tempfile
import time

from pywayland.client import Display
from pywayland.protocol.wayland import WlSeat
from pywayland.protocol_core import Argument, ArgumentType, Global, Interface, Proxy, Resource


# zwp_virtual_keyboard_v1 (wlroots' virtual-keyboard-unstable-v1), which pywayland does not ship.
class VirtualKeyboardManager(Interface):
    name = "zwp_virtual_keyboard_manager_v1"
    version = 1


class VirtualKeyboard(Interface):
    name = "zwp_virtual_keyboard_v1"
    version = 1


class VirtualKeyboardManagerProxy(Proxy[VirtualKeyboardManager]):
    interface = VirtualKeyboardManager

    @VirtualKeyboardManager.request(
        Argument(ArgumentType.Object, interface=WlSeat),
        Argument(ArgumentType.NewId, interface=VirtualKeyboard),
    )
    def create_virtual_keyboard(self, seat):
        return self._marshal_constructor(0, VirtualKeyboard, seat)


class VirtualKeyboardProxy(Proxy[VirtualKeyboard]):
    interface = VirtualKeyboard

    @VirtualKeyboard.request(
        Argument(ArgumentType.Uint), Argument(ArgumentType.FileDescriptor), Argument(ArgumentType.Uint)
    )
    def keymap(self, format, fd, size):
        self._marshal(0, format, fd, size)

    @VirtualKeyboard.request(Argument(ArgumentType.Uint), Argument(ArgumentType.Uint), Argument(ArgumentType.Uint))
    def key(self, time, key, state):
        self._marshal(1, time, key, state)

    # Requests are numbered by their order, so it must stay between key and destroy.
    @VirtualKeyboard.request(
        Argument(ArgumentType.Uint), Argument(ArgumentType.Uint), Argument(ArgumentType.Uint), Argument(ArgumentType.Uint)
    )
    def modifiers(self, depressed, latched, locked, group):
        self._marshal(2, depressed, latched, locked, group)

    @VirtualKeyboard.request(version=1)
    def destroy(self):
        self._marshal(3)
        self._destroy()


for iface, proxy in ((VirtualKeyboardManager, VirtualKeyboardManagerProxy), (VirtualKeyboard, VirtualKeyboardProxy)):
    iface._gen_c()
    iface.proxy_class = proxy
    iface.resource_class = type(iface.__name__ + "Resource", (Resource,), {"interface": iface})
    iface.global_class = type(iface.__name__ + "Global", (Global,), {"interface": iface})

XKB_V1 = 1

# Key codes by name: the characters of the US layout without Shift, then the named keys.
KEYS = {}
for first, row in ((2, "1234567890-="), (16, "qwertyuiop[]"), (30, "asdfghjkl;'`"), (43, "\\zxcvbnm,./"), (57, " ")):
    KEYS.update({char: first + i for i, char in enumerate(row)})
SHIFTED = dict(zip('!@#$%^&*()_+{}:"~|<>?', "1234567890-=[];'`\\,./"))
KEYS.update({f"f{i}": 58 + i for i in range(1, 11)})
KEYS.update(
    esc=1, backspace=14, tab=15, enter=28, ctrl=29, shift=42, alt=56, space=57, f11=87, f12=88, rctrl=97, ralt=100,
    home=102, up=103, pageup=104, left=105, right=106, end=107, down=108, pagedown=109, insert=110, delete=111,
    super=125, menu=127,
)
# The bit each modifier key sets in the keymap's modifier mask (Shift, Control, Mod1 for Alt, Mod4 for Super).
MODIFIERS = {42: 1, 54: 1, 29: 4, 97: 4, 56: 8, 100: 8, 125: 64, 126: 64}


def key_code(name):
    """The key code of `name` in KEYS."""
    if name in KEYS:
        return KEYS[name]
    raise ValueError(f"no key {name!r}")


def presses(step):
    """The (code, down) presses of one step; ValueError when it is no step."""
    what, _, arg = step.partition(":")
    if what in ("down", "up", "tap"):
        code = int(arg) if arg.isdecimal() else key_code(arg)
        return [(code, down) for down in (True, False) if what == "tap" or down == (what == "down")]
    if what == "key":
        codes = [key_code(name) for name in arg.lower().split("+")]
        return [(c, True) for c in codes] + [(c, False) for c in reversed(codes)]
    if what == "type":
        out = []
        for char in arg:
            plain = SHIFTED.get(char, char.lower())
            tap = [(key_code(plain), True), (key_code(plain), False)]
            shifted = plain != char
            out += [(KEYS["shift"], True), *tap, (KEYS["shift"], False)] if shifted else tap
        return out
    raise ValueError(f"bad step {step!r}")


def main(steps):
    display = Display()
    display.connect()
    found = {}

    def on_global(registry, name, interface, version):
        if interface == "wl_seat" and "seat" not in found:
            found["seat"] = registry.bind(name, WlSeat, 1)
        elif interface == VirtualKeyboardManager.name:
            found["manager"] = registry.bind(name, VirtualKeyboardManager, 1)

    registry = display.get_registry()
    registry.dispatcher["global"] = on_global
    display.roundtrip()
    if "manager" not in found or "seat" not in found:
        sys.exit("vkbd: the compositor offers no virtual keyboard (zwp_virtual_keyboard_manager_v1) or seat")

    keymap = subprocess.run(
        ["xkbcli", "compile-keymap", "--layout", "us"], check=True, capture_output=True
    ).stdout + b"\0"
    with tempfile.TemporaryFile() as f:
        f.write(keymap)
        f.flush()
        kbd = found["manager"].create_virtual_keyboard(found["seat"])
        kbd.keymap(XKB_V1, f.fileno(), len(keymap))
        display.roundtrip()
    # The new keyboard makes the compositor send the focused client a fresh keymap and enter: a key pressed
    # before that lands is folded into the enter and never arrives as a press.
    time.sleep(0.3)

    start = time.monotonic()
    held = set()

    def send(code, down):
        kbd.key(int((time.monotonic() - start) * 1000), code, 1 if down else 0)
        (held.add if down else held.discard)(code)
        if code in MODIFIERS:
            mask = 0
            for key in held:
                mask |= MODIFIERS.get(key, 0)
            kbd.modifiers(mask, 0, 0, 0)
        display.flush()
        time.sleep(0.04)

    def run(step):
        if step.startswith("wait:"):
            display.flush()
            time.sleep(int(step[5:]) / 1000)
            return
        for code, down in presses(step):
            send(code, down)

    stay = steps[-1:] == ["-"]
    for step in steps[:-1] if stay else steps:
        try:
            run(step)
        except ValueError as e:
            sys.exit(f"vkbd: {e}")
    if stay:
        print("ready", flush=True)
        for line in sys.stdin:
            try:
                run(line.rstrip("\n"))
                print("done", flush=True)
            except ValueError as e:
                print(f"error: {e}", flush=True)
    for code in list(held):
        send(code, False)
    display.roundtrip()
    kbd.destroy()
    display.disconnect()


if __name__ == "__main__":
    if os.environ.get("WAYLAND_DISPLAY", "") in ("", "wayland-0", "wayland-1") and not os.environ.get(
        "VKBD_NESTED_OK"
    ):
        # The person's own session is wayland-0 or -1 in the shared runtime folder: refuse unless the caller
        # says the display is a nested one (desktop-check.sh runs sway in a runtime folder of its own).
        sys.exit("vkbd: set VKBD_NESTED_OK=1 to confirm WAYLAND_DISPLAY is a nested compositor")
    main(sys.argv[1:])
