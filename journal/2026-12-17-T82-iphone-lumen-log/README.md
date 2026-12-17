# T82: the iPhone rig collects lumen's own log at debug level

Task: the iPhone rig collects lumen's own log at debug level.

## What I did

- `crates/lumen-app/src/shell/mobile.rs`: on iOS, `init_logging` writes each fmt line to stderr and to syslog(3)
  (`LOG_USER|LOG_NOTICE`, format `"%s"`), through a writer `IosLogWriter`. `syslog_line` strips the newline, turns
  NUL into U+FFFD, and has 3 unit tests. No new dependency. tracing-oslog was considered: it maps debug to os_log's
  debug type, which the syslog stream drops without a logging profile, and it would add a crate.
- `scripts/iphone-check.sh`: `launch_logged` launches lumen through WebDriverAgent
  (POST `/session/<sid>/wda/apps/launch` with environment `{LUMEN_LOG}`). `device_log_start` and `device_log_stop`
  run go-ios `ios syslog --nojson` in the background, stop it by its pid, and filter it with the regex
  ` Lumen(\([^)]*\))?\[[0-9]+\]` into `lumen.log`. Stop is also in the exit cleanup.

## Checked

- The device syslog line format on the iPhone 15 Pro (`Dec 17 17:59:46 iPhone backboardd(ColourSensorFilterPlugin)[73] <Notice>: ...`)
  matches the filter.
- `bash -n` passes.
- `cargo test --locked -p lumen-app --lib mobile`: 20 passed, the 3 new `syslog_line` tests among them.
- `cargo check --locked -p lumen-app --lib --target aarch64-apple-ios`: builds with no warnings (the iOS code,
  `IosLogWriter` and the variadic `syslog` declaration, type-checks; it was not linked or run).

## Tried and failed

- A probe on the phone (lock taken and released) could not reach WebDriverAgent. The rig's `wda.log` says
  "Failed running WDA ... LaunchAppWithStdIo: failed to launch app: launchApp: failed to get PID", and `ui-15.sh`
  says "WebDriverAgent didn't answer ... (re-sign it? docs/iphone15.md)". So the WDA launch with an environment
  fell back to the plain launch, which also failed.

## Not verified

- (a) That WebDriverAgent's apps/launch passes `LUMEN_LOG` to lumen. WDA would not start on the rig today (an
  iFizBox rig problem, outside lumen).
- (b) That syslog(3) lines from lumen show up unredacted in `ios syslog`. This needs a new iOS build on the Mac and a
  full `scripts/iphone-check.sh all` run with a working WebDriverAgent.
- (c) The full rig run itself, for the same reason.
