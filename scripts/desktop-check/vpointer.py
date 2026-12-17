"""A virtual pointer for a nested Wayland compositor, for scripts/desktop-check.sh.

One zwlr_virtual_pointer_v1 (wlr-virtual-pointer-unstable-v1) that lives for the whole run. A pointer made
and dropped per call (wlrctl) never reaches the window: the seat only gains its pointer when the device appears,
so the client binds wl_pointer after the motion is already gone, and loses it again when the device goes. Here
the pointer appears first, the client gets its wl_pointer, and steps come in later.

Usage (WAYLAND_DISPLAY names the nested compositor; never the person's own):
  uv run --no-project --with pywayland python -I vpointer.py [STEP...]
It prints "ready" once the pointer exists, runs the STEPs given, then reads more steps from stdin, one or more
per line, until stdin closes:
    warp:X,Y       put the pointer at X,Y of the layout (absolute motion; WIDTHxHEIGHT from VPOINTER_LAYOUT,
                   default 1920x1080)
    move:DX,DY     relative motion by DX,DY
    down:BTN       press button BTN (Linux code: BTN_LEFT 272, BTN_RIGHT 273, BTN_MIDDLE 274)
    up:BTN         release it
    click:BTN      press and release
    scroll:N       N wheel notches down (negative: up), vertical
    hscroll:N      N notches right (negative: left)
    wait:MS        wait MS milliseconds
"""

import os
import sys
import time

from pywayland.client import Display
from pywayland.protocol.wayland import WlSeat
from pywayland.protocol_core import Argument, ArgumentType, Global, Interface, Proxy, Resource


# zwlr_virtual_pointer_v1, which pywayland does not ship.
class VirtualPointerManager(Interface):
    name = "zwlr_virtual_pointer_manager_v1"
    version = 1


class VirtualPointer(Interface):
    name = "zwlr_virtual_pointer_v1"
    version = 1


class VirtualPointerManagerProxy(Proxy[VirtualPointerManager]):
    interface = VirtualPointerManager

    @VirtualPointerManager.request(
        Argument(ArgumentType.Object, interface=WlSeat, nullable=True),
        Argument(ArgumentType.NewId, interface=VirtualPointer),
    )
    def create_virtual_pointer(self, seat):
        return self._marshal_constructor(0, VirtualPointer, seat)


# Requests are numbered by their order in the protocol, so every one up to the last used stays here.
class VirtualPointerProxy(Proxy[VirtualPointer]):
    interface = VirtualPointer

    @VirtualPointer.request(Argument(ArgumentType.Uint), Argument(ArgumentType.Fixed), Argument(ArgumentType.Fixed))
    def motion(self, time, dx, dy):
        self._marshal(0, time, dx, dy)

    @VirtualPointer.request(
        Argument(ArgumentType.Uint),
        Argument(ArgumentType.Uint),
        Argument(ArgumentType.Uint),
        Argument(ArgumentType.Uint),
        Argument(ArgumentType.Uint),
    )
    def motion_absolute(self, time, x, y, x_extent, y_extent):
        self._marshal(1, time, x, y, x_extent, y_extent)

    @VirtualPointer.request(Argument(ArgumentType.Uint), Argument(ArgumentType.Uint), Argument(ArgumentType.Uint))
    def button(self, time, button, state):
        self._marshal(2, time, button, state)

    @VirtualPointer.request(Argument(ArgumentType.Uint), Argument(ArgumentType.Uint), Argument(ArgumentType.Fixed))
    def axis(self, time, axis, value):
        self._marshal(3, time, axis, value)

    @VirtualPointer.request()
    def frame(self):
        self._marshal(4)

    @VirtualPointer.request(Argument(ArgumentType.Uint))
    def axis_source(self, axis_source):
        self._marshal(5, axis_source)

    @VirtualPointer.request(Argument(ArgumentType.Uint), Argument(ArgumentType.Uint))
    def axis_stop(self, time, axis):
        self._marshal(6, time, axis)

    @VirtualPointer.request(
        Argument(ArgumentType.Uint), Argument(ArgumentType.Uint), Argument(ArgumentType.Fixed), Argument(ArgumentType.Int)
    )
    def axis_discrete(self, time, axis, value, discrete):
        self._marshal(7, time, axis, value, discrete)

    @VirtualPointer.request()
    def destroy(self):
        self._marshal(8)
        self._destroy()


for iface, proxy in ((VirtualPointerManager, VirtualPointerManagerProxy), (VirtualPointer, VirtualPointerProxy)):
    iface._gen_c()
    iface.proxy_class = proxy
    iface.resource_class = type(iface.__name__ + "Resource", (Resource,), {"interface": iface})
    iface.global_class = type(iface.__name__ + "Global", (Global,), {"interface": iface})

AXIS_VERTICAL, AXIS_HORIZONTAL = 0, 1
AXIS_SOURCE_WHEEL = 0
# One wheel notch is 15 in wl_pointer.axis units, as libinput reports a mouse wheel.
NOTCH = 15.0


def main(steps):
    width, _, height = os.environ.get("VPOINTER_LAYOUT", "1920x1080").partition("x")
    width, height = int(width), int(height)
    display = Display()
    display.connect()
    found = {}

    offered = []

    def on_global(registry, name, interface, version):
        offered.append(interface)
        if interface == "wl_seat" and "seat" not in found:
            found["seat"] = registry.bind(name, WlSeat, 1)
        elif interface == VirtualPointerManager.name:
            found["manager"] = registry.bind(name, VirtualPointerManager, 1)

    registry = display.get_registry()
    registry.dispatcher["global"] = on_global
    display.roundtrip()
    if "manager" not in found or "seat" not in found:
        sys.exit(
            "vpointer: the compositor offers no virtual pointer (zwlr_virtual_pointer_manager_v1) or seat; it offers "
            + " ".join(sorted(offered))
        )
    ptr = found["manager"].create_virtual_pointer(found["seat"])
    display.roundtrip()
    print("ready", flush=True)

    start = time.monotonic()

    def now():
        return int((time.monotonic() - start) * 1000)

    def send(*calls):
        for call in calls:
            call()
        ptr.frame()
        display.flush()
        time.sleep(0.04)

    held = set()

    def run(step):
        what, _, arg = step.partition(":")
        if what == "wait":
            display.flush()
            time.sleep(int(arg) / 1000)
        elif what == "warp":
            x, y = (int(v) for v in arg.split(","))
            send(lambda: ptr.motion_absolute(now(), x, y, width, height))
        elif what == "move":
            dx, dy = (float(v) for v in arg.split(","))
            send(lambda: ptr.motion(now(), dx, dy))
        elif what in ("down", "up", "click"):
            code = int(arg)
            if what in ("down", "click"):
                send(lambda: ptr.button(now(), code, 1))
                held.add(code)
            if what in ("up", "click"):
                send(lambda: ptr.button(now(), code, 0))
                held.discard(code)
        elif what in ("scroll", "hscroll"):
            axis = AXIS_VERTICAL if what == "scroll" else AXIS_HORIZONTAL
            n = int(arg)
            send(
                lambda: ptr.axis_source(AXIS_SOURCE_WHEEL),
                lambda: ptr.axis_discrete(now(), axis, n * NOTCH, n),
            )
            send(lambda: ptr.axis_source(AXIS_SOURCE_WHEEL), lambda: ptr.axis_stop(now(), axis))
        else:
            sys.exit(f"vpointer: bad step {step}")

    for step in steps:
        run(step)
    for line in sys.stdin:
        for step in line.split():
            run(step)
        print("done", flush=True)
    for code in held:
        send(lambda: ptr.button(now(), code, 0))
    display.roundtrip()
    ptr.destroy()
    display.disconnect()


if __name__ == "__main__":
    if os.environ.get("WAYLAND_DISPLAY", "") in ("", "wayland-0", "wayland-1") and not os.environ.get(
        "VKBD_NESTED_OK"
    ):
        # The person's own session is wayland-0 or -1 in the shared runtime folder: refuse unless the caller
        # says the display is a nested one (desktop-check.sh runs sway in a runtime folder of its own).
        sys.exit("vpointer: set VKBD_NESTED_OK=1 to confirm WAYLAND_DISPLAY is a nested compositor")
    main(sys.argv[1:])
