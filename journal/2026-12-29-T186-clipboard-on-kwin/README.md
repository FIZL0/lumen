# T186: Clipboard sync on KDE's compositor (KWin)

Result: passed. No product code changed. New script `scripts/kwin-clipboard-check.sh`, which runs the check on KWin.
Text copied on the Apollo test host without a Key combo is in both clipboards after lumen's window loses focus, and
after it comes back.

Date: 2026-12-29
Branch: task/T186

## What was checked

B127 and B130 checked this on sway. T186 checks it on KDE's compositor, KWin. The check is live, with the Apollo 0.4.6 test host, and headless.

## Setup

- main's code with B127 and B130 in, release build.
- KWin 6.8.3 run with `--virtual` in a bwrap box, with its own D-Bus session bus.
- Apollo 0.4.6 test host. T58's probe (`journal/2026-12-28-T58-apollo-checks/apollo.sh`) reads and sets the Host's
  clipboard.
- foot is the other window.
- A KWin script, loaded over D-Bus, moves the focus and prints which window is active. The check waits for that line.

## Differs from B127's live.sh

B127's `live.sh` switched to an empty sway workspace, so no window had focus. Here another window takes the focus.
The clipboard is set and read with wl-copy and wl-paste, in KWin.

## Result

Two runs, both exit 0 (and a third on the final script, below). The first ran with 3 quick rounds (3 of 3). The second ran with 20 (20 of 20). These are the
second run's result lines:

```
pass: text copied here, back in lumen's window: Host="A from here 3988" here="A from here 3988"
copied on the Host, still in lumen's window: here="A from here 3988"
pass: left lumen's window: Host="B from the Host 14525" here="B from the Host 14525"
pass: came back: Host="B from the Host 14525" here="B from the Host 14525"
pass: left lumen's window again: Host="B from the Host 14525" here="B from the Host 14525"
pass: came back again: Host="B from the Host 14525" here="B from the Host 14525"
```

The two-line CRLF text "line one Grüße\r\nline two N" gave the same five passes.

The spec review found that the script dropped CR before it compared, so a changed line end on the Host would have
passed. It now compares the Host's text to the byte. A third run, on that final script, passed too: exit 0, 20 of 20,
22 set requests, and CRLF kept in both clipboards (`Host="line one Grüße\r\nline two 19859"`, and the same here).

lumen's log in the 20-round run has 22 requests that set the Host's clipboard. That is exactly the 22 texts copied
here (2 slow, 20 quick), so nothing overwrote the Host's text. The log has no line saying the clipboard could not be
set without focus. So KWin's data-control protocol took the set.

## What failed on the way

No run failed. The first version's comparison was too loose (see above).

## Decisions

- The script is standalone. It does not extend `scripts/app-user.sh`, whose session is sway only. The task names
  only the new script and `docs/checks.md`.

## Not verified

- A full Plasma session with Klipper. plasmashell was not run. Klipper may take over the clipboard.
- A real KDE session with a keyboard and mouse. The focus was moved by a KWin script.
- GNOME. It is not installed here.
- That the check fails on a lumen from before B127. Not run.
- shellcheck on the script. It is not installed here.

## Put back

Client `lumen-kwin-check` unpaired, Apollo's sunshine.conf restored and the probe removed, windows-vm stopped.
