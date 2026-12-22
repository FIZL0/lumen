<img src="assets/icon/lumen-128.png" width="128" height="128" alt="lumen's icon: a white light bulb on a violet starburst">

# lumen

A remote-desktop client for Sunshine and Apollo hosts, written from scratch in Rust. It's built for working on a
remote desktop, not for gaming.

It takes ideas from two Moonlight forks:
- **VoidLink** (iOS): touch-first control, custom gestures and swipes, multitouch, a keyboard toolbar.
- **Artemis** (Android, paired with the Apollo host): a virtual display sized to the client, portrait mode and
  rotation, clipboard sync, and server commands.

lumen re-implements the GameStream/Moonlight protocol in Rust. It doesn't wrap moonlight-common-c. The goal is
one codebase that runs on Linux, Windows, macOS, iOS and Android.

## Goals

1. **Desktop first.** Text must stay sharp: prefer 4:4:4 chroma, HEVC/AV1 and high bitrates, and match the
   display 1:1 with no scaling blur. Latency should be low enough for typing and moving the mouse. Gamepads,
   rumble and on-screen game controls are out of scope.
2. **Portrait mode.** Ask the host for a portrait (rotated) resolution. Apollo's virtual display follows the
   client's size and orientation, and mobile clients re-negotiate when the device rotates.
3. **Better key combos.** One local chord prefix (by default Ctrl+Alt+Shift) runs lumen actions: release or
   grab input, fullscreen, quit, switch display, show stats. When input is grabbed, system keys (Super, Alt+Tab,
   Ctrl+Alt+Del) go to the host. Every binding can be changed, and mobile gets the same actions as gestures and
   toolbar keys.
4. **Every platform.** winit and wgpu everywhere, with a hardware decoder on each platform (VA-API/D3D11VA via
   FFmpeg, VideoToolbox, MediaCodec) and a software fallback.
5. **Apollo extras.** Clipboard sync, client permissions, and a virtual display at the client's resolution and
   refresh rate.

## Linux

lumen's window uses the app id `lumen`. Wayland desktops take the icon from a desktop file, not from the window,
so to get lumen's icon in the launcher, dock and window list, install the desktop file and the icon (user-local,
with the lumen binary on PATH as `lumen`):

```
install -Dm644 assets/linux/lumen.desktop ~/.local/share/applications/lumen.desktop
install -Dm644 assets/icon/lumen-256.png ~/.local/share/icons/hicolor/256x256/apps/lumen.png
```

The desktop file runs `Exec=lumen`, so launchers hide the entry until `lumen` is on PATH.

Windows: `lumen.exe` carries its icon itself.

## macOS

An unsigned build for Apple Silicon Macs comes from the manual CI workflow (GitHub Actions "CI"). Run it with
"Only build the macOS .dmg" ticked to skip the other jobs. Download the `lumen-macos-dmg` artifact, open the .dmg
and drag lumen onto the Applications folder beside it.

The app is not signed with a Developer ID or notarized, so the first time macOS's Gatekeeper refuses to open it:
- right-click (Control-click) lumen in Applications and choose Open, then Open again. On macOS 15+, if there is no
  Open button, go to System Settings > Privacy & Security > "Open Anyway"; or
- run `xattr -dr com.apple.quarantine /Applications/lumen.app`.

The app bundles its own FFmpeg libraries.

To build the .dmg on a Mac yourself, run
`RUSTFLAGS="-C link-arg=-Wl,-headerpad_max_install_names" cargo build --release -p lumen-app`, then
`scripts/macos-dmg.sh target/release/lumen target/dmg`. This needs Homebrew's `ffmpeg` and `pkg-config` and Xcode's
command line tools.

## Layout

See `AGENTS.md`. Read-only reference sources go in `ref/` (`scripts/fetch-refs.sh`), which git ignores.

## License

GPL-3.0-or-later, the same license as Moonlight, VoidLink and Artemis, whose behaviour lumen follows.
