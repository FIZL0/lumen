# T21: pairing with Apollo from the code on main

The check is "pairing with Apollo from the code as committed on main succeeding". It can only pass after
B2 (stop reusing idle pooled connections in lumen-proto's HTTP client) lands. When this session started,
B2 was still open and main held no fix (main at 32c19ad), so a live run would only repeat T20's known
failure at pairing step 5.

Done: checked B2's state in the plan and `git log main`. Blocked with `--after B2` so the run reopens this
task once B2 merges.

**Not verified**
- Live pairing against Apollo from main: not run, because B2's fix is not on main yet.
