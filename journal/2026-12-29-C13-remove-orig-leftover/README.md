# C13: remove the leftover connect_alert.rs.orig

The merge leftover `crates/lumen-app/tests/connect_alert.rs.orig` is gone from the tree. It was 81 lines, last committed by d15ec27d (B122), and was removed with `git rm`. No code changed.

- Nothing uses it: `git grep` finds no reference. Only the plan line and a note in the T183 journal mention it.
- The check for this task, `git ls-files "*.orig"`, now prints nothing.
- No code change, so no tests were run for it. The merge runs the test gate.

## Not verified

`none`
