# F77: choose the app a Host streams

Date: 2026-12-22. Branch `task/F77`.

Before this, a Stream always started the Host's Desktop, or the first app when the Host had no Desktop. Now the
person picks which app a Host streams, in Host details. The choice is saved per Host.

## What changed

- `crates/lumen-app/src/app_choice.rs` (new): the choice and how it is picked.
  - The choice is saved in `lumen.toml` under `settings.app_hosts`, keyed by the Host's uniqueid and holding the app's title. It follows the same per-Host pattern as `virtual_display_hosts`.
  - The title is saved, not the app id. Sunshine's app ids are hashes that change when the app's entry is edited, and the title is what the person sees and picked.
  - `pick_app` takes the saved title (an exact match first, then any case) if the Host still lists it. Otherwise it takes Desktop, else the first app.
  - Apollo's "permission denied" placeholder app is never offered and never picked.
  - `label()` shows `Desktop (default)`, the title, or `<title> (gone: Desktop)` when the Host's list no longer has the saved app.
- `crates/lumen-app/src/config.rs`: the `app_hosts` setting in `lumen.toml`.
- `crates/lumen-app/src/lib.rs`: adds the `app_choice` and `app_list` modules.
- `crates/lumen-app/src/shell/app_list.rs` (new): reads a paired Host's app list in the background.
  - When Host details opens for a paired Host that is online, lumen asks the Host for its apps.
  - The result comes back as `UserEvent::Apps`, requested with `HostsAction::ListApps`.
  - Every Connect asks for the list again.
- `crates/lumen-app/src/shell/ui/hosts.rs`: Host details of a paired Host has a new `App` row, a drop-down under Virtual display.
  - It lists `Desktop (default)`, then the Host's apps. The Host's own Desktop entry is left out, so Desktop is not listed twice.
- `crates/lumen-app/src/shell/host_list.rs`: Connect calls `app_choice::app_to_stream`, so the Stream starts the saved app.
- `crates/lumen-app/src/shell/mod.rs`, `crates/lumen-app/src/shell/user_events.rs`: wiring for the new event and the list it fills.
- `crates/lumen-app/tests/app_choice.rs` (new): 7 tests.
  - The saved app is picked while the Host lists it.
  - A missing app falls back to Desktop.
  - With no Desktop, the first app is picked.
  - The placeholder is never picked.
  - The choice round-trips through `lumen.toml`.
  - An old `lumen.toml` with no choices loads with none.
  - The row's label.

## Verification

- `cargo test -p lumen-app --test app_choice`: 7 tests pass. The first build and the tests passed.
- Live check on this machine against the Test host, with `scripts/app-user.sh`.
  - The Test host's git-ignored state (`scripts/test-host/state/home/.config/sunshine/apps.json`) got a second app, "Big Clock". It is a detached big xclock.
  - The App user session was started and Host details was opened. The App row listed `Desktop (default)`, `Desktop` and `Big Clock`. See `app-list.png` in this folder. That run still had the duplicate Desktop, which the code removes afterwards.
  - Big Clock was chosen and Connect was pressed. The Host's log showed the launch under a different app id (703370601, not Desktop's 881448767) and xclock starting. The Stream showed the big clock. See `stream-big-clock.png` in this folder.
  - Afterwards the session was stopped and `apps.json` was put back to Desktop only.

## Not verified

- The fallback to Desktop when the saved app is gone was checked only by the unit tests, not live.
- The App row on phones (iOS and Android) was not run. Only the Linux desktop app was run, against the Test host.
- The App row against an Apollo host was not run. The Apollo test host is a VM that a person runs, per the rules.
- The duplicate-Desktop removal was not shot again after the change. It is a one-line filter in `hosts.rs`.

## Outcome

The App row works on the Linux desktop app against the Test host. A saved app is streamed on Connect. Choosing a
new app changes what Connect streams, and the choice is kept in `lumen.toml`.
