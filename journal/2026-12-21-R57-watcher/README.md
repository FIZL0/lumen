# R57: the watcher's look at lumen (2026-12-21)

Task: watcher W3 compared lumen with the README goals, the Person ledger, docs/checks.md, the journals and the crates. Read only, a search of the code. Nothing was run or streamed, so every gap below comes from reading code.

## Queued

- F67 keep the screen awake during a Stream.
- F68 Shift, Home/End/PgUp/PgDn/Insert/Delete and PrintScreen on the Soft keyboard.
- F69 a person's own Key combos for the Host (after F68).
- B71 check and fix coming back from the iPhone's Home screen during a Stream.
- F70 install on Linux (after F65d).

## Done

- T90, the IPA the person asked for on 2026-12-21, was waiting on the sleeping MacBook Air. Its note now says journal/2026-12-21-B38b-stream-lag/ios-linux-build.sh builds it on this desktop, and its needs: mac is cleared.

## Seen, not queued

- No app picker: lumen always starts on Desktop or the first app (hosts.rs:481).
- No mute when unfocused, and no play-on-Host option.
- Typing on the Soft keyboard and Paste as typing assume a US layout on the Host.
- No desktop text input in a Stream (inferred from the code).
- The parked App user fixes B49-B67 are left for the person to pick.

## Not verified

- All gaps above come from reading code; nothing was run or streamed.
- Whether ios-linux-build.sh still works on current main was not tried.
