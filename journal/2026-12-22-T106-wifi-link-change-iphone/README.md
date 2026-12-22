# T106 journal: Wi-Fi link change on the iPhone 15 Pro over Tailscale

Result: the Wi-Fi off and on part passed. The real Wi-Fi to mobile data move was not done: the rig's phone has no mobile service.

Pictures: [wifi-off-notice.png](wifi-off-notice.png) (the reconnecting notice during the outage) and [wifi-back-picture.png](wifi-back-picture.png) (the picture live after Wi-Fi came back).

## What was done (2026-12-22)

- The Mac did not answer, so the iOS app was built on this desktop: `scripts/build-ios-linux.sh`, through `scripts/iphone-check.sh build`. It was signed, and the Test host was started bound to the desktop's Tailscale address, 100.90.204.78:57989.
- The first phone run failed at pairing ("No pairing request is waiting after 30s"). The phone's Tailscale VPN was off: `tailscale status` showed iphone-15-pro-1 offline for 3 h.
- Tailscale was turned on in the phone's Tailscale app, and the phone step was rerun: PASS. The phone paired, the Stream went live, and the trackpad and keyboard reached the Host.
- The phone has no mobile service (the status bar shows SOS), so a true move from Wi-Fi to mobile data cannot be done on the rig. Instead, the phone's Wi-Fi was turned off in Control Center during the Stream, then back on. This is the same as the phone losing its path to the Host over Tailscale and then getting it back. The move to mobile data would also bring a new local address under the same Tailscale address; this does not test that.

### Round 1

Control Center stayed open over lumen (a tap-to-close mistake).

- Wi-Fi off at 06:52:17 UTC.
- lumen logged at 06:52:21.5 "the Host stopped answering ... the Stream is lost silent_seconds=4.0", then "starting the Stream again".
- serverinfo retries every 5 s (06:52:26, :31, :37).
- Wi-Fi back on at 06:52:38.4; /resume at 06:52:38.45; RTSP PLAY 200 at 06:52:38.56.
- The picture was live afterwards; the clock moved between screenshots.

### Round 2

Control Center closed, lumen on screen.

- Wi-Fi off at 06:53:54.3; lost at 06:53:56.9 (4 s silent).
- The notice "The Host stopped answering (it restarted, or the network changed): reconnecting…" was shown in every screenshot during the outage (wifi-off-notice.png).
- Wi-Fi on at 06:54:09.7; /resume at 06:54:12.8; PLAY 200 at 06:54:12.95.
- The notice was gone and the picture was live (wifi-back-picture.png).
- The Stream never ended, and the Host was not picked again.

## Put back

- The phone's Tailscale VPN was turned off again. The Tailscale app's own switch was greyed out (disabled to WebDriverAgent), so it was turned off from Control Center's VPN tile.
- The phone's lock was released.
- The Test host was stopped.

## Not verified

- The true Wi-Fi to mobile data handover (a new local address and interface while Tailscale keeps its address). The rig's phone has no mobile service; this needs a person with a phone that has a SIM.
- An outage longer than about 20 s, which would show how long lumen keeps retrying before it gives up.
