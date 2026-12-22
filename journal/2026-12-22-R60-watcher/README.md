# R60: the watcher's look at lumen (2026-12-22)

Compared lumen with README.md's goals, the person ledger, docs/checks.md, the R57 and R59 journals and the open plan. Read code only; nothing was run.

## Queued
- F77: choose which app a Host streams (today always Desktop, else the first app).

## Seen, not queued
- Desktop typing is by physical key (keymap.rs); no input-method (CJK) composition on desktop. Matches upstream Moonlight; no person report.
- No mute when the window is unfocused.
- Soft keyboard and Paste as typing: Unicode text goes as UTF-8 text packets, so layouts are covered there.
- F67-F76, B71, T104-T113 all landed since R57. R59's app use found nothing. Parked B49-B67 still wait for the person.

## Not verified
- Everything is from reading code and journals; nothing was built, run or streamed.
