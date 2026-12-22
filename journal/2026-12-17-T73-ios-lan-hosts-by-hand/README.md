# T73: B31's iPhone check (Hosts under Found nearby after Allow), on the iPhone 15 Pro

## Second try (2026-12-22): passed

### Did

- The iPhone 15 Pro rig works again, so the task was reopened. Took the lock (`ui-15.sh lock T73`).
- `ui-15.sh T73 wake` succeeded. WebDriverAgent launches now.
- The Mac `mba` did not answer, so the latest build was built on Linux with `scripts/iphone-check.sh build`. It was signed with `scripts/iphone-check.sh sign`.
- Before the check, `avahi-browse -rpt _nvstream._tcp` on this desktop showed both omarchy-desktop (192.168.0.118) and omarchy-corsairai (192.168.0.8) on the LAN.
- A small script in the session scratchpad (using the helpers in `scripts/iphone-check.sh`) did the check:
  - uninstalled lumen and installed the signed build;
  - launched it and took a screenshot of the Local Network prompt ([prompt.png](prompt.png));
  - accepted the prompt with WebDriverAgent's alert accept (Allow);
  - took 8 screenshots 3 s apart and read the host names with tesseract.
- The phone's Wi-Fi was the home LAN. Both hosts show "Local network".

### Result

- Both omarchy-corsairai and omarchy-desktop were under Found nearby, marked "Local network", in the first screenshot. That was 3 s after Allow. Nobody tapped Look again.
- Both hosts stayed under Found nearby for all 25 s. Screenshot: [found-nearby.png](found-nearby.png).
- Released the lock with `ui-15.sh unlock T73`. This closed the apps and locked the screen.
- lumen stays installed on the phone (the latest build), as the check leaves it.

### Not verified

- `none`

## First try (2026-12-17)

### Did

- Waited for the iPhone 15 Pro (T70 held it), then took its lock (`ui-15.sh lock T73`).
- `ui-15.sh T73 wake` failed: "WebDriverAgent didn't answer". `wda.log`: `Failed running WDA ...
  LaunchAppWithStdIo: failed to launch app: launchApp: failed to get PID: pidFromResponse: could not get pid
  from response`. This is the same error as T69, B31 and B22a.
- The rig's `WDA.ipa` is unchanged since 2026-11-20. It is still signed with the development certificate that
  was revoked on 2026-11-29 (T69 journal). No new development certificate or profile is on this machine.
- Released the lock (`ui-15.sh unlock T73`). The phone was left as it was found.

### Not tried again

- pymobiledevice3's accessibility press on Allow. B31 tried it, and it did not close the Local Network
  prompt (it needs task_for_pid-allow). Without a tap on Allow, the check can't start.

### Not verified

- The whole check: on the home Wi-Fi, delete lumen, install the latest build, open it, tap Allow, and see
  omarchy-desktop and omarchy-corsairai under Found nearby without tapping Look again. Nothing on this machine
  can tap Allow, because WebDriverAgent's signing certificate is revoked. A person runs the check on a phone.
