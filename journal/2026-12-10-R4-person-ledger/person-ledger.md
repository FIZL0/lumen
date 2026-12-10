last read: 2026-12-10T13:12 local (transcript to 2026-12-10T18:08:42Z; run.log to 13:11:20; settled: 1 file)

# Person ledger: lumen
(Kept here because the write fence blocked /home/ryha/runs/lumen/person-ledger.md. Copy there when allowed.)

## Entries

### 2026-12-10T18:06:48Z — control session "lumen goal + runner feedback"
- Said: wants a watcher that notes what they say here and compares it with how agent-runner works. Wants a goal to build the app in Rust, quick, for computer and mobile connections, with a virtual environment to connect to; the iPhone 15 from other repos may be used remotely. Track everything they say to the runner and every Needs-you answer.
- Asked of the runner: watcher, build goal, test host, iPhone use, tracking.
- Runner did: filed watcher W1 (every 2 h, queues R4), queued ~20 tasks (settled record: T2, T3, T4). T1 merged 13:10.
- Needs-you answers: none yet.

## Runner improvements
1. One message with five asks has no per-ask receipt: write "your words -> task id / not filed: why" to the run page. The iPhone ask has no visible task.
2. No command to name a device or login owned by a sibling repo (e.g. `--device iphone15`).
3. Tracking the person's words needed a hand-made watcher: a built-in `agent-runner ledger` would do it.
4. A watcher cannot write outside its worktree (the fence blocked the ledger path) or publish a file to the run page: allow a watcher output file.

Evidence is thin (one message).
