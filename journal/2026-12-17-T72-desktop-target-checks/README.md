# T72: Windows and macOS in check-targets.sh

## What I did

- `cargo check --workspace --target x86_64-pc-windows-msvc`: fails in ring's build script (`lib.exe` not
  found; it would also need the Windows SDK headers). Not pursued.
- `x86_64-pc-windows-gnu` (MinGW-w64 is installed): only ffmpeg-sys-next fails (needs the target's FFmpeg
  libraries). With `--no-default-features` (drops lumen-decode's `ffmpeg` feature, the only default
  feature in the workspace besides lumen-app's forward of it) the whole workspace compiles. No code tests
  `target_env`, so the GNU target covers every `cfg(windows)` arm the MSVC one would.
- `aarch64-apple-darwin`: ring's C fails with the default `cc` (GCC), and with clang it lacks
  `TargetConditionals.h`. Pointing clang at the iPhoneOS SDK already on this machine
  (`-isysroot $IOS_SDK`) is enough for ring's base headers; with `--no-default-features` the workspace
  compiles. No Rust code needed a fix: every Windows and macOS cfg arm compiled as it was.
- Added both checks to `scripts/check-targets.sh`, each announced with a `check-targets: <target>` line.
  The Apple SDK comes from `MACOS_SDK`, else `IOS_SDK`, else the newest under `~/.local/share/ios-sdk`.

## Not verified

- The FFmpeg decoder on Windows and macOS (`--no-default-features` leaves it out): it needs target FFmpeg
  libraries this Linux machine lacks; a real Windows/macOS build (CI) covers it.
- The MSVC target: needs lib.exe and the Windows SDK, not on this machine.
- The macOS check uses iPhoneOS SDK headers for ring's C, not a macOS SDK; it is a compile check only,
  nothing is linked.
