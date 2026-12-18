# F59: Apollo Host commands (2026-12-17)

Task: lumen read the Host's `<ServerCommand>` list but never ran one. Add the call that runs a command by index,
list the commands during a Stream (desktop and phone), and a unit test against a synthetic reply.

## What was done

- **The run request is a control message, not HTTPS.** The brief said "the HTTPS call". Apollo has no HTTPS
  route for it (`APO nvhttp.cpp` routes: serverinfo, pair, applist, appasset, launch, resume, cancel,
  actions/clipboard only). Artemis runs a command with `LiSendExecServerCmd` in its moonlight-common-c fork:
  control message `0x3000` on channel `CTRL_CHANNEL_SERVERCTL` (0x08), reliable, payload `[index, 0, 0, 0]`;
  Apollo `stream.cpp` `IDX_EXEC_SERVER_CMD` reads the first byte and checks `PERM::server_cmd`. docs/protocol.md
  9.4 already said so. lumen sends that.
- `crates/lumen-proto/src/server_commands.rs`: `list(&ServerInfo)` (index + name; empty when `Permission` lacks
  the `server_cmd` bit 0x100000), `payload(index)`, `run(&ControlStream, index)`. Tests: a synthetic Apollo
  serverinfo reply listed with indexes, hidden without the permission, and the sealed message opened as the Host
  would (Client IV) carries type 0x3000 and `[2, 0, 0, 0]`.
- `Session::run_host_command(index)` (session.rs): a new command for the Stream task, which calls `run`.
- `crates/lumen-app/src/server_commands.rs`: `HostCommands`, one per Stream.
  - Desktop: the Key combo cheat sheet (prefix held) gets a "Host commands" section listing the first nine with
    digits 1-9; prefix + digit runs one. A digit the person bound to a Key combo stays the combo's. Like a combo,
    the Host first gets key-ups for held keys, and the digit's repeats and release are dropped. No question asked:
    the chord is deliberate. (docs/features.md item 12 says "behind a confirmation"; the phone has one.)
  - Phone: the Edge menu lists them under "Host commands"; a tap shows "Run “Sleep” on the Host?" with Run and
    Cancel in the panel; Run sends it and closes the menu.
  - The Edge menu's rows now sit in a scroll area: with commands, a phone held sideways runs out of height.
- Phone layout check: `server_commands_in_the_edge_menu_stay_inside_the_safe_area` draws the menu with four
  commands, and with the question, upright and sideways (`phone_shots::edge_menu_with`).
- Glossary: "Host commands".

## Spec review

- Fixed: a digit whose release never came (focus lost) stayed marked held, and the next plain press of that
  digit was dropped. Now a press without the prefix clears it and goes to the Host (test
  `server_commands_lost_release_does_not_eat_the_next_press`).
- Kept as decided: control message instead of HTTPS (Apollo has no HTTPS route); desktop shows only the first
  nine commands (one digit each; a tenth is phone-only); no question on desktop; the Edge menu scroll area (needed
  for the commands sideways); a failed send ends the Stream as a failed input send does (the control stream is
  gone then anyway).

## Checks run

- `cargo test -p lumen-proto -p lumen-app server_commands`: 8 unit tests pass (4 each).
- Phone layout check with `LUMEN_REQUIRE_GPU=1`: passes; looked at the pictures: upright lists the four commands
  under the actions; sideways the rows scroll inside the panel; the question shows Run and Cancel.
- Desktop cheat sheet: drawn offscreen once with a throwaway test (removed) and looked at.

## Not verified

- **Against `scripts/test-host`**: not possible. The Test host is plain Sunshine, which never lists
  `<ServerCommand>` and has no `0x3000` handler, so there is nothing to list or run.
- **Against Apollo**: the only Apollo here is the `windows-vm` container, which agents must not start. A person
  has to set up a command in Apollo's web UI (Configuration, Server commands), give lumen's Client the "server
  command" permission, stream, and run it from the cheat sheet (desktop) or the Edge menu (phone).
