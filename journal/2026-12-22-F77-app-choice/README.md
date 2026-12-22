# F77: choose the app a Host streams

Date: 2026-12-22. Branch `task/F77`.

Before this, a Stream always started the Host's Desktop, or the first app when the Host had no Desktop. Now the
person picks which app a Host streams, in Host details. That choice is the App choice (see GLOSSARY.md). It is
saved per Host.

## What changed

- `crates/lumen-app/src/app_choice.rs` (new): the App choice and how it is picked.
  - The choice is saved in `lumen.toml` under `settings.app_hosts`, keyed by the Host's uniqueid and holding the app's title. It follows the same per-Host pattern as `virtual_display_hosts`.
  - The title is saved, not the app id. Sunshine's app ids are hashes that change when the app's entry is edited, and the title is what the person sees and picked.
  - `pick_app` takes the saved title (an exact match first, then any case) if the Host still lists it. Otherwise it takes Desktop, else the first real app. A Host with no Desktop and a gone choice therefore streams the first real app.
  - Apollo's "Permission denied" placeholder app is never offered and never picked.
  - `label()` shows `Desktop (default)`, the title, or `<title> (gone: Desktop)` when the Host's list no longer has the saved app. On a Host with no Desktop, the default is named after what it streams, e.g. `Notepad (default)`, and a gone choice reads e.g. `Gone (gone: Notepad)`.
- `crates/lumen-app/src/config.rs`: the `app_hosts` setting in `lumen.toml`.
- `crates/lumen-app/src/lib.rs`: adds the `app_choice` and `app_list` modules.
- `crates/lumen-app/src/shell/app_list.rs` (new): reads a paired Host's app list in the background.
  - Host details asks the Host for its apps only once it actually can: the Host is paired and online. If a Host comes online while its details are open, the list is asked for then.
  - The result comes back as `UserEvent::Apps`, requested with `HostsAction::ListApps`.
  - Every Connect asks for the list again.
- `crates/lumen-app/src/shell/ui/hosts.rs`: Host details of a paired Host has a new `App` row, a drop-down under Virtual display.
  - It lists `Desktop (default)`, then the Host's apps. The Host's own Desktop entry is left out, so Desktop is not listed twice. That filter is in `app_host_ui` in this file; `pick_app` reuses `pick_desktop` as it is (only for a list that holds nothing but Apollo's placeholder). Nothing was changed in `crates/lumen-app/src/hosts.rs`.
- `crates/lumen-app/src/shell/host_list.rs`: Connect calls `app_choice::app_to_stream`, so the Stream starts the saved app.
- `crates/lumen-app/src/shell/mod.rs`, `crates/lumen-app/src/shell/user_events.rs`: wiring for the new event and the list it fills.
- `crates/lumen-app/tests/app_choice.rs` (new): 8 tests.
  - The saved app is picked while the Host lists it.
  - A missing app falls back to Desktop.
  - With no Desktop, the first real app is picked.
  - The placeholder is never picked.
  - The choice round-trips through `lumen.toml`.
  - An old `lumen.toml` with no choices loads with none.
  - The row's label.
  - The default label on a Host with no Desktop is named after the app it streams.
- The UI test `more_opens_the_details_and_forget_is_there` was changed. It now expects the `ListApps` action on the frame the sheet opens, and none on the next frame.

## Verification

- Live check, first run, on this machine against the Test host, with `scripts/app-user.sh`.
  - The Test host's git-ignored state (`scripts/test-host/state/home/.config/sunshine/apps.json`) got a second app, "Big Clock". It is a detached big xclock.
  - The App user session was started and Host details was opened. The App row listed `Desktop (default)`, `Desktop` and `Big Clock`. That run still had the duplicate Desktop, which the code removes afterwards.
  - Big Clock was chosen and Connect was pressed. The Host's log showed the launch under a different app id (703370601, not Desktop's 881448767) and xclock starting. The Stream showed the big clock. See `stream-big-clock.png` in this folder.
- Live check, second run, same setup, after the spec review fixes.
  - `app-list.png` shows the final drop-down: `Desktop (default)` and `Big Clock` only.
  - Big Clock was chosen, Host details was closed, the Test host was stopped, Big Clock was taken off its applist, and the Test host was started again. Look again was pressed and Host details opened. The row reads `Big Clock (gone: Desktop)`. See `app-gone.png` in this folder.
  - Connect streamed Desktop. The Host's log shows the launch with Desktop's appid 881448767 and no xclock spawned. The Stream shows the plain desktop. See `stream-fallback-desktop.png` in this folder.
  - Afterwards the Test host's applist was put back to Desktop only and the session was stopped.
  - `stream-big-clock.png` is still from the first run.
- The unit tests in `tests/app_choice.rs` cover the same fallback cases, but the live fallback above is the one checked on a running Host.

## Not verified

- The App row on phones (iOS and Android) was not run. Only the Linux desktop app was run, against the Test host.
- The App row against an Apollo Host was not run. The Apollo test host is a VM that a person runs, per the rules.
- The headless live check (`scripts/live-check.sh`, `live_check.rs`) still streams Desktop always, on purpose. It is a fixed check, not a person's Connect, so it does not use the App choice.

## Outcome

The App row works on the Linux desktop app against the Test host. A saved app is streamed on Connect. Choosing a
new app changes what Connect streams, and the choice is kept in `lumen.toml`. When the saved app is gone, Connect
streams Desktop, or the first real app when the Host has no Desktop.
