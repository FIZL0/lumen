"""Whether an X server's own screensaver starts, for scripts/keep-awake-check.sh: sets its timeout, waits untouched,
and prints 1 when the screensaver is on, else 0.

Usage (DISPLAY names a throwaway X server; never the person's own):
  uv run --no-project --with python-xlib python -I x11idle.py TIMEOUT_SECONDS WAIT_SECONDS
"""

import sys
import time

from Xlib import X
from Xlib.display import Display
from Xlib.ext import screensaver

timeout, wait = int(sys.argv[1]), float(sys.argv[2])
display = Display()
display.set_screen_saver(timeout, 0, X.PreferBlanking, X.DefaultExposures)
display.force_screen_saver(X.ScreenSaverReset)
display.sync()
time.sleep(wait)
state = display.screen().root.screensaver_query_info().state
print(1 if state == screensaver.StateOn else 0)
