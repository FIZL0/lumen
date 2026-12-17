# T71: Triage the Try these by hand list

The list (the runner's by-hand list file in the main checkout's runner notes) held 13 checks; [run] by_hand_max is 10.
It now holds 7.

## What was done

Dropped as duplicates of other checks or tasks:
- B31 "try it again, is the bug gone": the same bug as B22a's check (Hosts under Found nearby on iOS), which stays.
- T56 "Tailscale over mobile data and Wi-Fi to mobile data": the same as B26's check (phone moves between Wi-Fi and
  mobile data over Tailscale), which stays.
- B27 "scripts/iphone-check.sh all end to end on the iPhone 15 Pro": that is task T69 itself (blocked on the rig's
  WebDriverAgent signing certificate).
- R32 "rig run with touch logging": task T77 adds the log and asks for that run.

Moved to the iPhone 15 Pro rig, queued as T78 (after T69, low):
- B30 Portrait turns the desktop a quarter with a Sunshine Host.
- B29 restarting the Test host says the Host stopped answering.
The rig cannot run them now: its WebDriverAgent certificate is revoked (T69's block), so they wait on T69.

Kept for a person (7): B7 desktop speakers, F50 Wake on LAN, F56 pinch and pan feel, B26 Wi-Fi to mobile data over
Tailscale, T56 iPhone sound by ear and the Home indicator swipe, B22a iOS discovery on the home Wi-Fi.
The rolled groups (T74, T75) were left as they were: they are filed tasks, not list checks.

## Not verified

- None of the 7 kept checks were run: each needs a person's ears, fingers, a phone on mobile data, a sleeping Host
  on the LAN or the home Wi-Fi.
- B29 and B30 were not run on the rig: its WebDriverAgent is unsigned (T69). Queued as T78.
