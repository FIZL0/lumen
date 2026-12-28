# T46 Apollo test host on the T490

## First run (2026-12-14)

Blocked: the T490 was offline. Its ssh timed out, and tailscale showed it offline, last seen 2 days before. Nothing
was built. The task was blocked with `--until tool:t490` and reopened when the T490 answered.

## Reopened (2026-12-17)

The T490 answered: i7-8565U, 16 GB RAM, KVM, Docker installed but stopped, ufw on.

- The T490 runs the person's own Sunshine on 47984-48010, bound to 0.0.0.0. Apollo cannot take 47989 as the brief's
  check says, so the Apollo test host uses base port 57989 instead. This is a decision, as for the Test host.
- Windows 11 over Server 2025: Windows 11 is Apollo's target OS, has the virtual display, and has no 180-day
  evaluation expiry.
- The desktop state is kept outside the repo, so all worktrees and the tool check see it.
- The VM's ssh and screen are reachable only on the test bench's loopback.
- Docker is started, not enabled.

## Run

1. First `up.sh`: Docker started, the image pulled, Windows 11 downloaded in about 2 min and installed in about 30 min.
   It reached the desktop as `runner`, and the OEM script started (the "Administrator: Install" window). Then it hung
   for more than 20 min in `Add-WindowsCapability OpenSSH.Server`, which goes through Windows Update and printed
   nothing.
   - Fix: install Apollo first. Then install OpenSSH from the pinned Win32-OpenSSH 10.0.0.0p2 MSI, which `up.sh`
     downloads on the T490 with a sha256 check.
   - I replaced `up.sh` by rename while the old copy ran, because bash reads a running script as it goes. Then
     `down.sh --purge`, which worked: no container, and no folder on the T490 or the desktop.
2. Second `up.sh`: Windows downloaded and the disk was made. About 15 min into the install, the T490 dropped off the
   tailnet: ssh timed out, and tailscale said "offline, last seen 8m ago". It was still offline 13 min later. The
   cause is unknown: suspend, a crash, or heat under 4 busy cores. On reopen, look at `journalctl -b -1` on the T490
   first, and try `APOLLO_HOST_CPUS=2` if it was heat.
3. Blocked with `--until tool:t490`, as the brief says. Committed: the scripts, `tool.sh`, `[run.tools.apollo]`, the
   docs and SETUP.md. The VM on the T490 is half-installed. The next `up.sh` starts the container again (a stopped
   container is restarted). If the install does not finish, run `down.sh --purge` and then `up.sh`.

**Not verified**: the brief's check (Apollo's serverinfo on the T490's tailnet address, port 47989) was not met, and
will not be: that port there is the person's own Sunshine. Pairing with `pin.sh` plus `pair_live` was never run on
the T490. On 2026-12-28 `tool.sh` ran and said "free (stopped)", and nothing more. The T490 items about `down.sh`
without `--purge` and the new OEM order no longer apply, since the T490 set-up was removed on 2026-12-28. T116's
equivalent check passed on 2026-12-24; it was not rerun on 2026-12-28.

## Reopened (2026-12-28): replaced by T116

The T490 was back on the tailnet, and its reachability check reopened this task. The person did not reopen it. The
task is closed as replaced by T116.

- The person replaced T46 with T116, which says "Replaces T46 (drop it)". T116 built the Apollo test host in this
  desktop's windows-vm on 2026-12-24.
- The Apollo test host works. It is registered as `[run.tools.apollo]`, and T177 used it on 2026-12-28.
- The host stays on this desktop. Moving it back to the T490 would undo a working set-up that several checks use,
  against the person's instruction.
- The half-installed VM from the second `up.sh` was removed from the T490: the container `lumen-apollo-host`, its
  dockurr/windows image, and `~/.local/share/lumen-apollo-host` (18 GB, no paired Clients). Docker was stopped again,
  as it was found.
- The T490's previous boot log ends at 23:31 on 2026-12-17, with systemd-sleep's "Performing sleep operation
  'suspend'". So it was suspended, not crashed or too hot. `upowerd` asked for the suspend, which points to an almost
  empty battery (inferred: no battery reading from that night was found). Plug the T490 in for long work.
- Nothing in `scripts/apollo-host` or `runner.toml` changed.
