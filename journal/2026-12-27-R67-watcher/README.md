# R67: the watcher look (2026-12-27)

Compared with the R64 look: since then B87 to B107 (B86 is still open), F79 to F82 and F81a/F81b landed, with releases up to 0.4.1 (2026-12-26). Most of it is phone and iPad Stream work or CI fixes. The README goals (desktop first, portrait mode, key combos, every platform, Apollo extras) were checked against that, plus a read-only code search for desktop remote-use gaps.

## Queued
- B108: the local cursor is hidden over the Host's picture in a live Stream, so Desktop shows one pointer when Input grab is off.
- B109: a mouse button held when the window loses focus, or the Stream takes the input, is released on the Host.
- B110: on an Apollo Host, resizing the window or turning the phone no longer closes the app chosen in Host details (needs apollo).
- F84: the Desktop window remembers its size and fullscreen across runs.

## Seen, not queued
- B86 (Host list finds no computers, the person's report) is already queued high and matters most.
- F78 waits on the person's OK of concept K4.
- No Host audio options (play sound on the Host, surround) and no mute on focus loss.
- No rename or address editing for a saved Host.
- No desktop input-method (CJK) composition: lumen does not turn the input method on during a desktop Stream (read from code, not tried).
- No scroll direction setting.
- None of these has a person report.
- A change of default audio output device may leave sound on the old device (inferred, not tried).
- Open by-hand and device checks still wait on devices; parked B49-B67 wait for the person.

## Not verified
- Nothing was built, run or streamed; all four findings are from reading code (the double pointer and the app closing on resize were not reproduced).
