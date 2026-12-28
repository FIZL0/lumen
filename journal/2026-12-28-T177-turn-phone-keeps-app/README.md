# T177: turning a phone keeps the app open on an Apollo Host

Result: passed.

## Purpose

B110 checked the resize path on the desktop. T177 runs the same check on a real phone: turn the iPhone while a Stream shows an app other than Desktop from the Apollo test host.

## Setup

- iPhone 15 Pro, app built from this branch.
- Apollo test host: Apollo 0.4.6 in `windows-vm`, Virtual display Default (on).
- Streaming app "T177 Notepad" (`C:\Windows\System32\notepad.exe`), added through Apollo's web API, picked in Host details' App row.
- Stream over the desktop's LAN address (`APOLLO_HOST_BIND`). First Stream from the Apollo test host to a phone over that address: Pairing and video work.

## Result

- Notepad was process 3316, started at 2:29:33 VM time, before the turn. It was the same process sideways (about 4 s and about 12 s after the turn) and after turning back upright, so it stayed open.
- Sideways: tall picture in the middle, black bars left and right, and the line "To get the new shape, close T177 Notepad and open it again." (`sideways.jpg`). The line was gone about 8 s later.
- Upright again: the picture fills the screen, no line (`upright-again.jpg`).
- Notepad's own window was not in the streamed picture; its taskbar button was. The process is the proof.

## Lock and app file

Four tries lost the phone's lock to other projects' tasks, since agent-runner's `wait-for` does not reserve the phone. Retrying the lock every half second got it on the fifth.

`target/iphone-check/Lumen-signed.ipa` was replaced by another task in between, so this task's app was kept under its own name as `target/iphone-check/t177/Lumen-signed-T177.ipa`.

## Fix on the way

Someone had put memory and CPU limits on `windows-vm`. `up.sh` refused to recreate a container with limits, so it could not drop the LAN ports, and every later plain `up.sh` would have failed. `up.sh` now copies those limits (`--memory`, `--memory-swap`, `--cpus`). Ran it: the ports were dropped, the limits were the same before and after, and Apollo answered.

## Put back

- Notepad closed and its app entry deleted.
- Client `lumen-t177` unpaired.
- LAN ports dropped, `windows-vm` stopped.
- The phone's lock given back.
- lumen stays installed on the test phone, with a saved Host that no longer knows it.

## Not verified

- A turn by a real hand. The turn went through WebDriverAgent's orientation call.
- Starting sideways and turning upright.
- Unsaved text in the app: only that the process stayed.
- Sound over the LAN address.
