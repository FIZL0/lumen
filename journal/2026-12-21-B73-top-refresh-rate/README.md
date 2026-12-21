# B73: lumen's own screens at 120 Hz on a 120 Hz iPhone (2026-12-21)

Result: not measured yet, the iPhone 15 Pro is in use by another task.

## Why B38b's check missed it

It measured one 60 s Stream only, from packet to present. A 60 fps Stream looks the same on a screen held to 60 Hz,
and lumen's own screens (Settings sliding in, the Host list scrolling) were never measured. B38b tried the Info.plist
key alone, in a Stream, saw no gain and left it out.

## What was done so far

- ios/project.yml: CADisableMinimumFrameDurationOnPhone. The Linux build's Info.plist has it (read from the IPA).
- New shell/refresh_rate.rs: a CADisplayLink asks for the top rate while a finger is down, a screen moves or a
  Stream shows, and is paused otherwise. Each tick tells the Pacer the real refresh time.
- shell/pacing.rs: the Pacer counts with that time; the lead is one refresh plus 5.33 ms of drawing (22 ms at 60 Hz,
  as before).
- shell/screen_time.rs: a debug line "picture on screen" with the time since the picture before, for lumen's screens.

## Next, once the phone is free

- target/b73/before.ipa (main plus that log line) and target/b73/after.ipa (this branch, where LUMEN_DRAW=quiet makes
  a Stream not ask for the top rate) are signed and ready.
- phone-run.sh pair, then screens and stream for each; compare the after's Stream with LUMEN_DRAW=paced and quiet,
  and keep the one that is no worse than before.

## Not verified

Everything on the phone.
