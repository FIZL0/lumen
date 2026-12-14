# T46 Apollo test host on the T490: blocked, T490 offline

- `agent-runner device ssh t490 -- …`: `ssh: connect to host omarchy-tp port 22: Connection timed out`.
- `tailscale status`: omarchy-tp `offline, last seen 2d ago`; `agent-runner status`: `t490: cannot be reached`.
- Nothing built: up.sh/down.sh need the T490's KVM, RAM, disk and Docker set-up checked first, and an
  untested Windows-VM + unattended-Apollo script would land broken. Blocked with `--until tool:t490`, as the
  brief says (no question for the person); it reopens when the T490 answers.

**Not verified**: everything (no script written yet).
