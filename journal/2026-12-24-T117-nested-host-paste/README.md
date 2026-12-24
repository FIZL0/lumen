# T117 Paste as typing through a real uinput keyboard, in a nested Host on this desktop

Result: passed. Paste as typing types through a real uinput keyboard on a Linux Host (a second Sunshine in a headless sway on this desktop), and the text that arrived is byte for byte the text copied, in three runs. This is B44's Linux part, which T103 was to do on the T490; the T490 is gone, so it runs here.

## What was done

`scripts/nested-host/check.sh` starts a headless sway (never the person's live session) and a second Sunshine (the sunshine 2026.914.233613 package installed on this desktop, its own HOME, base port 61989, capture wlr, software encoder, no PulseAudio or session D-Bus). It pairs lumen's `soft_keyboard_live` example with that Sunshine and opens a first Stream with `stream_live`, which sends no input. Then it pastes through `clipboard::paste_as_typing` (LUMEN_LIVE_PASTE=1) into `cat > out.txt` in foot. The text had capitals, every ASCII symbol, a tab, trailing spaces and five lines: 179 bytes, 456 packets. `out.txt` was byte for byte identical (cmp) in all three runs.

Because uinput devices are seen by every compositor on the machine, the nested sway loads `scripts/nested-host/grab-only.c` (LD_PRELOAD). It grabs only the new Sunshine's devices (EVIOCGRAB) and refuses every input device that was there before. So the person's desktop got no key press, and the nested sway read none of the person's devices.

Files added:

- `scripts/nested-host/check.sh`
- `scripts/nested-host/grab-only.c`

How to run:

```
cargo build -p lumen-app --example soft_keyboard_live && cargo build -p lumen-proto --example stream_live
scripts/nested-host/check.sh [work-dir]
```

It prints PASS and exits 0 when the texts match. The port is set with NESTED_HOST_PORT, the log level with NESTED_HOST_LOG_LEVEL.

## What failed on the way

1. sway gives no "wayland display" line at its default log level, so the script could not read the socket name from its log. The script now has sway exec a shell that writes $WAYLAND_DISPLAY to a file.
2. Sunshine makes no uinput device at start. It makes them only when the first Stream starts (input_context_t::start_stream in ref/sunshine src/platform/virtualhid_input.cpp). So the grab could not be checked before pairing. The first Stream is now `stream_live`, which sends no input, and no key is typed until the keyboard is seen grabbed. The keyboard and mouse stayed for the second Stream (no new grab line); pen and touch were made again and grabbed again.
3. `/usr/bin/sway` has a file capability (cap_sys_nice), so the loader ignored LD_PRELOAD. In the first three runs the nested sway opened the person's real input devices: read-only, no grab, a few seconds each. Nothing was typed in those runs; they stopped at the grab check before any key. The script now runs a copy of sway, which has no capability.
4. With every device refused, wlroots stops ("libinput initialization failed, no input devices"). `WLR_LIBINPUT_NO_DEVICES=1` fixes that.

## Review fixes

The spec review found three things, fixed before the third run:

- The serverinfo wait could fall through and still say the Sunshine answered. It now stops.
- The first Stream's process was not stopped on an early exit. Cleanup now stops it.
- The O_TMPFILE test in `grab-only.c` also matched a plain directory open. It now tests the whole O_TMPFILE flag set.

## The third run's files

The third run, after the review fixes, left its files in this folder:

- [check-output.txt](check-output.txt): the script's output.
- [copied.txt](copied.txt): the text copied.
- [typed-on-host.txt](typed-on-host.txt): what `cat` saved on the nested Host; identical to copied.txt.
- [grab-lines.txt](grab-lines.txt): the nested sway's grab lines.

## After the runs

- The 5 libvirtualhid devices of the person's own Sunshine were the only ones left.
- Ports 61984-62010 were free.
- No extra Wayland socket was left.

## Not verified

- The person's desktop getting no key press is shown by the grab (EVIOCGRAB gives the events to the grabbing reader alone), not by watching the person's session.
- If Sunshine made the keyboard anew in the middle of a Stream, the grab happens on hotplug, which the script does not time.
- The lumen window's own Key combo path (the same `paste_as_typing`).
- A Host with a non-US layout, or Caps Lock on.
- Apollo on Windows (T58, a person's check).
- The skip list (the devices refused as already present) is taken when the script starts. If the person's own Sunshine made new uinput devices during the few seconds of a run (it does so only when a Stream to it starts), the nested sway would grab them too, and the person's remote input would go to the nested Host for that time.
- The lumen window itself was not streamed to the nested Host. The text went through lumen's own `paste_as_typing` in the `soft_keyboard_live` example, and B44 checked the window's Key combo on the Test host.
