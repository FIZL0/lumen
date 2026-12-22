# F65d: lumen's app icon on Linux and Windows

Done: lumen's window has its icon on Linux and Windows. On Linux the window also carries the app id `lumen`, so a desktop file can match it. The Windows `lumen.exe` embeds the icon.

![lumen in the launcher, with its icon](launcher.png)

## What was done

- New `crates/lumen-app/src/shell/window_icon.rs`. It builds the 256 px rounded icon (`assets/icon/lumen-256.png`), included with `include_bytes`, decodes it with the `png` crate to RGBA, and sets it with winit's `with_window_icon` on Linux and Windows, plus `with_taskbar_icon` on Windows. On Windows the window icon is only the small one (title bar), and the taskbar and Alt+Tab take the big one; the spec review caught that. On X11 it covers window managers that draw icons.
- Checked after that fix: `cargo check -p lumen-app --target x86_64-pc-windows-gnu` is clean.
- On Linux the same code sets the Wayland app id and the X11 `WM_CLASS` to `lumen` (winit's `with_name`, both the Wayland and X11 traits).
- `shell/window_open.rs` makes the window attributes. C4/C8 moved window creation there from `shell/mod.rs`.
- `assets/linux/lumen.desktop` is committed. `desktop-file-validate` passes.
- `assets/icon/lumen.ico` holds 16, 32, 48, 64, 128 and 256 px, made from the rounded PNGs with ImageMagick. It is 370 KB, because ImageMagick stores the 256 px entry uncompressed. `-define icon:format=png` did not change that. `scripts/icons.sh` now makes it too.
- `crates/lumen-app/build.rs` acts on a Windows target only. It writes a one-line `.rc` into `OUT_DIR` and embeds the `.ico` with the `embed-resource` build-dependency. It embeds the icon in the `lumen` binary only, not in the lib, cdylib or staticlib. A missing resource compiler fails the build (`manifest_required`), so no exe ships without its icon. Other targets return at once.
- README: a "Linux" section gives the two install commands for the desktop file and the icon.

## Tests

- `built_in_icon_decodes_to_256_rgba`: the icon is 256x256 RGBA, with a transparent corner and an opaque middle, and winit accepts it.
- `app_id_names_the_desktop_file`: the desktop file has `StartupWMClass=lumen` and `Icon=lumen`.

## Launcher picture

This desktop has no launcher that runs headless. Omarchy's menu is its own shell, and the T490 was unreachable (ssh timed out). So the picture comes from a stand-in:

- a headless sway (`WLR_BACKENDS=headless`, gles2 renderer), with `XDG_DATA_DIRS` pointing at a scratch folder that holds the desktop file and the hicolor PNGs. Nothing was installed into the real home;
- a small GTK4 launcher that searches installed apps with GIO's `DesktopAppInfo` search for "lum" and shows each hit's theme icon.

It shows lumen with its icon. The picture is cropped to the launcher half, because the lumen window beside it listed the person's machine names.

## What failed first

- GIO hid the entry, because `Exec=lumen` was not on PATH. Putting `target/debug` on PATH fixed it.
- With the pixman renderer lumen exited (no GPU adapter). With gles2 it ran.

## Checked

- `swaymsg get_tree` showed lumen's window with `"app_id": "lumen"`. So the `with_name` change works on Wayland.
- `scripts/check-targets.sh` passed for Linux, iOS, Android, Windows GNU and macOS. The Windows check runs `build.rs` with MinGW's `windres`.

Windows cross-build: `cargo build --target x86_64-pc-windows-gnu -p lumen-app --bin lumen --no-default-features`
fails before it reaches the exe. Linking the cdylib `lumen_app.dll` (the `[lib]` crate types include Android's
cdylib on every target) stops at MinGW ld's "export ordinal too large: 224414". That was already broken before
this task and is filed as B78. The build script did run there: it compiled the icon resource (`lumen.lib`, 370 KB)
and passed it to the `lumen` binary only (`rustc-link-arg-bin=lumen=…`). To show the resource links into an exe,
a test `main` linked with MinGW gcc against that `lumen.lib` got a `.rsrc` section of 0x5a720 bytes (the .ico's
370 KB).

## Not verified

- The icon on Windows (title bar, taskbar, Explorer). That needs a Windows desktop. The windows-vm container must not be started by agents, so a person checks it.
- lumen.exe itself, with its embedded icon, was never linked: every Windows build of lumen-app fails on the cdylib (B78). The resource was only checked linked into a test exe.
- X11 window-manager icon display. Omarchy is Wayland, so it was not looked at.
- A real desktop launcher (Omarchy's menu, GNOME, KDE) was not tried. GIO's lookup is what most of them use.
