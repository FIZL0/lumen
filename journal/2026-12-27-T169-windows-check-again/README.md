# T169: the Windows check on GitHub's real Windows

Outcome so far: the first full run (https://github.com/FIZL0/lumen/actions/runs/52223628188, main at 993c427) passed
every step but two, "the window has its small icon" and "the window has its big icon". Those two were the script's
fault: it asked winit's 16x16 helper window for its icon, not lumen's window. Fixed here; the run with the fix comes
next.

## Not verified

- The fixed script on GitHub's Windows: it needs this branch on GitHub first, which `done` does.
