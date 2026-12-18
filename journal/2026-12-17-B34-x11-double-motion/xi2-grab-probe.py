"""Probe: XI2 raw motion on the root while a core pointer grab (owner_events as argv[1]) is held."""
import sys
import time

import xcffib
import xcffib.xproto as xp
import xcffib.xinput as xi
import xcffib.xtest as xt

owner = sys.argv[1] == "1"
grab = sys.argv[2] == "1"
c = xcffib.connect()
x = c(xi.key)
v = x.XIQueryVersion(2, 3).reply()
print("xi", v.major_version, v.minor_version)
s = c.get_setup().roots[0]
root = s.root
w = c.generate_id()
c.core.CreateWindow(s.root_depth, w, root, 0, 0, 800, 600, 0, xp.WindowClass.InputOutput, s.root_visual, 0, [])
c.core.MapWindow(w)
c.flush()
time.sleep(0.3)
x.XISelectEvents(root, 1, [xi.EventMask.synthetic(deviceid=1, mask_len=1, mask=[xi.XIEventMask.RawMotion])])
c.flush()
if grab:
    r = c.core.GrabPointer(owner, w, xp.EventMask.PointerMotion | xp.EventMask.ButtonPress, xp.GrabMode.Async,
                           xp.GrabMode.Async, w, 0, 0).reply()
    print("grab status", r.status)
t = c(xt.key)
MOTION = 6
c.flush()
time.sleep(0.2)
while c.poll_for_event():
    pass
for dx, dy in [(10, 0), (10, 0), (0, -10)]:
    t.FakeInput(MOTION, 1, 0, xcffib.NONE, dx, dy, 0)
    c.flush()
    time.sleep(0.1)
time.sleep(0.3)
while True:
    e = c.poll_for_event()
    if e is None:
        break
    if isinstance(e, xi.RawMotionEvent):
        print("raw dev", e.deviceid, "src", e.sourceid, "time", e.time, "vals", [a.integral for a in e.axisvalues_raw])
    else:
        print("other", type(e).__name__)
