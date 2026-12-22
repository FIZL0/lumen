# F65c: lumen's app icon on macOS

- Made `assets/icon/lumen.icns` from the rounded master `assets/icon/lumen-rounded.svg`, inset on Apple's icon grid:
  the shape is drawn at 824 px, centred on a 1024 px transparent canvas (100 px clear margin), then scaled down
  with Lanczos for 16, 32, 64, 128, 256 and 512.
- No png2icns or icnsutil on this desktop, and ImageMagick cannot write .icns. Wrote `scripts/icns.py`, a stdlib-only
  Python packer. It writes PNG-carrying types icp4, icp5, ic11, ic12, ic07, ic08, ic13, ic09, ic14 and ic10, the set
  iconutil uses. icp6 is left out because iconutil does not write it.
- `scripts/icons.sh` renders the Mac sizes and calls `icns.py`, so the .icns is remade whenever the master changes.
- Re-running `icons.sh` rewrote the other committed PNGs with different bytes (metadata only). Restored them with
  `git restore`, so the only new file is the .icns.
- `scripts/macos-dmg.sh` copies `lumen.icns` into `lumen.app/Contents/Resources` before signing, so codesign seals it.
  Info.plist has `CFBundleIconFile` = `lumen`.
- Checked `bash -n scripts/macos-dmg.sh`: passes.
- Checked the .icns contents with a separate reader written for the check, and with Pillow's IcnsImagePlugin. Pillow
  reports sizes 16, 32, 128, 256 and 512 at 1x and 2x. The file is 1.16 MB. The entries, as the separate reader
  listed them:

  ```
  icp4 16x16       ic07 128x128
  icp5 32x32       ic08 256x256
  ic11 32x32 (16@2x)   ic13 256x256 (128@2x)
  ic12 64x64 (32@2x)   ic09 512x512
                   ic14 512x512 (256@2x)
                   ic10 1024x1024 (512@2x)
  ```
- Looked at the 1024 image on grey, with the red box marking Apple's 824 px shape area. The shape fills the box, and
  the clear margin is outside it: ![1024 inset on grey](inset-1024.jpg)
- Looked at the small sizes (16, 32, 64, 128) from the .icns. 32 and up read well. 16 is a purple square with a faint
  bulb: ![16, 32, 64, 128](small-sizes.png)

**Note:** the master's corner radius (180 of 1024, about 17.6%) is a little less round than Apple's shape (about 22%).
I kept the master, as the brief says.

**Not verified**
- The icon in Finder and the Dock on a Mac.
- A full `scripts/macos-dmg.sh` run. It needs macOS (plutil, codesign, hdiutil). Left to a person, since the person
  said not to hold work for the Mac.
