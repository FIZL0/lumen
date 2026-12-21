# B75: The iPhone check leaves another worktree's Test host alone (2026-12-21)

Done: `scripts/iphone-check.sh` uses TEST_HOST_NAME throughout, and only removes a Test host this worktree started.

## Reproduced

Failing on main before the fix (before.log), and passing after it (after.log), with the same check:

1. A dummy `lumen-test-host` running with another worktree's state folder at /state, then `iphone-check.sh host`.
   Before: the dummy was removed. After: the step fails, names the folder, and the same container still runs.
2. TEST_HOST_NAME set to a running dummy. Before: the log read was that of `lumen-test-host`. After: the named one's.

F67's real `lumen-test-host` was running when this started. So the check put a small `docker` in front of the real one
that renames `lumen-test-host` to a dummy's name, and the old script could not reach F67's.

Also checked after the fix (after.log): the exit cleanup leaves another worktree's container alone; a Test host with a
name and port of its own starts beside it, restarts, and is cleaned up. The whole check then passed on the iPhone (B63a).

From the spec review: a worktree reached through a symlink is now seen as its own (a dummy started through one was
removed as ours), and the docs' example port is one no other script uses. The dummy checks were run again after that;
the iPhone run was before it.

## Decisions

- Refuse, and say how to start one beside it, instead of silently taking another name and port. The Tailscale firewall
  rules open only the default ports, so a Host on other ports would start and then not be reachable from the phone.
- The comparison is by container id: the old script puts a new container of the same name in place of the removed one.

## Failed on the way

- The first version of the check sourced the script in a way that looked like a direct run, so it ran `all` up to the
  host step. The phone was not touched.

## Not verified

- The phone step's log reading under another TEST_HOST_NAME, on the phone: checked with a dummy container only.
