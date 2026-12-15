# C3: gates_max = 3

Added `gates_max = 3` under `[run]` in runner.toml. `agent-runner settings` parses the file and lists `[run] gates_max = 3` as set from the repo. Note: this runner version's key list does not describe `gates_max`, so I could not read its documented meaning there.

**Not verified**: none of the run itself restarting with the key (the run that is up reads runner.toml again on change; settings parsed it without error).
