# T198 journal: T106's skipped check on the person's own iPhone over Tailscale

Result: not run. It waits for the person (blocked as CONFIRM; the ask has the steps). No product code changed.

Why a person: the check needs an iPhone with mobile service. The rig's iPhone 15 Pro has none (T106 saw SOS in its status bar). That phone was also held by another session at the time. No agent can drive the person's own iPhone.

## What the check covers (2026-12-29)

- Pairing and a Stream at the Tailscale address.
- The picture smooth at 120 Hz.
- Wi-Fi off mid-Stream, so the phone moves to mobile data and the Stream reconnects.
- The network where a Stream once froze.

The ask tells the person to pick 120 in Settings first, because Frame rate defaults to a fixed rate. A black iPhone screen after a resumed Stream is B35, caused by the Host's own stream-display script, which Sunshine's apps.json still runs. The ask says to report a black screen as that.

## Already passed on the rig, not rerun here

- T106: Wi-Fi off and on over Tailscale. Reconnect notice, then the Stream resumed.
- T107: 18 Mbps slow link over Tailscale. Slow link notice, then the picture moved again at a lower bitrate.

## Checked today, so the try does not fail on setup

- The desktop's own Sunshine (the Host) is running.
- From the T490 over Tailscale: port 47989 (serverinfo) answered, and port 47990 (web page) answered with 401, which asks for a login. A PIN can be typed on that page from away.
- This checks those two ports only. No Stream was started.
- Release v0.6.3 has lumen-ios.ipa.

## Not verified

- Every part of the check: Pairing and Stream from the person's iPhone away from home, 120 Hz smoothness there, the real Wi-Fi to mobile data move, and the network that once froze. Reason: it needs the person's phone.
- The Stream's UDP ports over Tailscale to the desktop's Sunshine were not tried today.
