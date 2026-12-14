# T38: Apollo tone check (left for a person)

Date: 2026-12-14. Branch `task/T38`.

## What I did

- Read T28's journal (`journal/2026-12-14-T28-audio-real-sound/README.md`) and the docs (`docs/test-host.md`).
- Agents may not start `windows-vm` (AGENTS.md), so the check was not run.
- Added the person-run steps to `docs/test-host.md`, so the person can run the same `audio_tone_live` example against
  Apollo.

## Tried and failed

Nothing.

## Not verified

1. The check itself: Apollo in the Windows VM playing a 1000 Hz tone, with lumen's decoded audio holding it. It needs
   the `windows-vm` container, which only a person may start.
2. Whether a sound played from an ssh session in the VM reaches Apollo's audio capture. The docs give the VM's console
   session (the web viewer on port 8006) as the fallback.
3. The PowerShell way to play the tone was written, not run.
