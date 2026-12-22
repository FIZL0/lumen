# B78 lumen.exe links on Windows

## What I did

- `crates/lumen-app/Cargo.toml`: `[lib] crate-type` is now `["lib"]` (was `["lib", "cdylib", "staticlib"]`). The comment above it says the mobile libraries are built on demand with `cargo rustc --crate-type`.
- `docs/mobile.md` lines 42 and 149: they now say lumen-app declares only `crate-type = ["lib"]`, and that the Android and iOS build scripts ask for the cdylib and the staticlib with `cargo rustc --crate-type`.

## Reproduced

Before, on main's code:

```
cargo build --locked --target x86_64-pc-windows-gnu -p lumen-app --bin lumen --no-default-features
```

- exit 101
- `error: linking with x86_64-w64-mingw32-gcc failed`
- `/usr/x86_64-w64-mingw32/bin/ld: error: export ordinal too large: 224415`
- `error: could not compile lumen-app (lib)`

The failing link was the lumen_app.dll cdylib. With cdylib listed in `[lib]`, every target built it, and MinGW ld cannot export that many symbols (limit 65535).

## After

The same command exits 0 and writes `target/x86_64-pc-windows-gnu/debug/lumen.exe` (232 MB). `x86_64-w64-mingw32-objdump -h` shows section `9 .rsrc 0005a720`, which is the icon from F65d.

## Android still builds

`cargo ndk -t x86_64 --platform 29 rustc -p lumen-app --lib --locked --no-default-features --crate-type cdylib` exits 0 and writes `liblumen_app.so` (197 MB, debug).

## Decision

I removed cdylib and staticlib from `[lib]` rather than moving the mobile code into a separate thin crate. All three mobile build scripts already override the crate type (`scripts/build-android.sh`, `ios/build-rust.sh`, `scripts/build-ios-linux.sh`), so `scripts/build-android.sh` needed no change.

## Not verified

- Running lumen.exe on Windows. That needs a Windows machine, and the windows-vm must not be started by agents.
- The iOS staticlib build. It needs the Mac with Xcode or the iOS cross toolchain. `ios/build-rust.sh` and `scripts/build-ios-linux.sh` already pass `--crate-type staticlib`, so they are unaffected.
- The full APK Gradle build. Only the Rust .so step was run.
