# T185: a lock on windows-vm, shared with other projects

## What and why

- windows-vm is used by lumen (the Apollo test host) and by OpenScrap's runner on another machine, over ssh to this desktop. Either could stop the VM under the other.
- Now `scripts/apollo-host/vm-lock.sh` takes, releases and reports the lock: `take NAME`, `release NAME`, `status NAME`. Exit 75 means another holds it; line 1 says who.
- `up.sh` takes the lock as `lumen` and `down.sh` gives it back. Both exit 75 and touch nothing while another project holds it (`down.sh --purge` too).
- `tool.sh` exits 75 (busy) when another project uses windows-vm, running or stopped.
- The docs are in `docs/test-host.md`, "Sharing windows-vm with other projects".
- OpenScrap's runner has a follow-up, D9, to take the lock before it starts or stops the VM.

## Decisions

- The lock is the existing file `~/.local/share/windows-vm/lock`. `tools/windows_vm.sh` (agent-runner) already flocks it, so that tool is kept out with no change there.
- `take` leaves a small background process that holds the lock. The VM is used over many commands, so no single command can hold the lock. The process writes its pid, name and time to `holder`, beside the lock.
- Busy also when the VM is stopped but held. Otherwise a task would start, and `up.sh` would refuse.
- An open ssh connection to 127.0.0.1:2222 counts as another holder when no lock is taken. It is the fallback sign for a project that takes no lock. Its gaps between commands are not seen, so projects should take the lock.
- `tool.sh` checks the lock before the "stopped" case, so a stopped VM held by another project is busy, not free.

## Checks

(a) Stand-in docker and a local web server, in a private network namespace:

- Fake holder `openscrap`: `tool.sh` 75, `up.sh` 75, `down.sh` 75, `down.sh --purge` 75. No `docker stop` was called.
- The same with a bare `flock` holder on the lock file.
- An open connection to port 2222: `tool.sh` and `down.sh` 75.
- lumen's own hold: `tool.sh` 0. `down.sh` stops the VM and frees the lock.
- A killed holder: the lock is free.
- Five takes at once, six rounds: one wins, and the lock is free after its release. A first version failed this: a
  losing `take` left its waiter running, which got the lock once the winner released it. Now `take` returns only when its
  waiter has the lock or has ended. The real-VM checks below ran before this fix; (a) was run again after it.
- Missing VM folder: 69.

(b) On the real windows-vm:

- `up.sh` took the lock. `tool.sh` 0.
- `vm-lock.sh take openscrap` 75. `flock -n` on the lock failed.
- Lock released, with a real ssh session open: `tool.sh` and `down.sh` 75.
- Held as `openscrap`: both 75, and the VM still running.
- `down.sh` stopped the VM, and the lock was free.
- The VM was stopped before and is stopped after.

Lock folder checks, run in a scratch folder (`WINDOWS_VM_DIR`): `status` 0 when free; `take openscrap` 0; `status lumen` 75 while held; `take lumen` 75; `release lumen` 75 (not the holder); `release openscrap` 0; a missing folder gives 1 from `vm-lock.sh` itself (the 69 above is `tool.sh`'s).

The ssh path was checked from OpenScrap's machine, with `take openscrap`, `status openscrap` and `release openscrap` on the desktop: all exit 0, and the lock was free after.

## Not verified

- OpenScrap taking the lock: follow-up D9 in its runner (`/home/rycs/repos/openscrap`). Its AGENTS.md text is not written yet.
- `tools/windows_vm.sh` itself was not run. Only its flock call on the lock was tried; its source is read on the other machine.
- shellcheck: not installed here, so only `bash -n` was run.
- The `~/repos/lumen/scripts/apollo-host/vm-lock.sh` path in the follow-up exists only after this task lands in the main checkout. Until then, the ssh check used the worktree path.