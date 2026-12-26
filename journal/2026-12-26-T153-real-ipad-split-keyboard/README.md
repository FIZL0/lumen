# T153: B93's check on a real iPad (in progress)

## Where I looked for a real iPad (2026-12-26)

- This desktop: USB and go-ios list only the iPhone 15 Pro. `/var/lib/lockdown` holds pairing records for two devices,
  the iPhone 15 Pro and one more (T142 saw the same two; the Mac's list had an iPhone 15 Pro and an iPhone19,2).
- omarchy-corsairai: ssh works, no Apple USB device.
- NAS: ssh works as `truenas-ro` (its USB was not listed today; T142 found no Apple device there) and `truenas-dev`
  (no Apple USB device).
- MacBook Air, T490, Steam Deck, work laptop: ssh timed out. iPhone 4S and iPhone 7: no route (and not iPads).
- Tailnet: iPhones, no iPad.
- An iPad announces itself on the home network over mDNS. This desktop is not paired with it, so it cannot be driven:
  someone has to plug it in, tap Trust and turn on Developer Mode. Nothing was sent to it.

## Simulator rerun, waiting

B93's build did not have F81a and F81b (the picture slides above the Soft keyboard), which are on main now and use the
same keyboard height. So the check is worth running again in the iPad mini Simulator on the merged code, with
landscape and Undock without split, which B93 did not try.

The app builds from this branch (b708b6a, no product change):
`IOS_SDK=~/.local/share/hst-ios/iPhoneSimulator.sdk scripts/build-ios-linux.sh --simulator`, exit 0.
The Simulator was locked by lumen-B94 on two tries, so this waits for it.

## Not verified

- Everything in the check, until the Simulator run; the real iPad after that.
