# F70: install lumen on Linux with one command

Done: `scripts/install-linux.sh` builds lumen and installs it for the current user, with no root. The README's Linux section names the one command, `--uninstall` and `--binary`, and the build packages for Arch, Debian/Ubuntu and Fedora.

## What was done

- New `scripts/install-linux.sh`. It runs `cargo build --release --locked -p lumen-app --bin lumen` and installs:
  - `~/.local/bin/lumen`;
  - `${XDG_DATA_HOME:-~/.local/share}/applications/lumen.desktop`;
  - the icon PNGs from `assets/icon` (16, 32, 48, 64, 128, 256, 512, 1024) as `icons/hicolor/<size>x<size>/apps/lumen.png`.
- `--binary PATH` installs an already built binary instead of building.
- `--uninstall` removes exactly those files and prunes only the empty icon size folders. It leaves `~/.config/lumen` (settings, paired Hosts, Client identity), `~/.local/bin` and `applications/` alone.
- The installed desktop file's `Exec` is the full path of the installed binary, quoted when the path holds a space. `assets/linux/lumen.desktop` keeps plain `lumen`. Launchers hide an entry whose `Exec` is not on PATH (F65d hit this), and `~/.local/bin` is often not on a launcher's PATH.
- No icon cache or desktop database update is run. The desktop file has no `MimeType`, and the hicolor folder in `~/.local/share` has no `index.theme`, so neither is needed. Running them would also leave files that the uninstall does not know about.
- README's Linux section: the one command, `--uninstall`, `--binary`, and the build packages (FFmpeg dev files, ALSA dev files, pkg-config, clang for bindgen).

## Checks

- Install with `HOME` set to a scratch folder and `XDG_DATA_HOME` unset, with `CARGO_HOME` and `RUSTUP_HOME` pointed at the real ones so the build ran. It took about 1 minute and installed 10 files. `desktop-file-validate` passes on the installed desktop file.
- In a headless sway (`WLR_BACKENDS=headless`, gles2 renderer, the scratch `HOME`, PATH without `~/.local/bin`), `gio launch` on the installed desktop file started the installed lumen. `swaymsg get_tree` showed a window with `app_id` "lumen". A screenshot showed the Host list. It is not committed, because it shows the machine names on the local network. lumen exited when sway closed.
- GIO's `DesktopAppInfo` for `lumen.desktop`, with PATH lacking `~/.local/bin`: `should_show()` is true, and the icon is "lumen".
- `--uninstall` removed all 10 files and kept the files placed beforehand in `~/.local/bin` and `applications/`. A second `--uninstall` reported nothing to remove. lumen's own runtime files (`~/.config/lumen/lumen.toml`, Mesa's shader cache) are not the install's, so they stay.
- With a `HOME` that has a space in it: `Exec` is quoted, `desktop-file-validate` passes, and uninstall removes the 10 files.
- `--help` and an unknown argument (exit 2) print the usage.

## What failed first

Nothing failed. One change was made while writing: the first draft pruned every empty folder up to `HOME` on uninstall, which could remove a `~/.local/bin` that was empty before the install. It now prunes only the icon size folders.

## Not verified

- Building on Debian, Ubuntu or Fedora. The package lists come from the binary's linked libraries (libavcodec, libavutil, libasound) and ffmpeg-sys-next's needs (pkg-config, libclang). They were not checked with a build on those distributions. This machine is Arch.
- A real desktop launcher (Omarchy's menu, GNOME, KDE). GIO's lookup and `gio launch` stood in for them.
- shellcheck is not installed here. Only `bash -n` was run.
