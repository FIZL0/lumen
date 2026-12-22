# F65a: lumen's app icon, the art and iOS

- Copied the picked masters into assets/icon/ (lumen.svg square, lumen-rounded.svg rounded).
- scripts/icons.sh renders the PNGs: the iOS 1024 one into the AppIcon set (alpha removed, checked with
  `magick identify`: srgb, 3 channels), 120/180 loose iOS icons, rounded 16–1024 for README and other platforms.
- ios/project.yml names the AppIcon set. README shows the rounded 128 icon.
- scripts/build-ios-linux.sh (outside the brief's files): Linux has no actool, so the Linux IPA gets the
  120/180 PNGs as loose files plus CFBundleIcons. Done so the IPA the person tests carries the icon.
- Taken on the desktop instead of waiting on the MacBook Air, as the person asked.

**Not verified**
- The Xcode build on the Mac and the Simulator Home screen: the person asked not to wait on the Mac.
- The icon on the iPhone Home screen: the IPA was sent to the person's phone; they sign and install it.
