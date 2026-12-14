# F39: raise lumen's log level on Android without root

## Why

Android read `LUMEN_LOG` only from the process environment. An app cannot get that on a non-rooted phone or on the emulator, and `setprop wrap.app.lumen` is refused without root. So R20 and B16 could not see lumen's decode debug lines (follow-up from `journal/2026-12-14-B16-android-flush-idr-wait`).

## What I did

- `crates/lumen-app/src/shell/mobile.rs`: `log_level` takes `LUMEN_LOG` from the environment first. On Android it then reads the system property `debug.lumen.log`, once at start, through bionic's `__system_property_get`. That is declared directly, so there is no new dependency and no `Cargo.lock` change. If neither is set, the level is warn.
- New `parse_level` accepts `error`, `warn`, `info`, `debug` and `trace` in any case, with spaces trimmed. An unknown value is ignored and the next source is tried. Before, an unknown `LUMEN_LOG` meant warn.
- 3 unit tests on `parse_level`.

## Use

```sh
adb shell setprop debug.lumen.log debug     # then start lumen (force-stop first if it is running)
adb shell setprop debug.lumen.log ""        # clear
```

A property set with `setprop` is lost at reboot.

## Checks

- `cargo test -p lumen-app --lib shell::mobile`: 3 pass.
- `scripts/check-targets.sh` (host, `aarch64-apple-ios`, `aarch64-linux-android`): clean, no warnings.
- Emulator: AVD `hst34` (API 34, x86_64), headless and read-only. APK from `ABIS=x86_64 scripts/build-android.sh`.
  - Without the property: 3 lines under tag `lumen`, all W (winit TODO lines).
  - With `setprop debug.lumen.log debug`: D lines appear (`lumen_proto::discover`, `lumen_proto::http`, `hyper_util`).
  - Paired with the virtual test host (`scripts/test-host/up.sh`, address `10.0.2.2:57989`, `pin.sh`) and started a Stream: picture shown. Logcat had D lines from `lumen_proto::rtsp`, `lumen_proto::control` and `lumen_decode::mediacodec::imp` ("MediaCodec output format ..."), and an I line from `lumen_app::shell` ("setting up the Stream").
  - Afterwards: property cleared, app stopped, emulator killed, test host down.

## Tried and failed

- `adb shell input text 10.0.2.2:57989` in one go typed doubled dots (`10.0.2.....2:57989`) into lumen's address field. Typing one character at a time with 0.4 s gaps worked. This may be a lumen text-input quirk with fast IME input; not investigated.

## Not verified

- lumen_app's own `decode:` debug lines (`crates/lumen-app/src/decode_feed.rs`) did not appear. They fire only when the decoder is full or fails, and a healthy Stream on the emulator did not hit that (R20 saw that state only intermittently). The level filter is one global `LevelFilter` for all targets, so the `lumen_decode` and `lumen_proto` debug lines seen show the same filter would pass them.
- iOS: behaviour unchanged (environment only). Built with `cargo check` only, not run.
- A real Android phone: none attached.
