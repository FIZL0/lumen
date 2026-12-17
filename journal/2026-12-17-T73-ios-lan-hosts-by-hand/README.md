# T73: B31's iPhone check (Hosts under Found nearby after Allow), on the iPhone 15 Pro

## Did

- Waited for the iPhone 15 Pro (T70 held it), then took its lock (`ui-15.sh lock T73`).
- `ui-15.sh T73 wake` failed: "WebDriverAgent didn't answer". `wda.log`: `Failed running WDA ...
  LaunchAppWithStdIo: failed to launch app: launchApp: failed to get PID: pidFromResponse: could not get pid
  from response`. This is the same error as T69, B31 and B22a.
- The rig's `WDA.ipa` is unchanged since 2026-11-20. It is still signed with the development certificate that
  was revoked on 2026-11-29 (T69 journal). No new development certificate or profile is on this machine.
- Released the lock (`ui-15.sh unlock T73`). The phone was left as it was found.

## Not tried again

- pymobiledevice3's accessibility press on Allow. B31 tried it, and it did not close the Local Network
  prompt (it needs task_for_pid-allow). Without a tap on Allow, the check can't start.

## Not verified

- The whole check: on the home Wi-Fi, delete lumen, install the latest build, open it, tap Allow, and see
  omarchy-desktop and omarchy-corsairai under Found nearby without tapping Look again. Nothing on this machine
  can tap Allow, because WebDriverAgent's signing certificate is revoked. A person runs the check on a phone.
