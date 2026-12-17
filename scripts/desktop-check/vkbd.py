"""A virtual keyboard for a nested Wayland compositor, for scripts/desktop-check.sh.

It presses keys by their Linux key codes (KEY_* in linux/input-event-codes.h) with the standard US keymap, so the
client gets the same key codes a real keyboard sends, and the compositor updates Super, Alt, Ctrl and Shift from
the presses as it does for a real keyboard. One keyboard serves the whole run (wtype makes a new one per call,
and remaps every key to a code of its own).

Usage (WAYLAND_DISPLAY names the nested compositor; never the person's own):
  uv run --no-project --with pywayland python -I vkbd.py STEP...
    down:CODE   press key CODE and keep it down
    up:CODE     release it
    tap:CODE    press and release
    wait:MS     wait MS milliseconds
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

    # Unused, but requests are numbered by their order, so it must stay between key and destroy.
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

    def send(code, down):
        kbd.key(int((time.monotonic() - start) * 1000), code, 1 if down else 0)
        display.flush()
        time.sleep(0.04)

    held = set()
    for step in steps:
        what, _, arg = step.partition(":")
        if what == "wait":
            display.flush()
            time.sleep(int(arg) / 1000)
            continue
        code = int(arg)
        if what in ("down", "tap"):
            send(code, True)
            held.add(code)
        if what in ("up", "tap"):
            send(code, False)
            held.discard(code)
        if what not in ("down", "up", "tap"):
            sys.exit(f"vkbd: bad step {step}")
    for code in held:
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
