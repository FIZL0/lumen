"""A stand-in for a desktop's idle lock on a private session bus, for scripts/keep-awake-check.sh: it owns
org.freedesktop.ScreenSaver and prints each Inhibit and UnInhibit call.

Usage (DBUS_SESSION_BUS_ADDRESS names the private bus; never the person's own):
  uv run --no-project --with dbus-next python -I screensaver-bus.py
"""

import asyncio

from dbus_next.aio import MessageBus
from dbus_next.service import ServiceInterface, method


class ScreenSaver(ServiceInterface):
    def __init__(self):
        super().__init__("org.freedesktop.ScreenSaver")

    @method()
    def Inhibit(self, application: "s", reason: "s") -> "u":  # noqa: F821
        print(f"inhibit {application}: {reason}", flush=True)
        return 67

    @method()
    def UnInhibit(self, cookie: "u"):  # noqa: F821
        print(f"uninhibit {cookie}", flush=True)


async def main():
    bus = await MessageBus().connect()
    bus.export("/org/freedesktop/ScreenSaver", ScreenSaver())
    await bus.request_name("org.freedesktop.ScreenSaver")
    print("ready", flush=True)
    await bus.wait_for_disconnect()


asyncio.run(main())
