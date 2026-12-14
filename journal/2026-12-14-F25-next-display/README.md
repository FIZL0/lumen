# F25 next display

Task F25 wires the next_display Key combo action. It used to only log "not available yet". Now the combo moves the Stream to the Host's next display.

## Research

- Neither Apollo nor upstream Sunshine lets a Client pick the Host display for a Stream. Apollo's `/launch` args are mode, virtualDisplay, scaleFactor and so on, with no display (checked `ref/apollo/src/nvhttp.cpp` make_launch_session).
- Only Foundation-Sunshine does. `GET /displays` over paired HTTPS returns JSON `{status_code, status_message, displays:[{display_name, friendly_name, device_id, is_primary, is_virtual}]}`. `/launch` and `/resume` take `useVdd=0&display_name=<id>`, where id is `device_id`, or `display_name` when `device_id` is empty.
- Learned from `ref/voidlink` `FoundationSunUtils.swift` and `HostSettingsSwiftUI.swift` `fetchDisplays`.

## What changed

- `crates/lumen-proto/src/displays.rs` (new): `HostDisplay`, `parse_displays`, and `HostClient::displays`. It skips virtual displays, Foundation's own virtual display by name ("Zako HDR" / "ZakoHDR", as VoidLink does, since Foundation does not always set `is_virtual`), and repeated ids.
- `crates/lumen-proto/src/http.rs`: `LaunchRequest` has `display_name`. When it is set, the launch query sends `useVdd=0` and `display_name`.
- `crates/lumen-app/src/session.rs`:
  - `next_display()` returns the display after the current one, wrapping around. With none picked yet, it returns the one after the primary. It returns None with fewer than two displays.
  - `no_display_list()` tells a Host that cannot switch (error status or non-JSON reply on `/displays`) apart from one that does not answer (timeout, network).
  - `launch_request()` is split out of `launch()`.
  - `StreamRequest` has a `display`.
- `crates/lumen-app/src/shell/mod.rs`: the combo asks the Host for its display list in the background. Then it ends the app on the Host (session stop with quit, i.e. `/cancel`) and launches it again with `/launch` on the next display.
  - A Host that answers with an error status or a non-JSON reply (Apollo, Sunshine) shows "This Host cannot switch displays" in the stats status line.
  - A Host that does not answer shows "Could not get the Host's displays: <error>".
  - A Host with one display shows "The Host has only one display".
- `crates/lumen-app/src/live_check.rs`: `display: None`.

## Decisions

- Switching ends the app on the Host and launches it again with `/launch`, not `/resume`. The Host picks its display when the app starts, and `/resume` may keep the old one. So the running app on the Host is closed on a switch. For the desktop app this is harmless.
- No fallback for Apollo. Apollo has no display choice on the wire, so the combo just reports that the Host cannot switch.

## Checks run

- `crates/lumen-app/tests/next_display.rs`: 5 tests, including `no_display_list()`.
- `displays.rs` unit tests.
- `http.rs` test `launch_query_names_the_display_only_when_asked`.
- All pass.

## Not verified

- Switching on a real Foundation-Sunshine Host. None is here, and the person's Hosts are Apollo. Agents never start the windows-vm container.
- Whether Foundation-Sunshine honours `display_name` on `/resume` as well as `/launch`. VoidLink sends it on both. It was not checked against Foundation's source, which is not in `ref/`.
- Whether Foundation-Sunshine needs `customScreenMode` (VoidLink's display strategy parameter) for `display_name` to take effect. It is not sent; Foundation's default is used.
