# C1: findings globs in runner.toml

Added `findings = ["docs/*.md", "docs/research/**", "research/**"]` under `[run]` in runner.toml, so research tasks (R1 protocol map, R2 feature list, R3 mobile path) can write `docs/*.md` without the diff being held.

`agent-runner settings` shows `[run] findings = ["docs/*.md", "docs/research/**", "research/**"]  # repo`.

**Not verified**: none (a real research task run is the only further proof; not available here).
