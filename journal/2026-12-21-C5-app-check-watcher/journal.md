# C5 app-check watcher back once a day (2026-12-21)

The app-check watcher was paused until F64 (the iOS 5 redesign) landed, and its last queued task R56 was dropped for that reason. F64 has landed, so the watcher is back. W2 ran every 360 min with cap 4 and was paused. Its text was added as W3 with `agent-runner watch add ... --mode timer --every 1440 --cap 1`, the same text word for word, and W2 was removed with `agent-runner watch rm W2`. No code changed.

`agent-runner watch list` shows exactly one watcher, W3, open (not paused), every 1440 min. There is no W2.

W3 has keep=false where W2 had keep=true. That makes no difference: in agent-runner's watcher.py a timer-mode watcher is never marked done after it fires, whatever keep is. So `--keep` was not added. This comes from reading the source, not from watching it run over a day.

**Not verified**: that W3 actually fires on its daily timer. That would take waiting a day.
