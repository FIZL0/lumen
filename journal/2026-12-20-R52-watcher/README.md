# R52 watcher (W2)

Since R49 no code or person message about the product changed (last message 2026-12-18, the .dmg answer, already logged). This round was a read-only comparison of README and docs/features.md against the crates. Five tasks filed from it:

- B36: Tailscale Streams use 1024-byte video packets (remote) instead of the LAN 1392.
- F60: Apollo Host with the virtual display driver not ready: Portrait shows one plain message.
- F61: Apollo permission bits shown; clipboard greyed out when the Host refuses it.
- F62: Frame rate choice that follows the screen's refresh rate (default unchanged).
- B37: Ctrl+Alt+Del gesture and Edge menu action send the keys the Key combo sends.

Seen but not queued: Host audio options (5.1/7.1, play on Host); Auto codec never picks AV1 (config.rs comment says it waits for decode checks); only the last address's error is reported.

**Not verified**: the gaps come from reading code only, nothing was run or streamed; the Tailscale fragmentation effect was not measured.
